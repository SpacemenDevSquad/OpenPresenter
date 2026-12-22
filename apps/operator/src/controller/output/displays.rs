//! Which displays show the output, and trying a new one.

use crate::controller::Controller;
use crate::controller::window::show_error;
use crate::ui;
use crate::ui::DisplayData;
use protocol::{Command, DisplayInfo};
use slint::{ComponentHandle, ModelRc, VecModel};

impl Controller {
    /// The "Add display" dialog points at a display (or at none, with an
    /// empty label): ring it in red on the output side (ADR-0003).
    pub fn highlight_display(&self, label: &str) {
        self.link.send(Command::HighlightDisplay {
            display: (!label.is_empty()).then(|| label.to_string()),
        });
    }

    /// "Add display" → OK: starts the 15-second trial. The confirmation
    /// dialog opens when the output reports the display on trial.
    pub fn add_display(&self, label: &str) {
        if !label.is_empty() {
            self.link.send(Command::AddDisplay {
                display: label.to_string(),
            });
        }
    }

    /// A display's Remove button.
    pub fn remove_display(&self, label: &str) {
        self.link.send(Command::RemoveDisplay {
            display: label.to_string(),
        });
    }

    /// The confirmation dialog's Keep button.
    pub fn keep_trial_display(&mut self) {
        if let Some((label, _)) = self.trial.take() {
            self.link.send(Command::ConfirmDisplay { display: label });
        }
        self.show_trial();
    }

    /// The confirmation dialog's Revert button.
    pub fn revert_trial_display(&mut self) {
        if let Some((label, _)) = self.trial.take() {
            self.link.send(Command::RemoveDisplay { display: label });
        }
        self.show_trial();
    }

    /// Called a few times a second while a display is on trial, to update
    /// the countdown. The output engine itself removes the display when the
    /// time is up, even if this window is hidden.
    pub fn tick_trial(&mut self) {
        self.show_trial();
    }

    fn show_trial(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        match &self.trial {
            Some((label, started)) => {
                let left =
                    protocol::DISPLAY_TRIAL_SECONDS.saturating_sub(started.elapsed().as_secs());
                let displays = ui.global::<ui::Displays>();
                displays.set_trial_display(self.display_name(label).into());
                displays.set_trial_seconds_left(left as i32);
            }
            None => {
                ui.global::<ui::Displays>()
                    .set_trial_display(String::new().into());
                self.trial_timer.stop();
            }
        }
    }

    /// The Settings → Displays page opened: shows the displays again, with
    /// the screens as they are now in the Overlays tab.
    pub fn displays_settings_shown(&mut self) {
        self.show_displays();
    }

    /// A display's screen was chosen in its edit dialog: `index` 0 is
    /// the default look, then the screens in Overlays order (ADR-0010).
    pub(crate) fn set_display_screen(&mut self, label: &str, index: usize) {
        let (screens, _) = self.display_screens();
        let screen = index
            .checked_sub(1)
            .and_then(|index| screens.get(index))
            .map(|(id, _)| *id);
        self.set_screen_of(label, screen);
    }

    /// Gives display `label` screen `screen` (`None`: the default look),
    /// remembered, and sends the displays' screens (ADR-0010; also the
    /// "set display X to screen X" block, ADR-0014).
    pub(crate) fn set_screen_of(&mut self, label: &str, screen: Option<database::DesignId>) {
        if let Some(database) = self.database()
            && let Err(error) = database.set_display_screen(label, screen)
        {
            show_error("Couldn't save the display's screen", &error.to_string());
        }
        self.show_displays();
        self.send_screens();
    }

    /// The screens (id and name, in Overlays order) and the screen each
    /// display uses, from the database.
    pub(crate) fn display_screens(
        &self,
    ) -> (
        Vec<(database::DesignId, String)>,
        std::collections::HashMap<String, database::DesignId>,
    ) {
        let Some(database) = self.database() else {
            return Default::default();
        };
        let screens = database
            .design_names(database::DesignKind::Screen)
            .unwrap_or_default();
        let chosen = database.display_screens().unwrap_or_default();
        (screens, chosen)
    }

    pub(crate) fn show_displays(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        // Each display's screen (ADR-0010): "Default", then the screens.
        let (screens, chosen) = self.display_screens();
        let mut names = vec![slint::SharedString::from("Default")];
        names.extend(
            screens
                .iter()
                .map(|(_, name)| slint::SharedString::from(name.as_str())),
        );
        ui.global::<ui::Displays>()
            .set_screen_names(ModelRc::new(VecModel::from(names)));
        let screen_of = |label: &str| {
            chosen
                .get(label)
                .and_then(|id| screens.iter().position(|(screen, _)| screen == id))
                .map_or(0, |index| index as i32 + 1)
        };
        let row = |display: &DisplayInfo| DisplayData {
            screen: screen_of(&display.label),
            label: display.label.clone().into(),
            name: self.display_name(&display.label).into(),
            details: describe(display).into(),
            status: if display.on_trial {
                "Confirming…".into()
            } else {
                Default::default()
            },
            connected: display.connected,
        };
        let added: Vec<DisplayData> = self
            .displays
            .iter()
            .filter(|display| display.added)
            .map(row)
            .collect();
        let available: Vec<DisplayData> = self
            .displays
            .iter()
            .filter(|display| !display.added && display.connected)
            .map(row)
            .collect();
        ui.global::<ui::Displays>()
            .set_added(ModelRc::new(VecModel::from(added)));
        // The status at the right of the top bar.
        let showing = self.displays.iter().filter(|d| d.has_output).count();
        ui.global::<ui::Status>()
            .set_displays_showing(showing as i32);
        ui.global::<ui::Displays>()
            .set_available(ModelRc::new(VecModel::from(available)));
        // The display blocks offer the added displays (ADR-0014).
        self.show_macro_displays();

        // A display on trial opens the confirmation dialog; when the trial
        // ends (kept, reverted or timed out), the dialog closes.
        let on_trial = self
            .displays
            .iter()
            .find(|display| display.on_trial)
            .map(|display| display.label.clone());
        match on_trial {
            Some(label) if self.trial.as_ref().map(|(trial, _)| trial) != Some(&label) => {
                self.trial = Some((label, std::time::Instant::now()));
                self.trial_timer.start(
                    slint::TimerMode::Repeated,
                    std::time::Duration::from_millis(250),
                    || crate::controller::with_controller(|controller| controller.tick_trial()),
                );
            }
            Some(_) => {}
            None => self.trial = None,
        }
        self.show_trial();
        self.show_preview();
    }
}

/// The details column in Settings → Displays.
pub(crate) fn describe(display: &DisplayInfo) -> String {
    if !display.connected {
        return "The output returns when it's plugged back in".to_string();
    }
    let mut details = format!("{}×{}", display.width, display.height);
    if let Some(hz) = display.refresh_hz {
        details.push_str(&format!(", {hz} Hz"));
    }
    if display.primary {
        details.push_str(", main display");
    }
    details
}
