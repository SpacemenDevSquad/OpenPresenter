use crate::Database;
use crate::designs::DesignKind;
use crate::library::decks::{Added, OnSameTitle};
use crate::test_support::{deck_with_picture, picture};
use model::{Design, ImageId};

#[test]
fn pictures_are_stored_once_and_read_back() {
    let database = Database::open_in_memory().expect("opens");
    let image = picture(b"a picture");
    database.put_image(&image).expect("stores");
    database.put_image(&image).expect("stores again");
    assert_eq!(database.image_count().expect("counts"), 1);
    assert_eq!(database.image(&image.id).expect("reads"), Some(image));
    assert_eq!(
        database.image(&ImageId::of(b"missing")).expect("reads"),
        None
    );
}

#[test]
fn unused_pictures_are_removed_and_used_ones_kept() {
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
            .remove_unused_images(std::slice::from_ref(&open.id))
            .expect("cleans"),
        1
    );
    assert!(database.image(&unused.id).expect("reads").is_none());
    assert!(database.image(&open.id).expect("reads").is_some());
    // The playlist closes: its picture goes; the library's stays.
    database.remove_unused_images(&[]).expect("cleans");
    assert!(database.image(&open.id).expect("reads").is_none());
    assert!(database.image(&in_library.id).expect("reads").is_some());
    // Deleting the deck lets its picture go too.
    database.delete_deck(id).expect("deletes");
    database.remove_unused_images(&[]).expect("cleans");
    assert_eq!(database.image_count().expect("counts"), 0);
}

#[test]
fn pictures_on_props_and_themes_are_kept() {
    let database = Database::open_in_memory().expect("opens");
    for kind in [DesignKind::Prop, DesignKind::Theme, DesignKind::Screen] {
        let logo = picture(b"a logo");
        database.put_image(&logo).expect("stores");
        let mut design = Design::new("Logo");
        design.slide = deck_with_picture("Deck", &logo).slides.remove(0);
        let id = database.add_design(kind, &design).expect("adds");
        database.remove_unused_images(&[]).expect("cleans");
        assert!(
            database.image(&logo.id).expect("reads").is_some(),
            "{kind:?}"
        );
        database.delete_design(kind, id).expect("deletes");
        database.remove_unused_images(&[]).expect("cleans");
        assert_eq!(database.image_count().expect("counts"), 0, "{kind:?}");
    }
}

#[test]
fn saving_a_deck_updates_the_pictures_it_uses() {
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
    database.remove_unused_images(&[]).expect("cleans");
    assert!(
        database.image(&first.id).expect("reads").is_none(),
        "no longer used"
    );
    assert!(database.image(&second.id).expect("reads").is_some());
    // Clearing the library frees everything.
    database.clear_library().expect("clears");
    database.remove_unused_images(&[]).expect("cleans");
    assert_eq!(database.image_count().expect("counts"), 0);
}

#[test]
fn stored_pictures_are_listed_newest_first_without_posters() {
    let database = Database::open_in_memory().expect("opens");
    let older = picture(b"older");
    let newer = picture(b"newer");
    database.put_image(&older).expect("stores");
    database.put_image(&newer).expect("stores");
    let video = model::StoredMedia {
        id: model::MediaId::from_hex(&"cd".repeat(16)).expect("hex"),
        width: 1920,
        height: 1080,
        duration_ms: 1000,
        file: "video.mp4".into(),
        state: model::MediaState::Converted,
        name: "Video.mp4".into(),
        kind: model::MediaKind::Video,
    };
    database.put_media(&video).expect("records");
    database
        .set_media_poster(&video.id, &picture(b"poster"))
        .expect("stores");
    let listed: Vec<_> = database
        .pictures()
        .expect("lists")
        .into_iter()
        .map(|picture| picture.id)
        .collect();
    assert_eq!(listed, [newer.id, older.id]);
}

#[test]
fn a_picture_keeps_the_first_name_it_was_given_and_leaves_with_it() {
    let database = Database::open_in_memory().expect("opens");
    let sunset = picture(b"sunset");
    database.put_image(&sunset).expect("stores");
    database
        .name_image(&sunset.id, "sunset.jpg")
        .expect("names");
    // The same picture again, from a copy with another name.
    database.put_image(&sunset).expect("stores");
    database.name_image(&sunset.id, "copy.jpg").expect("names");
    assert_eq!(
        database.pictures().expect("lists"),
        [crate::PictureInfo {
            id: sunset.id.clone(),
            width: 10,
            height: 10,
            name: "sunset.jpg".into(),
        }]
    );
    database.remove_unused_images(&[]).expect("cleans");
    assert!(database.pictures().expect("lists").is_empty());
    // Stored again after it left, it takes the new name.
    database.put_image(&sunset).expect("stores");
    database.name_image(&sunset.id, "again.jpg").expect("names");
    assert_eq!(database.pictures().expect("lists")[0].name, "again.jpg");
}
