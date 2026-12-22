use crate::Database;
use crate::test_support::picture;
use model::ImageId;

#[test]
fn pictures_are_stored_once_and_read_back() {
    let database = Database::open_in_memory().expect("opens");
    let image = picture(b"a picture");
    database.put_image(&image).expect("stores");
    database.put_image(&image).expect("stores again");
    assert_eq!(image_count(&database), 1);
    assert_eq!(database.image(&image.id).expect("reads"), Some(image));
    assert_eq!(
        database.image(&ImageId::of(b"missing")).expect("reads"),
        None
    );
}

#[test]
fn pictures_are_files_in_the_images_folder() {
    let database = Database::open_in_memory().expect("opens");
    let image = picture(b"a picture");
    database.put_image(&image).expect("stores");
    let file = database.image_file(&image.id, image.kind);
    assert_eq!(
        file.parent().and_then(|folder| folder.file_name()),
        Some(std::ffi::OsStr::new("images"))
    );
    assert_eq!(std::fs::read(&file).expect("is there"), image.bytes);
    // Deleted by hand: the picture is missing, and storing it again
    // brings the file back.
    std::fs::remove_file(&file).expect("deletes");
    assert_eq!(database.image(&image.id).expect("reads"), None);
    database.put_image(&image).expect("stores again");
    assert_eq!(database.image(&image.id).expect("reads"), Some(image));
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
    database.purge_pictures(&[]).expect("purges");
    assert!(database.pictures().expect("lists").is_empty());
    // Stored again after it left, it takes the new name.
    database.put_image(&sunset).expect("stores");
    database.name_image(&sunset.id, "again.jpg").expect("names");
    assert_eq!(database.pictures().expect("lists")[0].name, "again.jpg");
}

/// How many pictures are stored.
fn image_count(database: &crate::Database) -> u32 {
    database
        .connection
        .query_row("SELECT COUNT(*) FROM images", [], |row| row.get(0))
        .expect("counts")
}
