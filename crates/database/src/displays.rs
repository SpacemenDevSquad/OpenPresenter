//! How each display is set up, and the stage screen it shows.

use crate::Database;
use crate::designs::DesignId;
use crate::error::DbError;
use rusqlite::params;

/// The display setup: which displays are on which screen (ADR-0003).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplaySetup {
    /// (display label, screen name), in the order they were added.
    pub displays: Vec<(String, String)>,
}

impl DisplaySetup {
    /// The screen a display is on, if it's added.
    pub fn screen_of(&self, label: &str) -> Option<&str> {
        self.displays
            .iter()
            .find(|(display, _)| display == label)
            .map(|(_, screen)| screen.as_str())
    }

    /// Labels of every added display, in order.
    pub fn labels(&self) -> Vec<String> {
        self.displays
            .iter()
            .map(|(label, _)| label.clone())
            .collect()
    }
}

impl Database {
    /// The saved display setup.
    pub fn display_setup(&self) -> Result<DisplaySetup, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT label, screen FROM displays ORDER BY rowid")?;
        let displays = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<Vec<(String, String)>, _>>()?;
        Ok(DisplaySetup { displays })
    }

    /// Adds a display to a screen (or moves it there).
    pub fn add_display(&self, label: &str, screen: &str) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT INTO displays(label, screen) VALUES (?1, ?2)
             ON CONFLICT(label) DO UPDATE SET screen = excluded.screen",
            [label, screen],
        )?;
        Ok(())
    }

    /// Removes a display. Returns false if it wasn't added.
    pub fn remove_display(&self, label: &str) -> Result<bool, DbError> {
        Ok(self
            .connection
            .execute("DELETE FROM displays WHERE label = ?1", [label])?
            > 0)
    }

    /// The screen each display uses (ADR-0010), by display name. A display
    /// that isn't listed uses the default look.
    pub fn display_screens(&self) -> Result<std::collections::HashMap<String, DesignId>, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT display, screen_id FROM display_screens")?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Sets the screen display `display` uses, or the default look with
    /// `None`. Written by the operator only (ADR-0004).
    pub fn set_display_screen(
        &self,
        display: &str,
        screen: Option<DesignId>,
    ) -> Result<(), DbError> {
        match screen {
            Some(screen) => self.connection.execute(
                "INSERT INTO display_screens (display, screen_id) VALUES (?1, ?2)
                 ON CONFLICT(display) DO UPDATE SET screen_id = excluded.screen_id",
                params![display, screen],
            )?,
            None => self
                .connection
                .execute("DELETE FROM display_screens WHERE display = ?1", [display])?,
        };
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/displays.rs"]
mod tests;
