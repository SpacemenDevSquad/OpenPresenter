//! Short news in the top right corner of the window, such as a mirror
//! connecting (ADR-0024). Each goes after a while, or when its X is
//! clicked.

use crate::controller::{Controller, with_controller_later};
use crate::ui;
use slint::{ComponentHandle, VecModel};
use std::rc::Rc;
use std::time::Duration;

/// How long a toast stays.
const SHOWN_FOR: Duration = Duration::from_secs(15);

/// The toasts shown, oldest first.
#[derive(Default)]
pub(crate) struct Toasts {
    shown: Vec<(i32, String)>,
    next_id: i32,
}

impl Controller {
    /// Shows `text` for a while.
    pub(crate) fn show_toast(&mut self, text: String) {
        let id = self.toasts.next_id;
        self.toasts.next_id = id.wrapping_add(1);
        self.toasts.shown.push((id, text));
        slint::Timer::single_shot(SHOWN_FOR, move || {
            with_controller_later(move |controller| controller.dismiss_toast(id));
        });
        self.show_toasts();
    }

    /// Shows `text` for a while, unless it already shows.
    pub(crate) fn show_toast_once(&mut self, text: &str) {
        if !self.toasts.shown.iter().any(|(_, shown)| shown == text) {
            self.show_toast(text.to_owned());
        }
    }

    /// A toast's X, or its time is up.
    pub fn dismiss_toast(&mut self, id: i32) {
        let before = self.toasts.shown.len();
        self.toasts.shown.retain(|(shown, _)| *shown != id);
        if self.toasts.shown.len() != before {
            self.show_toasts();
        }
    }

    fn show_toasts(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let rows: Vec<ui::ToastRow> = self
            .toasts
            .shown
            .iter()
            .map(|(id, text)| ui::ToastRow {
                id: *id,
                text: text.as_str().into(),
            })
            .collect();
        ui.global::<ui::Toasts>()
            .set_shown(Rc::new(VecModel::from(rows)).into());
    }
}
