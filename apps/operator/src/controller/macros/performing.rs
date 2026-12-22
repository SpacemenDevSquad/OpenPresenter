//! Doing what a running macro asks for.

use crate::controller::Controller;
use crate::controller::macros::runner;
use crate::controller::macros::runner::actions::Action;
use database::DesignKind;
use protocol::Command;

impl Controller {
    /// Does what a running macro says.
    pub(super) fn perform(&mut self, action: Action) {
        match action {
            Action::Forward(slides) => {
                for _ in 0..slides {
                    self.next();
                }
            }
            Action::Back(slides) => {
                for _ in 0..slides {
                    self.previous();
                }
            }
            Action::Black(None) => self.link.send(Command::SetBlack { on: true }),
            Action::Clear(None) => self.link.send(Command::SetBlack { on: false }),
            Action::Black(Some(display)) | Action::Clear(Some(display)) if display.is_empty() => {
                tracing::warn!("a display block has no display chosen");
            }
            Action::Black(Some(display)) => {
                self.link
                    .send(Command::SetDisplayBlack { display, on: true });
            }
            Action::Clear(Some(display)) => {
                self.link
                    .send(Command::SetDisplayBlack { display, on: false });
            }
            Action::ShowProp { prop: None, .. } | Action::HideProp { prop: None, .. } => {
                tracing::warn!("a prop block has no prop chosen");
            }
            Action::ShowProp { display, .. } | Action::HideProp { display, .. }
                if display.as_deref() == Some("") =>
            {
                tracing::warn!("a prop block has no display chosen");
            }
            Action::ShowProp {
                prop: Some(prop),
                display,
            } => {
                let design = self.database().and_then(|database| {
                    database
                        .designs(DesignKind::Prop)
                        .ok()?
                        .into_iter()
                        .find(|(id, _)| *id == prop)
                        .map(|(_, design)| design)
                });
                match design {
                    Some(design) => self.link.send(Command::ShowProp {
                        prop,
                        design: Box::new(design),
                        display,
                    }),
                    None => tracing::warn!(prop, "a prop to show isn't there"),
                }
            }
            Action::HideProp {
                prop: Some(prop),
                display,
            } => self.link.send(Command::HideProp { prop, display }),
            Action::HideAllProps => self.link.send(Command::HideAllProps),
            Action::Decks(decks) => {
                let target = runner::deck_target(&self.presentation.items, self.live.slide, decks);
                if let Some(index) = target {
                    self.follow_live = true;
                    self.link.send(Command::GoToSlide { index });
                }
            }
            Action::SetScreen { display, screen } => match screen {
                _ if display.is_empty() => {
                    tracing::warn!("a screen block has no display chosen");
                }
                None => tracing::warn!("a screen block has no screen chosen"),
                Some(model::ScreenChoice::Default) => self.set_screen_of(&display, None),
                Some(model::ScreenChoice::Screen(screen)) => {
                    self.set_screen_of(&display, Some(screen));
                }
            },
            Action::ClassText { class, .. } | Action::ClassHidden { class, .. }
                if class.is_empty() =>
            {
                tracing::warn!("a class block has no class name");
            }
            // The library's timers (ADR-0014).
            Action::ClassText { class, text } => self.set_class_text(class, text),
            Action::Timer { timer, does } => self.timer_action(timer, does),
            Action::ClassHidden { class, hidden } => {
                self.link.send(Command::SetClassHidden { class, hidden });
            }
            // Volumes (ADR-0014): the two in Settings are kept, as their
            // sliders do; the slide's lasts until another slide goes live.
            Action::Volume { which, percent } => match which {
                runner::actions::VolumeOf::Output => self.set_audio_level(true, percent as i32),
                runner::actions::VolumeOf::Monitor => self.set_audio_level(false, percent as i32),
                runner::actions::VolumeOf::Slide => self.link.send(Command::SetSlideLevel {
                    percent: percent.min(100),
                }),
            },
            Action::Wait(_) | Action::End | Action::StartMacro { .. } | Action::Changed(_) => {}
        }
    }
}
