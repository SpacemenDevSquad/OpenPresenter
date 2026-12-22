//! Themes, props and the other designs.

use crate::Database;
use crate::error::DbError;
use model::{Design, SlideSize};
use rusqlite::params;

/// A design's row id (in its kind's table).
pub type DesignId = i64;

/// The kinds of one-slide designs the Overlays tab makes, each in its own
/// table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesignKind {
    /// Props (ADR-0010).
    Prop,
    /// Themes (ADR-0010).
    Theme,
    /// Screens (ADR-0010).
    Screen,
}

impl DesignKind {
    fn table(self) -> &'static str {
        match self {
            Self::Prop => "props",
            Self::Theme => "themes",
            Self::Screen => "screens",
        }
    }

    /// What to read for a design's Hide slide setting: only screens have
    /// it (ADR-0010).
    fn hide_slide_column(self) -> &'static str {
        match self {
            Self::Screen => "hide_slide",
            Self::Prop | Self::Theme => "0",
        }
    }

    /// What to read for which kinds of the slide's elements a screen's
    /// Hide slide content leaves out (ADR-0010): only screens have it.
    fn hidden_kinds_column(self) -> &'static str {
        match self {
            Self::Screen => "hidden_kinds",
            Self::Prop | Self::Theme => "31",
        }
    }

    /// What to read for a screen's Hide slide content by class (ADR-0010):
    /// whether it is on, and its classes as JSON. Only screens have it.
    fn hidden_classes_columns(self) -> &'static str {
        match self {
            Self::Screen => "hide_by_class, hidden_classes",
            Self::Prop | Self::Theme => "0, '[]'",
        }
    }

    /// What to read for a design's transition: how a prop comes on and
    /// goes off (ADR-0014); other designs have none.
    fn transition_column(self) -> &'static str {
        match self {
            Self::Prop => "transition",
            Self::Screen | Self::Theme => "NULL",
        }
    }

    pub(crate) fn images_table(self) -> &'static str {
        match self {
            Self::Prop => "prop_images",
            Self::Theme => "theme_images",
            Self::Screen => "screen_images",
        }
    }
}

impl Database {
    /// Every design of `kind`, in the order they are listed.
    pub fn designs(&self, kind: DesignKind) -> Result<Vec<(DesignId, Design)>, DbError> {
        let mut statement = self.connection.prepare(&format!(
            "SELECT id, name, slide_width, slide_height, slide, {}, {}, {}, {} FROM {} ORDER BY position, id",
            kind.hide_slide_column(),
            kind.transition_column(),
            kind.hidden_kinds_column(),
            kind.hidden_classes_columns(),
            kind.table()
        ))?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, DesignId>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, u32>(2)?,
                row.get::<_, u32>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, bool>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, u8>(7)?,
                row.get::<_, bool>(8)?,
                row.get::<_, String>(9)?,
            ))
        })?;
        let mut designs = Vec::new();
        for row in rows {
            let (
                id,
                name,
                width,
                height,
                slide,
                hide_slide,
                transition,
                hidden_kinds,
                hide_by_class,
                hidden_classes,
            ) = row?;
            designs.push((
                id,
                Design {
                    name,
                    slide_size: SlideSize { width, height },
                    slide: serde_json::from_str(&slide)?,
                    hide_slide,
                    hidden_kinds: model::HiddenKinds::from_bits(hidden_kinds),
                    hide_by_class,
                    hidden_classes: serde_json::from_str(&hidden_classes)?,
                    transition: transition
                        .map(|transition| serde_json::from_str(&transition))
                        .transpose()?,
                },
            ));
        }
        Ok(designs)
    }

    /// Every design of `kind` by id and name, in list order (without
    /// reading their slides).
    pub fn design_names(&self, kind: DesignKind) -> Result<Vec<(DesignId, String)>, DbError> {
        let mut statement = self.connection.prepare(&format!(
            "SELECT id, name FROM {} ORDER BY position, id",
            kind.table()
        ))?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Adds a design of `kind` at the end of its list.
    pub fn add_design(&self, kind: DesignKind, design: &Design) -> Result<DesignId, DbError> {
        let table = kind.table();
        self.connection.execute(
            &format!(
                "INSERT INTO {table} (position, name, slide_width, slide_height, slide)
                 VALUES ((SELECT COALESCE(MAX(position), -1) + 1 FROM {table}), ?1, ?2, ?3, ?4)"
            ),
            params![
                design.name,
                design.slide_size.width,
                design.slide_size.height,
                serde_json::to_string(&design.slide)?
            ],
        )?;
        let id = self.connection.last_insert_rowid();
        self.set_hide_slide(kind, id, design)?;
        self.set_design_images(kind, id, &design.slide)?;
        Ok(id)
    }

    /// Saves an edited design.
    pub fn save_design(
        &self,
        kind: DesignKind,
        id: DesignId,
        design: &Design,
    ) -> Result<(), DbError> {
        self.connection.execute(
            &format!(
                "UPDATE {} SET name = ?1, slide_width = ?2, slide_height = ?3, slide = ?4
                 WHERE id = ?5",
                kind.table()
            ),
            params![
                design.name,
                design.slide_size.width,
                design.slide_size.height,
                serde_json::to_string(&design.slide)?,
                id
            ],
        )?;
        self.set_hide_slide(kind, id, design)?;
        self.set_design_images(kind, id, &design.slide)?;
        Ok(())
    }

    /// Saves a screen's Hide slide settings and a prop's transition (other
    /// designs don't have them).
    fn set_hide_slide(
        &self,
        kind: DesignKind,
        id: DesignId,
        design: &Design,
    ) -> Result<(), DbError> {
        if kind == DesignKind::Screen {
            self.connection.execute(
                "UPDATE screens SET hide_slide = ?1, hidden_kinds = ?2, hide_by_class = ?3,
                 hidden_classes = ?4 WHERE id = ?5",
                params![
                    design.hide_slide,
                    design.hidden_kinds.bits(),
                    design.hide_by_class,
                    serde_json::to_string(&design.hidden_classes)?,
                    id
                ],
            )?;
        }
        // How a prop comes on and goes off (ADR-0014), as JSON like its
        // slide.
        if kind == DesignKind::Prop {
            let transition = design
                .transition
                .map(|transition| serde_json::to_string(&transition))
                .transpose()?;
            self.connection.execute(
                "UPDATE props SET transition = ?1 WHERE id = ?2",
                params![transition, id],
            )?;
        }
        Ok(())
    }

    /// Deletes a design. Its pictures stay until purged (ADR-0009).
    pub fn delete_design(&self, kind: DesignKind, id: DesignId) -> Result<(), DbError> {
        self.connection
            .execute(&format!("DELETE FROM {} WHERE id = ?1", kind.table()), [id])?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/designs.rs"]
mod tests;
