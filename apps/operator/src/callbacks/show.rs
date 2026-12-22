//! The slide grid and the output preview beside it.

use super::place;
use crate::controller::SlideAction;
use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let show = ui.global::<ui::Show>();
    show.on_slide_clicked(|index, shift, toggle| {
        with_controller(|c| c.slide_clicked(place(index), shift, toggle))
    });
    show.on_cut(|| with_controller(|c| c.show_cut()));
    show.on_copy(|| with_controller(|c| c.show_copy()));
    show.on_paste(|| with_controller(|c| c.show_paste()));
    show.on_duplicate(|| with_controller(|c| c.show_duplicate()));
    show.on_delete(|| with_controller(|c| c.show_delete()));
    show.on_select_all(|| with_controller(|c| c.show_select_all()));
    show.on_next(|| with_controller(|c| c.next()));
    show.on_previous(|| with_controller(|c| c.previous()));
    show.on_close_deck_view(|| with_controller(|c| c.close_deck_view()));
    show.on_add_viewed_deck(|| with_controller(|c| c.add_viewed_deck()));
    show.on_slide_action(|action, slide| {
        if let Some(action) = SlideAction::from_index(action) {
            with_controller(|c| c.slide_action(action, slide));
        }
    });
    show.on_move_slides(|dragged, item, slot| {
        with_controller(|c| c.move_slides(place(dragged), place(item), place(slot), true))
    });

    let output_preview = ui.global::<ui::OutputPreview>();
    output_preview.on_previous(|| with_controller(|c| c.cycle_preview(-1)));
    output_preview.on_next(|| with_controller(|c| c.cycle_preview(1)));
    output_preview.on_pop_out(|| with_controller(|c| c.pop_out_preview()));

    let live_media = ui.global::<ui::LiveMedia>();
    live_media.on_play_pause(|| with_controller(|c| c.toggle_media_paused()));
    live_media.on_scrub_started(|| with_controller(|c| c.scrub_started()));
    live_media.on_scrubbed(|position| with_controller(|c| c.scrubbed(position)));
    live_media.on_scrub_ended(|position| with_controller(|c| c.scrub_ended(position)));
}
