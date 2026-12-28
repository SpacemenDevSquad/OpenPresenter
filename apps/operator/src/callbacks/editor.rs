//! The slide editor on the Edit and Overlays tabs.

use super::place;
use crate::controller::settings::transitions::TransitionChange;
use crate::controller::with_controller;
use crate::controller::{ColorTarget, Reorder, SlideAction};
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    connect_config(ui);
    connect_triggers(ui);
    let editor = ui.global::<ui::Editor>();
    editor.on_opened(|overlays| with_controller(|c| c.editor_opened(overlays)));
    editor.on_set_overlay_section(|section| {
        with_controller(|c| c.set_overlay_section(place(section)))
    });
    editor.on_add_design(|| with_controller(|c| c.add_design()));
    editor.on_select_design(|design| with_controller(|c| c.select_design(place(design))));
    editor.on_delete_design(|design| with_controller(|c| c.delete_design(place(design))));
    editor.on_copy_design(|design| with_controller(|c| c.copy_design(place(design))));
    editor.on_paste_design(|| with_controller(|c| c.paste_design()));
    editor.on_duplicate_design(|design| with_controller(|c| c.duplicate_design(place(design))));
    editor.on_rename_design(|name| with_controller(|c| c.rename_design(&name)));
    editor.on_set_autosize_limit_text(|side, text| {
        with_controller(|c| c.editor_set_autosize_limit_text(side, &text))
    });
    editor.on_step_autosize_limit(|side, step| {
        with_controller(|c| c.editor_step_autosize_limit(side, step))
    });
    editor.on_set_prop_transition(|index| {
        with_controller(|c| c.change_prop_transition(TransitionChange::Kind(index)))
    });
    editor.on_set_prop_transition_time(|text| {
        with_controller(|c| c.change_prop_transition(TransitionChange::Time(text.into())))
    });
    editor.on_step_prop_transition_time(|step| {
        with_controller(|c| c.change_prop_transition(TransitionChange::Step(step)))
    });
    editor.on_set_prop_direction(|index| {
        with_controller(|c| c.change_prop_transition(TransitionChange::Direction(index)))
    });
    editor.on_set_screen_transition_on(|on| with_controller(|c| c.override_screen_transition(on)));
    editor.on_set_screen_transition(|index| {
        with_controller(|c| c.change_screen_transition(TransitionChange::Kind(index)))
    });
    editor.on_set_screen_transition_time(|text| {
        with_controller(|c| c.change_screen_transition(TransitionChange::Time(text.into())))
    });
    editor.on_step_screen_transition_time(|step| {
        with_controller(|c| c.change_screen_transition(TransitionChange::Step(step)))
    });
    editor.on_set_screen_direction(|index| {
        with_controller(|c| c.change_screen_transition(TransitionChange::Direction(index)))
    });
    editor.on_set_video_brightness(|brightness| {
        with_controller(|c| c.editor_set_video_brightness(brightness))
    });
    editor.on_open_playback(|| with_controller(|c| c.open_playback()));
    // Later, not at once: the box may report its size while it is being
    // made, when the controller may be busy.
    editor.on_wave_box_resized(|width, height| {
        crate::controller::with_controller_later(move |c| c.editor_wave_box_resized(width, height));
    });
    editor.on_shown_changed(|open| with_controller(|c| c.editor_shown_changed(open)));
    editor.on_toggle_crop(|index| with_controller(|c| c.editor_toggle_crop(index)));
    editor.on_stop_cropping(|| with_controller(|c| c.editor_stop_cropping()));
    editor.on_crop_element(|index, edges, dx, dy| {
        with_controller(|c| c.editor_crop_drag(place(index), edges, dx, dy))
    });
    editor
        .on_crop_pan(|index, dx, dy| with_controller(|c| c.editor_crop_pan(place(index), dx, dy)));
    editor.on_set_crop_text(|side, text| with_controller(|c| c.editor_set_crop_text(side, &text)));
    editor.on_step_crop(|side, step| with_controller(|c| c.editor_step_crop(side, step)));
    editor.on_set_live_kind(|index| with_controller(|c| c.editor_set_live_kind(index)));
    editor.on_set_live_source(|index| with_controller(|c| c.editor_set_live_source(index)));
    editor.on_set_live_brightness(|brightness| {
        with_controller(|c| c.editor_set_live_brightness(brightness))
    });
    editor.on_set_live_volume(|volume| with_controller(|c| c.editor_set_live_volume(volume)));
    editor.on_set_live_pointer(|shown| with_controller(|c| c.editor_set_live_pointer(shown)));
    editor.on_set_design_hide_slide(|on| with_controller(|c| c.set_design_hide_slide(on)));
    editor.on_set_design_hide_by_class(|on| with_controller(|c| c.set_design_hide_by_class(on)));
    editor
        .on_add_design_hidden_class(|class| with_controller(|c| c.add_design_hidden_class(&class)));
    editor.on_remove_design_hidden_class(|row| {
        with_controller(|c| c.remove_design_hidden_class(place(row)))
    });
    editor.on_set_design_hidden_kind(|row, on| {
        with_controller(|c| c.set_design_hidden_kind(place(row), on))
    });
    editor.on_set_design_size(|preset| with_controller(|c| c.set_design_size(place(preset))));
    editor.on_select_slide(|slide| with_controller(|c| c.editor_select_slide(place(slide))));
    editor.on_cut(|| with_controller(|c| c.editor_cut()));
    editor.on_select_all(|| with_controller(|c| c.editor_select_all()));
    editor.on_copy(|| with_controller(|c| c.editor_copy()));
    editor.on_paste(|| with_controller(|c| c.editor_paste()));
    editor.on_duplicate(|| with_controller(|c| c.editor_duplicate()));
    editor.on_delete_selection(|| with_controller(|c| c.editor_delete()));
    editor.on_undo(|| with_controller(|c| c.undo()));
    editor.on_redo(|| with_controller(|c| c.redo()));
    editor.on_slide_action(|action, slide| {
        if let Some(action) = SlideAction::from_index(action) {
            with_controller(|c| c.editor_slide_action(action, slide));
        }
    });
    editor.on_move_slide(|dragged, item, slot| {
        with_controller(|c| c.move_slides(place(dragged), place(item), place(slot), false))
    });
    editor.on_canvas_resized(|width, height| {
        with_controller(|c| c.editor_canvas_resized(width, height))
    });
    editor.on_select_element(|element| with_controller(|c| c.editor_select_element(element)));
    editor
        .on_toggle_element(|element| with_controller(|c| c.editor_toggle_element(place(element))));
    editor.on_select_in_rect(|x1, y1, x2, y2, add| {
        with_controller(|c| c.editor_select_in_rect(x1, y1, x2, y2, add))
    });
    editor.on_set_all_caps(|on| with_controller(|c| c.editor_set_all_caps(on)));
    editor.on_set_slide_label(|text| with_controller(|c| c.editor_set_label_name(&text)));
    editor.on_set_slide_label_color(|color| with_controller(|c| c.editor_set_label_color(color)));
    editor.on_set_slide_label_hex(|hex| with_controller(|c| c.editor_set_label_hex(&hex)));
    editor.on_set_deck_transition(|index| {
        with_controller(|c| c.editor_change_transition(TransitionChange::Kind(index)))
    });
    editor.on_set_deck_transition_time(|text| {
        with_controller(|c| c.editor_change_transition(TransitionChange::Time(text.into())))
    });
    editor.on_step_deck_transition_time(|step| {
        with_controller(|c| c.editor_change_transition(TransitionChange::Step(step)))
    });
    editor.on_set_deck_direction(|index| {
        with_controller(|c| c.editor_change_transition(TransitionChange::Direction(index)))
    });
    editor.on_set_slide_transition_on(|on| with_controller(|c| c.editor_override_transition(on)));
    editor.on_set_slide_transition(|index| {
        with_controller(|c| c.editor_change_slide_transition(TransitionChange::Kind(index)))
    });
    editor.on_set_slide_transition_time(|text| {
        with_controller(|c| c.editor_change_slide_transition(TransitionChange::Time(text.into())))
    });
    editor.on_step_slide_transition_time(|step| {
        with_controller(|c| c.editor_change_slide_transition(TransitionChange::Step(step)))
    });
    editor.on_set_slide_direction(|index| {
        with_controller(|c| c.editor_change_slide_transition(TransitionChange::Direction(index)))
    });
    editor.on_rename_deck(|title| with_controller(|c| c.editor_rename_deck(&title)));
    editor
        .on_set_deck_info(|field, text| with_controller(|c| c.editor_set_deck_info(field, &text)));
    editor.on_move_element(|element, x, y, free| {
        with_controller(|c| c.editor_move_element(place(element), x, y, free))
    });
    editor.on_resize_element(|element, x, y, width, height, keep_aspect, edges, free| {
        with_controller(|c| {
            c.editor_resize_element(
                place(element),
                (x, y, width, height),
                keep_aspect,
                edges,
                free,
            )
        })
    });
    editor.on_finish_change(|| with_controller(|c| c.editor_finish_change()));
    editor.on_toggle_hidden(|element| with_controller(|c| c.editor_toggle_hidden(place(element))));
    editor
        .on_move_layer(|from, to| with_controller(|c| c.editor_move_layer(place(from), place(to))));
    editor.on_nudge(|dx, dy| with_controller(|c| c.editor_nudge(dx, dy)));
    editor.on_start_typing(|element, x, y| {
        with_controller(|c| c.editor_start_typing(place(element), x, y));
    });
    editor.on_text_edited(|element, text| {
        with_controller(|c| c.editor_text_edited(place(element), &text))
    });
    editor.on_stop_typing(|| with_controller(|c| c.editor_stop_typing()));
    editor.on_add_element(|kind| with_controller(|c| c.editor_add_element(kind)));
    editor.on_delete_element(|| with_controller(|c| c.editor_delete_element()));
    editor.on_reorder(|action| {
        if let Some(reorder) = Reorder::from_index(action) {
            with_controller(|c| c.editor_reorder(reorder));
        }
    });
    editor.on_search_fonts(|query| with_controller(|c| c.editor_search_fonts(&query)));
    editor.on_set_font(|family| with_controller(|c| c.editor_set_font(&family)));
    editor.on_set_font_size_text(|text| with_controller(|c| c.editor_set_font_size_text(&text)));
    editor.on_font_size_typing(|| with_controller(|c| c.editor_font_size_typing()));
    editor.on_step_font_size(|step| with_controller(|c| c.editor_step_font_size(step)));
    editor.on_set_autosize(|on| with_controller(|c| c.editor_set_autosize(on)));
    editor.on_set_weight(|weight| with_controller(|c| c.editor_set_weight(weight)));
    editor.on_set_italic(|on| with_controller(|c| c.editor_set_italic(on)));
    editor.on_set_underline(|on| with_controller(|c| c.editor_set_underline(on)));
    editor.on_set_strikethrough(|on| with_controller(|c| c.editor_set_strikethrough(on)));
    editor.on_set_raise(|raise| with_controller(|c| c.editor_set_raise(raise)));
    editor.on_set_alignment(|alignment| with_controller(|c| c.editor_set_alignment(alignment)));
    editor.on_caret_changed(|cursor, anchor| {
        with_controller(|c| c.editor_caret_changed(cursor, anchor))
    });
    editor.on_caret_key(|key, extend| with_controller(|c| c.editor_caret_key(key, extend)));
    editor.on_caret_press(|x, y, extend| with_controller(|c| c.editor_caret_press(x, y, extend)));
    editor.on_caret_drag(|x, y| with_controller(|c| c.editor_caret_drag(x, y)));
    editor.on_style_shortcut(|shortcut| with_controller(|c| c.editor_style_shortcut(shortcut)));
    editor.on_set_vertical_alignment(|alignment| {
        with_controller(|c| c.editor_set_vertical_alignment(alignment))
    });
    editor.on_set_color(|target, color| {
        if let Some(target) = ColorTarget::from_index(target) {
            with_controller(|c| c.editor_set_color(target, color));
        }
    });
    editor.on_set_color_hex(|target, hex| {
        if let Some(target) = ColorTarget::from_index(target) {
            with_controller(|c| c.editor_set_color_hex(target, &hex));
        }
    });
    editor.on_set_element_size_text(|side, text| {
        with_controller(|c| c.editor_set_element_size_text(side, &text))
    });
    editor.on_step_element_size(|side, step| {
        with_controller(|c| c.editor_step_element_size(side, step))
    });
    editor.on_set_rotation_text(|text| with_controller(|c| c.editor_set_rotation_text(&text)));
    editor.on_step_rotation(|step| with_controller(|c| c.editor_step_rotation(step)));
    editor.on_rotate_element(|element, degrees, steps| {
        with_controller(|c| c.editor_rotate_element(place(element), degrees, steps))
    });
    editor.on_set_stroke_width_text(|text| {
        with_controller(|c| c.editor_set_stroke_width_text(&text))
    });
    editor.on_step_stroke_width(|step| with_controller(|c| c.editor_step_stroke_width(step)));
    editor.on_set_stroke_style(|style| with_controller(|c| c.editor_set_stroke_style(style)));
    editor.on_set_corner_radius_text(|text| {
        with_controller(|c| c.editor_set_corner_radius_text(&text))
    });
    editor.on_step_corner_radius(|step| with_controller(|c| c.editor_step_corner_radius(step)));
    editor.on_set_slide_size(|preset| with_controller(|c| c.editor_set_slide_size(place(preset))));
}

