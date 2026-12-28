//! The master's quick menu on its mirrors (ADR-0024): a mirror shows the
//! master's pinned macros, props and timers instead of its own, and its
//! presses run them on the master. A mirror can't make, change or delete
//! timers.

use super::wire::{
    self, QuickAction, QuickMacro, QuickMenu, QuickProp, QuickTimer, ToMaster, ToMirror,
};
use crate::controller::Controller;
use crate::ui::{self, MacroEntry, PropEntry, TimerEntry};
use network::RemoteAction;
use slide_render::RenderedSlide;
use slint::{ComponentHandle, ModelRc, SharedPixelBuffer, VecModel};

impl Controller {
    /// This quick menu, as mirrors see it.
    fn quick_menu(&self) -> QuickMenu {
        let running = |id| {
            self.macros
                .running
                .iter()
                .any(|run| run.macro_id == id && run.from_pin)
        };
        let macros = self
            .macros
            .list
            .iter()
            .filter(|entry| entry.pinned)
            .map(|entry| QuickMacro {
                id: entry.id,
                name: entry.name.clone(),
                symbol: entry.symbol.index() as i32,
                running: running(entry.id),
            })
            .collect();
        let props = self
            .remote_props()
            .into_iter()
            .map(|prop| QuickProp {
                id: prop.id,
                name: prop.name,
                on: prop.on,
            })
            .collect();
        let timers = self
            .quick_timers
            .list
            .iter()
            .flatten()
            .zip(&self.quick_timers.shown)
            .map(|(listed, time)| QuickTimer {
                id: listed.id,
                name: listed.timer.name.clone(),
                time: time.clone(),
                running: matches!(listed.state, macros::timers::counting::State::Running(_)),
            })
            .collect();
        QuickMenu {
            macros,
            props,
            timers,
        }
    }

    /// The quick menu may have changed: mirrors see it, if it did.
    pub(crate) fn mirroring_quick_changed(&self) {
        if self.mirroring.hosting.mirrors.is_empty() {
            return;
        }
        let menu = self.quick_menu();
        if self.mirroring.quick_sent.borrow().as_ref() == Some(&menu) {
            return;
        }
        if let Some(bytes) = wire::encode(&ToMirror::Quick(menu.clone())) {
            self.send_to_mirrors(&bytes, None);
        }
        *self.mirroring.quick_sent.borrow_mut() = Some(menu);
    }

    /// A mirror signed in: the timers are read and the props drawn, if they
    /// weren't, and every mirror gets the menu and the props' pictures.
    pub(super) fn send_quick_menu(&mut self) {
        *self.mirroring.quick_sent.borrow_mut() = None;
        self.listed_timers();
        self.show_timers(true);
        self.redraw_props();
        self.mirroring_quick_changed();
    }

    /// A prop's picture was drawn: mirrors get it.
    pub(crate) fn mirroring_prop_drawn(&self, id: i64, image: &RenderedSlide) {
        let picture = ToMirror::PropPicture {
            id,
            width: image.width,
            height: image.height,
            rgba: image.rgba.clone(),
        };
        if let Some(bytes) = wire::encode(&picture) {
            self.send_to_mirrors(&bytes, None);
        }
    }

    /// A mirror pressed a button of the quick menu: done as a Controller's
    /// press would be.
    pub(super) fn mirror_pressed(&mut self, action: QuickAction) {
        self.perform_remote_action(match action {
            QuickAction::RunMacro(id) => RemoteAction::RunMacro { id },
            QuickAction::SetProp { id, on } => RemoteAction::SetProp { id, on },
            QuickAction::SetTimer { id, running } => RemoteAction::SetTimer { id, running },
            QuickAction::ResetTimer(id) => RemoteAction::ResetTimer { id },
        });
    }

    /// The master's menu arrived.
    pub(super) fn master_quick(&mut self, menu: QuickMenu) {
        if let Some(joined) = &mut self.mirroring.joined {
            joined.quick = menu;
        }
        self.show_master_quick();
    }

    /// A prop's picture arrived from the master.
    pub(super) fn master_prop_picture(&mut self, id: i64, width: u32, height: u32, rgba: &[u8]) {
        let fits = usize::try_from(u64::from(width) * u64::from(height) * 4)
            .is_ok_and(|length| length == rgba.len());
        let Some(joined) = &mut self.mirroring.joined else {
            return;
        };
        if !fits {
            tracing::warn!(id, "a prop picture from the master was the wrong size");
            return;
        }
        let buffer = SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(rgba, width, height);
        joined
            .prop_pictures
            .insert(id, slint::Image::from_rgba8_premultiplied(buffer));
        self.show_master_quick();
    }

    /// Shows the master's quick menu in place of this one's.
    pub(super) fn show_master_quick(&self) {
        let (Some(ui), Some(joined)) = (self.ui.upgrade(), &self.mirroring.joined) else {
            return;
        };
        let menu = &joined.quick;
        let macros: Vec<MacroEntry> = menu
            .macros
            .iter()
            .map(|entry| MacroEntry {
                name: entry.name.as_str().into(),
                symbol: entry.symbol,
                pinned: true,
                running: entry.running,
            })
            .collect();
        let props: Vec<PropEntry> = menu
            .props
            .iter()
            .map(|prop| PropEntry {
                name: prop.name.as_str().into(),
                picture: joined
                    .prop_pictures
                    .get(&prop.id)
                    .cloned()
                    .unwrap_or_default(),
                on: prop.on,
            })
            .collect();
        let timers: Vec<TimerEntry> = menu
            .timers
            .iter()
            .map(|timer| TimerEntry {
                name: timer.name.as_str().into(),
                time: timer.time.as_str().into(),
                running: timer.running,
            })
            .collect();
        ui.global::<ui::Macros>()
            .set_pinned(ModelRc::new(VecModel::from(macros)));
        ui.global::<ui::Props>()
            .set_entries(ModelRc::new(VecModel::from(props)));
        ui.global::<ui::QuickTimers>()
            .set_entries(ModelRc::new(VecModel::from(timers)));
    }

    /// Mirroring ended: this OpenPresenter's own quick menu comes back.
    pub(super) fn show_own_quick(&mut self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::QuickTimers>()
                .set_entries(ModelRc::default());
        }
        self.show_macro_list();
        self.props_opened();
        self.show_timers(true);
    }

    /// A press in the quick menu on a mirror: `pick` finds what to ask the
    /// master for. True if this is a mirror, which then does nothing
    /// itself.
    pub(crate) fn quick_on_master(
        &mut self,
        pick: impl FnOnce(&QuickMenu) -> Option<QuickAction>,
    ) -> bool {
        if !self.is_mirror() {
            return false;
        }
        if !self.may_control_live() {
            return true;
        }
        let Some(joined) = &self.mirroring.joined else {
            return false;
        };
        if let Some(action) = pick(&joined.quick) {
            joined.send(&ToMaster::Quick(action));
        }
        true
    }
}
