use super::{gather, is_new_save, needs_new_copy};
use database::Database;
use model::{
    Element, ImageBox, ImageId, ImageKind, Item, Presentation, Slide, SlideSize, StoredImage,
};
use std::path::Path;

const SIZE: SlideSize = SlideSize::WIDESCREEN;

fn picture() -> StoredImage {
    let bytes = b"a picture's bytes".to_vec();
    StoredImage {
        id: ImageId::of(&bytes),
        kind: ImageKind::WebP,
        width: 2,
        height: 2,
        bytes,
    }
}

/// A slide in Lora, with the picture on it.
fn playlist() -> Presentation {
    let mut slide = Slide::from_text("Words", SIZE);
    if let Some(Element::Text(text_box)) = slide.elements.first_mut() {
        text_box.style.font_family = "Lora".into();
    }
    slide
        .elements
        .push(Element::Image(ImageBox::new_on(SIZE, picture().id, 2, 2)));
    Presentation {
        items: vec![Item::deck("Song", SIZE, vec![slide])],
    }
}

fn library() -> Database {
    let database = Database::open_in_memory().expect("opens");
    database.put_image(&picture()).expect("stores");
    database
}

#[test]
fn remotes_get_the_slides_pictures_and_fonts_they_need() {
    let playlist_bytes = postcard::to_allocvec(&playlist()).expect("encodes");
    let offered = gather(
        &playlist(),
        Path::new("/church/Sunday.opp"),
        Some(7),
        Some(library()),
    )
    .expect("has slides");
    assert_eq!(&*offered.data, &playlist_bytes[..]);
    assert_eq!(offered.ccli_license, Some(7));
    assert_eq!(offered.name, "Sunday.opp");
    assert_eq!(offered.fingerprint, model::DATA_FINGERPRINT);

    let image = format!("image/{}", picture().id.as_str());
    let names: Vec<&str> = offered
        .items
        .iter()
        .map(|item| item.name.as_str())
        .collect();
    assert!(names.contains(&image.as_str()), "{names:?}");
    // Lora (upright and italic) and Noto Sans, for anything else.
    let fonts = names
        .iter()
        .filter(|name| name.starts_with("font/"))
        .count();
    let expected = slide_render::bundled_files_of("Lora").len()
        + slide_render::bundled_files_of("Noto Sans").len();
    assert_eq!(fonts, expected);

    // Each piece reads as offered, and nothing else does.
    for item in &offered.items {
        let bytes = offered.source.read(&item.name).expect("readable");
        assert_eq!(bytes.len() as u64, item.size, "{}", item.name);
    }
    let sent: StoredImage =
        postcard::from_bytes(&offered.source.read(&image).expect("readable")).expect("a picture");
    assert_eq!(sent, picture());
    assert_eq!(offered.source.read("image/other"), None);
}

#[test]
fn the_id_changes_only_with_the_playlist() {
    let id = |presentation: &Presentation| {
        gather(presentation, Path::new("Sunday.opp"), None, Some(library()))
            .expect("has slides")
            .id
    };
    assert_eq!(id(&playlist()), id(&playlist()));
    let mut edited = playlist();
    edited.items[0].slides.push(Slide::default());
    assert_ne!(id(&edited), id(&playlist()));
    assert!(
        gather(
            &Presentation::default(),
            Path::new("Sunday.opp"),
            None,
            None
        )
        .is_none(),
        "no slides"
    );
}

#[test]
fn remotes_get_a_new_copy_for_another_file_or_an_unsaved_playlist() {
    let file = std::path::Path::new("/a/service.opp");
    let copy = (file.to_path_buf(), playlist());
    assert!(!needs_new_copy(Some(file), Some(&copy)), "an edit waits");
    assert!(needs_new_copy(Some(file), None), "just opened");
    let other = std::path::Path::new("/a/other.opp");
    assert!(needs_new_copy(Some(other), Some(&copy)));
    assert!(needs_new_copy(None, Some(&copy)), "never saved");
}

#[test]
fn only_a_save_of_the_open_file_with_changes_is_new_to_remotes() {
    let file = std::path::Path::new("/a/service.opp");
    let copy = (file.to_path_buf(), playlist());
    assert!(
        !is_new_save(Some(file), Some(&copy), file, &playlist()),
        "no changes"
    );
    let edited = Presentation::default();
    assert!(is_new_save(Some(file), Some(&copy), file, &edited));
    assert!(is_new_save(Some(file), None, file, &playlist()));
    let other = std::path::Path::new("/a/other.opp");
    assert!(
        !is_new_save(Some(other), Some(&copy), file, &edited),
        "not open now"
    );
}
