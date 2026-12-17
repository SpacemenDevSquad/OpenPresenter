/// A song in SongSelect's layout (made up for the tests) imported with a theme:
/// every slide is the theme with the song's lines in its import box.
#[test]
fn a_text_import_takes_the_themes_look() {
    use model::{Element, SlideSize, TextBox};
    let size = SlideSize::STANDARD;
    let mut theme = model::Theme::new("Worship");
    theme.slide_size = size;
    theme
        .slide
        .elements
        .push(Element::Rectangle(model::Rectangle::new_on(size)));
    let mut lyrics = TextBox::filling(size, "Sample");
    lyrics.style.font_size = 50;
    lyrics.import_lines = Some(4);
    theme.slide.elements.push(Element::Text(lyrics));

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/import-text/tests/fixtures/morning-light-songselect.txt");
    let (_, lines) = theme.import_box().expect("has an import box");
    let options = import_text::Options {
        size: theme.slide_size,
        lines_per_slide: lines as usize,
        title_slide: false,
    };
    let item = import_text::read_text_file(&path, &options).expect("reads");
    let slides = crate::controller::library::text_import::themed(&theme, item.slides.clone());
    assert_eq!(slides.len(), 4, "one slide per 4-line verse");
    for (slide, original) in slides.iter().zip(&item.slides) {
        assert_eq!(slide.elements.len(), 2, "the theme's rectangle is kept");
        let Element::Text(text_box) = &slide.elements[1] else {
            panic!("the import box");
        };
        assert_eq!(text_box.text, original.text());
        assert_eq!(text_box.style.font_size, 50, "the box's style");
        assert_eq!(text_box.import_lines, None);
        assert_eq!(slide.label, original.label, "sections are kept");
    }
    assert!(
        slides[0]
            .text()
            .starts_with("The morning light comes over the hill")
    );
}
