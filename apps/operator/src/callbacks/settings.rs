//! The sections of Settings → Configuration, and the remembered sizes.

use super::place;
use crate::controller::settings::slide_sizes::RatioSource;
use crate::controller::settings::transitions::TransitionChange;
use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let search = ui.global::<ui::SettingsSearch>();
    let weak = ui.as_weak();
    search.on_search(move |query| {
        if let Some(ui) = weak.upgrade() {
            crate::settings_search::show_results(&ui, &query);
        }
    });
    let weak = ui.as_weak();
    search.on_choose(move |index| {
        if let Some(ui) = weak.upgrade() {
            let query = ui.global::<ui::SettingsSearch>().get_query();
            crate::settings_search::go_to(&ui, &query, index);
        }
    });
    let deck_settings = ui.global::<ui::DeckSettings>();
    deck_settings.on_shown(|| with_controller(|c| c.deck_settings_shown()));
    deck_settings.on_set_ccli_license(|text| with_controller(|c| c.set_ccli_license_text(&text)));
    deck_settings
        .on_set_powerpoint_engine(|index| with_controller(|c| c.set_powerpoint_engine(index)));
    deck_settings.on_set_size(|preset| with_controller(|c| c.set_default_deck_size(place(preset))));
    let slide_sizes = ui.global::<ui::SlideSizes>();
    slide_sizes.on_create(|mode, first, second, output| {
        let source = match mode {
            0 => RatioSource::Ratio,
            1 => RatioSource::Resolution,
            _ => RatioSource::Output(place(output)),
        };
        with_controller(|c| c.create_slide_size(source, &first, &second));
    });
    slide_sizes.on_highlight(|index| with_controller(|c| c.highlight_ratio_output(index)));
    slide_sizes.on_delete(|index| with_controller(|c| c.delete_slide_size(place(index))));
    deck_settings.on_set_transition(|index| {
        with_controller(|c| c.set_default_deck_transition(TransitionChange::Kind(index)))
    });
    deck_settings.on_set_time(|text| {
        with_controller(|c| c.set_default_deck_transition(TransitionChange::Time(text.into())))
    });
    deck_settings.on_step_time(|step| {
        with_controller(|c| c.set_default_deck_transition(TransitionChange::Step(step)))
    });
    deck_settings.on_set_direction(|index| {
        with_controller(|c| c.set_default_deck_transition(TransitionChange::Direction(index)))
    });
    deck_settings.on_set_title_slide(|on| with_controller(|c| c.set_default_title_slide(on)));

    let media_settings = ui.global::<ui::MediaSettings>();
    media_settings.on_shown(|| with_controller(|c| c.show_media_settings()));
    media_settings.on_open_images(|| with_controller(|c| c.open_image_folder()));
    media_settings.on_purge_images(|| with_controller(|c| c.purge_images()));
    media_settings.on_open_videos(|| with_controller(|c| c.open_video_folder()));
    media_settings.on_purge_videos(|| with_controller(|c| c.purge_videos()));
    media_settings.on_open_sounds(|| with_controller(|c| c.open_sound_folder()));
    media_settings.on_purge_sounds(|| with_controller(|c| c.purge_sounds()));
    media_settings.on_open_fonts(|| with_controller(|c| c.open_font_folder()));
    media_settings.on_purge_fonts(|| with_controller(|c| c.purge_fonts()));
    media_settings.on_open_scripture(|| with_controller(|c| c.open_scripture_folder()));
    media_settings.on_purge_scripture(|| with_controller(|c| c.purge_scripture()));
    media_settings
        .on_set_youversion_key(|text| with_controller(|c| c.set_youversion_key_text(&text)));
    media_settings.on_get_youversion_key(|| with_controller(|c| c.open_youversion_key_page()));
    media_settings.on_download_translation(|| with_controller(|c| c.open_translation_dialog()));
    let verses = ui.global::<ui::BibleVerses>();
    verses.on_translation_searched(|text| with_controller(|c| c.search_verse_translations(&text)));
    verses.on_translation_chosen(|row| with_controller(|c| c.choose_verse_translation(row)));
    verses.on_verse_searched(|text| with_controller(|c| c.search_verses(&text)));
    verses.on_verse_clicked(|row, extend| with_controller(|c| c.click_verse(row, extend)));
    verses.on_import(|| with_controller(|c| c.import_chosen_verses()));
    verses.on_cancel(|| with_controller(|c| c.close_verses_dialog()));
    let translation_dialog = ui.global::<ui::TranslationDialog>();
    translation_dialog.on_searched(|text| with_controller(|c| c.search_translations(&text)));
    translation_dialog.on_chosen(|row| with_controller(|c| c.choose_translation(row)));
    translation_dialog.on_cancel(|| with_controller(|c| c.close_translation_dialog()));

    let video_settings = ui.global::<ui::VideoSettings>();
    video_settings.on_set_conversion(|on| with_controller(|c| c.set_video_conversion(on)));
    video_settings.on_shown(|| with_controller(|c| c.show_video_settings()));
    video_settings.on_set_max(|on, index| with_controller(|c| c.set_max_resolution(on, index)));
    video_settings.on_set_decoder(|index| with_controller(|c| c.set_video_decoder(index)));

    let audio_settings = ui.global::<ui::AudioSettings>();
    audio_settings.on_shown(|| with_controller(|c| c.show_audio_settings()));
    audio_settings
        .on_set_output(|index, name| with_controller(|c| c.set_audio_output(index, &name)));
    audio_settings
        .on_set_output_level(|percent| with_controller(|c| c.set_audio_level(true, percent)));
    audio_settings
        .on_set_monitor_level(|percent| with_controller(|c| c.set_audio_level(false, percent)));
    audio_settings
        .on_set_monitor(|index, name| with_controller(|c| c.set_audio_monitor(index, &name)));

    let saving_settings = ui.global::<ui::SavingSettings>();
    saving_settings.on_shown(|| with_controller(|c| c.show_saving_settings()));
    saving_settings.on_set_autosave(|on| with_controller(|c| c.set_autosave(on)));
    saving_settings
        .on_set_autosave_seconds(|text| with_controller(|c| c.set_autosave_seconds_text(&text)));
    saving_settings
        .on_step_autosave_seconds(|step| with_controller(|c| c.step_autosave_seconds(step)));

    let backups = ui.global::<ui::BackupSettings>();
    backups.on_shown(|| with_controller(|c| c.show_backup_settings()));
    backups.on_set_schedule(|index| with_controller(|c| c.set_backup_schedule(place(index))));
    backups.on_set_keep(|text| with_controller(|c| c.set_backups_kept(&text)));
    backups.on_step_keep(|step| with_controller(|c| c.step_backups_kept(step)));
    backups.on_back_up_now(|| with_controller(|c| c.back_up_now()));
    backups.on_choose_folder(|| with_controller(|c| c.choose_backup_folder()));
    backups.on_reset_folder(|| with_controller(|c| c.reset_backup_folder()));
    backups.on_restore(|| with_controller(|c| c.open_restore_dialog()));

    let update_settings = ui.global::<ui::UpdateSettings>();
    update_settings.on_shown(|| with_controller(|c| c.show_update_settings()));
    update_settings.on_set_automatic(|on| with_controller(|c| c.set_check_updates(on)));
    update_settings.on_set_pre_releases(|on| with_controller(|c| c.set_pre_release_updates(on)));
    update_settings.on_check_now(|| with_controller(|c| c.check_for_updates(true)));
    update_settings.on_set_auto_install(|on| with_controller(|c| c.set_auto_install_updates(on)));

    let developer_settings = ui.global::<ui::DeveloperSettings>();
    developer_settings.on_set_debug_overlay(|on| with_controller(|c| c.set_debug_overlay(on)));
    developer_settings.on_shown(|| with_controller(|c| c.show_logging_settings()));
    developer_settings.on_set_detailed_logs(|on| with_controller(|c| c.set_detailed_logs(on)));
    developer_settings.on_open_logs_folder(|| with_controller(|c| c.open_logs_folder()));
    developer_settings.on_purge_logs(|| with_controller(|c| c.purge_logs()));

    ui.global::<ui::MaintenanceSettings>()
        .on_uninstall(|| with_controller(|c| c.uninstall()));

    ui.global::<ui::QuickMenu>()
        .on_changed(|| with_controller(|c| c.quick_menu_changed()));

    ui.global::<ui::Theme>()
        .on_changed(|| with_controller(|c| c.ui_theme_changed()));

    ui.global::<ui::Sizes>()
        .on_changed(|| with_controller(|c| c.sizes_changed()));
}
