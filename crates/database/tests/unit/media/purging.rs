use crate::Database;
use crate::designs::DesignKind;
use crate::library::decks::{Added, OnSameTitle};
use crate::test_support::{deck_with_picture, picture};
use model::{Design, MediaId, MediaKind, MediaState, StoredMedia};

#[test]
fn a_purge_keeps_pictures_the_library_or_the_operator_uses() {
    let database = Database::open_in_memory().expect("opens");
    let in_library = picture(b"in a library deck");
    let open = picture(b"in the open playlist");
    let unused = picture(b"in nothing");
    for image in [&in_library, &open, &unused] {
        database.put_image(image).expect("stores");
    }
    let Added::New(id) = database
        .add_deck(
            &deck_with_picture("Deck", &in_library),
            OnSameTitle::KeepBoth,
        )
        .expect("adds")
    else {
        panic!("a new deck");
    };
    assert_eq!(
        database
            .purge_pictures(std::slice::from_ref(&open.id))
            .expect("purges"),
        std::slice::from_ref(&unused.id)
    );
    assert!(database.image(&unused.id).expect("reads").is_none());
    assert!(database.image(&open.id).expect("reads").is_some());
    // Once the playlist is closed, its picture goes; the library's stays.
    database.purge_pictures(&[]).expect("purges");
    assert!(database.image(&open.id).expect("reads").is_none());
    assert!(database.image(&in_library.id).expect("reads").is_some());
    // Deleting the deck lets its picture go too.
    database.delete_deck(id).expect("deletes");
    database.purge_pictures(&[]).expect("purges");
    assert_eq!(image_count(&database), 0);
}

#[test]
fn a_purge_keeps_pictures_on_props_themes_and_screens() {
    let database = Database::open_in_memory().expect("opens");
    for kind in [DesignKind::Prop, DesignKind::Theme, DesignKind::Screen] {
        let logo = picture(b"a logo");
        database.put_image(&logo).expect("stores");
        let mut design = Design::new("Logo");
        design.slide = deck_with_picture("Deck", &logo).slides.remove(0);
        let id = database.add_design(kind, &design).expect("adds");
        database.purge_pictures(&[]).expect("purges");
        assert!(
            database.image(&logo.id).expect("reads").is_some(),
            "{kind:?}"
        );
        database.delete_design(kind, id).expect("deletes");
        database.purge_pictures(&[]).expect("purges");
        assert_eq!(image_count(&database), 0, "{kind:?}");
    }
}

#[test]
fn saving_a_deck_updates_the_pictures_a_purge_keeps() {
    let database = Database::open_in_memory().expect("opens");
    let first = picture(b"first");
    let second = picture(b"second");
    database.put_image(&first).expect("stores");
    database.put_image(&second).expect("stores");
    let Added::New(id) = database
        .add_deck(&deck_with_picture("Deck", &first), OnSameTitle::KeepBoth)
        .expect("adds")
    else {
        panic!("a new deck");
    };
    database
        .save_deck(id, &deck_with_picture("Deck", &second))
        .expect("saves");
    database.purge_pictures(&[]).expect("purges");
    assert!(
        database.image(&first.id).expect("reads").is_none(),
        "no longer used"
    );
    assert!(database.image(&second.id).expect("reads").is_some());
    // Clearing the library frees everything.
    database.clear_library().expect("clears");
    database.purge_pictures(&[]).expect("purges");
    assert_eq!(image_count(&database), 0);
}

#[test]
fn a_purge_deletes_files_in_the_images_folder_that_nothing_records() {
    let database = Database::open_in_memory().expect("opens");
    let kept = picture(b"kept");
    database.put_image(&kept).expect("stores");
    let file = database.image_file(&kept.id, kept.kind);
    let folder = file.parent().expect("a folder").to_path_buf();
    std::fs::write(folder.join("holiday.jpg"), b"by hand").expect("writes");
    std::fs::write(
        folder.join(format!("{}.webp.partial", "ab".repeat(16))),
        b"half",
    )
    .expect("writes");
    database
        .purge_pictures(std::slice::from_ref(&kept.id))
        .expect("purges");
    let left: Vec<_> = std::fs::read_dir(&folder)
        .expect("lists")
        .flatten()
        .map(|entry| entry.path())
        .collect();
    assert_eq!(left, [file]);
}

fn media(byte: &str, kind: MediaKind) -> StoredMedia {
    let id = MediaId::from_hex(&byte.repeat(16)).expect("hex");
    StoredMedia {
        file: format!("{}.mp4", id.as_str()),
        id,
        width: 1920,
        height: 1080,
        duration_ms: 1000,
        state: MediaState::Converted,
        name: "Clip.mp4".into(),
        kind,
    }
}

#[test]
fn a_video_purge_keeps_used_videos_and_every_sound() {
    let database = Database::open_in_memory().expect("opens");
    let open = media("aa", MediaKind::Video);
    let unused = media("bb", MediaKind::Video);
    let sound = media("cc", MediaKind::Audio);
    let in_library = media("dd", MediaKind::Video);
    for record in [&open, &unused, &sound, &in_library] {
        database.put_media(record).expect("records");
    }
    let mut deck = crate::test_support::deck("Deck", None, &["Words"]);
    deck.slides[0]
        .elements
        .push(model::Element::Video(model::VideoBox::new_on(
            model::SlideSize::default(),
            in_library.id.clone(),
            1920,
            1080,
        )));
    database
        .add_deck(&deck, OnSameTitle::KeepBoth)
        .expect("adds");
    assert_eq!(
        database
            .purge_videos(std::slice::from_ref(&open.id))
            .expect("purges"),
        std::slice::from_ref(&unused)
    );
    for kept in [&open, &sound, &in_library] {
        assert!(database.media(&kept.id).expect("reads").is_some());
    }
}

#[test]
fn unused_sounds_go_and_used_ones_stay() {
    let database = Database::open_in_memory().expect("opens");
    let sound = media("ee", MediaKind::Audio);
    database.put_media(&sound).expect("records");
    assert!(
        database
            .remove_unused_sounds(std::slice::from_ref(&sound.id))
            .expect("cleans")
            .is_empty(),
        "in use"
    );
    assert_eq!(
        database.remove_unused_sounds(&[]).expect("cleans"),
        std::slice::from_ref(&sound)
    );
    assert_eq!(database.media(&sound.id).expect("reads"), None);
}

/// How many pictures are stored.
fn image_count(database: &crate::Database) -> u32 {
    database
        .connection
        .query_row("SELECT COUNT(*) FROM images", [], |row| row.get(0))
        .expect("counts")
}