/// The Config section (ADR-0010).
fn connect_config(ui: &AppWindow) {
    let config = ui.global::<ui::ElementConfig>();
    config.on_set_class(|class| with_controller(|c| c.editor_set_element_class(&class)));
    config.on_set_source(|choice| with_controller(|c| c.editor_set_text_source(choice)));
    config.on_set_timer(|index| with_controller(|c| c.editor_set_source_timer(index)));
    config.on_set_overtime_on(|on| with_controller(|c| c.editor_set_overtime_on(on)));
    config.on_set_zone(|index| with_controller(|c| c.editor_set_time_zone(index)));
    config.on_search_zones(|query| with_controller(|c| c.editor_search_zones(&query)));
    config.on_set_hours(|index| with_controller(|c| c.editor_set_clock_hours(index)));
    config.on_set_seconds(|on| with_controller(|c| c.editor_set_clock_seconds(on)));
    config.on_set_import_box(|on| with_controller(|c| c.editor_set_import_box(on)));
    config.on_set_import_lines_text(|text| {
        with_controller(|c| c.editor_set_import_lines_text(&text))
    });
    config.on_step_import_lines(|step| with_controller(|c| c.editor_step_import_lines(step)));
}

/// The Slides tab's SLIDE ACTIONS (ADR-0005).
fn connect_triggers(ui: &AppWindow) {
    let triggers = ui.global::<ui::SlideActions>();
    triggers.on_opened(|| with_controller(|c| c.editor_list_triggers()));
    triggers
        .on_add(|kind, index| with_controller(|c| c.editor_add_trigger(place(kind), place(index))));
    triggers.on_set_does(|row, choice| {
        with_controller(|c| c.editor_set_trigger_does(place(row), place(choice)))
    });
    triggers.on_remove(|row| with_controller(|c| c.editor_remove_trigger(place(row))));
}
