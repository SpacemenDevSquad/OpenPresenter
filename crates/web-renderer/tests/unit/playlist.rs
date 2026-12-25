use super::PlaylistView;
use model::{
    DeckInfo, Element, ImageBox, ImageId, ImageKind, Item, Presentation, Slide, SlideSize,
    StoredImage, TextBox, TextSource,
};

const SIZE: SlideSize = SlideSize::WIDESCREEN;

fn noto_sans() -> Vec<u8> {
    let file = slide_render::bundled_font_files()
        .into_iter()
        .find(|file| file.ends_with("NotoSans.ttf"))
        .expect("the bundled Noto Sans");
    std::fs::read(file).expect("readable")
}

fn playlist_bytes(presentation: &Presentation) -> Vec<u8> {
    postcard::to_allocvec(presentation).expect("encodes")
}

fn ink(rgba: &[u8]) -> usize {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[..3] != [0, 0, 0])
        .count()
}

#[test]
fn it_draws_the_slides_it_is_sent_as_the_output_does() {
    let presentation = Presentation {
        items: vec![Item::deck(
            "Song",
            SIZE,
            vec![Slide::from_text("Words", SIZE)],
        )],
    };
    let mut view = PlaylistView::new();
    view.add_font(noto_sans());
    assert!(view.set_playlist(&playlist_bytes(&presentation), None));
    assert_eq!(view.slide_count(), 1);
    assert_eq!(view.slide_size(0), Some(SIZE));
    let drawn = view.render(0, 320, 180).expect("a slide");
    let mut expected = slide_render::SlideRenderer::new()
        .render(&presentation.items[0].slides[0], SIZE, 320, 180)
        .expect("valid size")
        .rgba;
    // White text on black: unpremultiplying changes only partly
    // transparent pixels, and this slide is opaque.
    expected
        .iter_mut()
        .skip(3)
        .step_by(4)
        .for_each(|alpha| *alpha = 255);
    assert_eq!(drawn.len(), 320 * 180 * 4);
    assert_eq!(ink(&drawn), ink(&expected));
    assert!(view.render(1, 320, 180).is_none(), "no such slide");
}

#[test]
fn song_details_show_in_their_box() {
    let mut deck = Item::deck("Song", SIZE, vec![Slide::default()]);
    deck.info = DeckInfo {
        author: "John Newton".into(),
        ..DeckInfo::default()
    };
    let mut text_box = TextBox::filling(SIZE, "");
    text_box.text_source = Some(TextSource::SongInfo);
    deck.slides[0].elements.push(Element::Text(text_box));
    let presentation = Presentation { items: vec![deck] };
    let mut view = PlaylistView::new();
    view.add_font(noto_sans());
    view.set_playlist(&playlist_bytes(&presentation), None);
    assert!(ink(&view.render(0, 320, 180).expect("a slide")) > 0);
}

#[test]
fn pictures_are_drawn_once_sent() {
    let pixels = image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 255, 255, 255]));
    let mut webp = Vec::new();
    image::DynamicImage::from(pixels)
        .write_to(
            &mut std::io::Cursor::new(&mut webp),
            image::ImageFormat::WebP,
        )
        .expect("encodes");
    let stored = StoredImage {
        id: ImageId::of(&webp),
        kind: ImageKind::WebP,
        width: 4,
        height: 4,
        bytes: webp,
    };
    let mut slide = Slide::default();
    slide.elements.push(Element::Image(ImageBox::new_on(
        SIZE,
        stored.id.clone(),
        4,
        4,
    )));
    let presentation = Presentation {
        items: vec![Item::deck("Pictures", SIZE, vec![slide])],
    };
    let mut view = PlaylistView::new();
    view.set_playlist(&playlist_bytes(&presentation), None);
    assert_eq!(
        ink(&view.render(0, 64, 36).expect("a slide")),
        0,
        "not sent yet"
    );
    let name = format!("image/{}", stored.id.as_str());
    assert!(view.add_picture(&name, &postcard::to_allocvec(&stored).expect("encodes")));
    assert!(ink(&view.render(0, 64, 36).expect("a slide")) > 0);
    assert!(!view.add_picture("image/broken", b"not a picture"));
    assert_eq!(view.pieces_of(0), std::slice::from_ref(&name));
    assert!(view.pieces_of(1).is_empty(), "no such slide");
    view.keep_pictures(&[]);
    assert_eq!(ink(&view.render(0, 64, 36).expect("a slide")), 0, "let go");
}

#[test]
fn a_playlist_it_cannot_read_keeps_the_last_one() {
    let presentation = Presentation {
        items: vec![Item::deck("Song", SIZE, vec![Slide::default(); 2])],
    };
    let mut view = PlaylistView::new();
    view.set_playlist(&playlist_bytes(&presentation), None);
    assert!(!view.set_playlist(b"\xff\xff\xff", None));
    assert_eq!(view.slide_count(), 2);
}
