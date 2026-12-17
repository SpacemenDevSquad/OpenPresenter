use crate::sections::even_chunks;
use crate::{Options, read_pasted_text, read_text, read_text_file, title_from_file_name};
use model::{DeckInfo, Item, SlideLabel, SlideSize};
use std::path::{Path, PathBuf};

fn options(lines_per_slide: usize, title_slide: bool) -> Options {
    Options {
        size: SlideSize::WIDESCREEN,
        lines_per_slide,
        title_slide,
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn labels(item: &Item) -> Vec<String> {
    item.slides
        .iter()
        .map(|slide| {
            slide
                .label
                .as_ref()
                .map(|label| label.name.clone())
                .unwrap_or_default()
        })
        .collect()
}

#[test]
fn a_songselect_download_becomes_a_titled_deck_with_sections() {
    let item =
        read_text_file(&fixture("morning-light-songselect.txt"), &options(2, true)).expect("reads");
    assert_eq!(item.title, "Morning Light");
    // A title slide, then each 4-line verse as 2 slides of 2 lines.
    assert_eq!(
        labels(&item),
        [
            "Title", "Verse 1", "Verse 1", "Verse 2", "Verse 2", "Verse 3", "Verse 3", "Verse 4",
            "Verse 4"
        ]
    );
    assert_eq!(
        item.slides[0].text(),
        "Morning Light\nSample Writer\nCCLI #1000001\nCCLI License #1234567"
    );
    assert_eq!(
        item.slides[1].text(),
        "The morning light comes over the hill\nAnd every field is quiet and still"
    );
    assert_eq!(
        item.info,
        DeckInfo {
            author: "Sample Writer".into(),
            copyright: "2026 OpenPresenter test song (made up for the tests)".into(),
            ccli_number: Some(1000001),
        }
    );
    // The terms-of-use line isn't on any slide.
    assert!(
        item.slides
            .iter()
            .all(|slide| !slide.text().contains("SongSelect"))
    );
}

#[test]
fn sections_take_turns_with_the_preset_colors() {
    let item =
        read_text_file(&fixture("morning-light-songselect.txt"), &options(4, true)).expect("reads");
    let colors: Vec<model::Color> = item
        .slides
        .iter()
        .map(|slide| slide.label.as_ref().expect("labeled").color)
        .collect();
    let [violet, blue, red, green] = SlideLabel::PRESET_COLORS;
    // Title, then Verse 1 to 4 in one slide each.
    assert_eq!(colors, [violet, blue, red, green, violet]);
}

#[test]
fn the_title_slide_can_be_left_out() {
    let item = read_text_file(&fixture("morning-light-songselect.txt"), &options(4, false))
        .expect("reads");
    assert_eq!(labels(&item), ["Verse 1", "Verse 2", "Verse 3", "Verse 4"]);
    // The details are still kept with the deck.
    assert_eq!(item.info.ccli_number, Some(1000001));
}

#[test]
fn sections_split_evenly() {
    let lines = ["1", "2", "3", "4", "5", "6"];
    let sizes = |most| {
        even_chunks(&lines, most)
            .iter()
            .map(|chunk| chunk.len())
            .collect::<Vec<_>>()
    };
    assert_eq!(sizes(4), [3, 3]);
    assert_eq!(sizes(2), [2, 2, 2]);
    assert_eq!(sizes(5), [3, 3]);
    assert_eq!(sizes(1), [1; 6]);
    assert_eq!(sizes(0), [1; 6], "at least one line per slide");
    assert_eq!(
        even_chunks(&lines[..5], 2)
            .iter()
            .map(|chunk| chunk.len())
            .collect::<Vec<_>>(),
        [2, 2, 1]
    );
}

#[test]
fn plain_text_still_makes_one_slide_per_block() {
    let text = "Welcome to church\n\nPlease silence your phones\nThank you";
    let item = read_text(text, "announcements", &options(1, true));
    assert_eq!(item.title, "announcements");
    assert_eq!(item.slides.len(), 2, "blocks aren't split or labeled");
    assert!(item.slides.iter().all(|slide| slide.label.is_none()));
    assert_eq!(item.info, DeckInfo::default());
}

#[test]
fn a_header_alone_names_the_next_block() {
    let text = "Song\n\nChorus\n\nHallelujah\nHallelujah\n\nVerse 1\nLine";
    let item = read_text(text, "file", &options(4, false));
    assert_eq!(labels(&item), ["Chorus", "Verse 1"]);
}

#[test]
fn songselect_file_names_lose_their_lyrics_ending() {
    assert_eq!(
        title_from_file_name(Path::new("Hope Of The Ages-lyrics.txt")),
        "Hope Of The Ages"
    );
    assert_eq!(title_from_file_name(Path::new("notes.txt")), "notes");
}

#[test]
fn a_byte_order_mark_and_windows_line_endings_are_fine() {
    let text = "\u{feff}Song\r\n\r\nChorus\r\nLine one\r\nLine two\r\n";
    let item = read_text(text, "file", &options(4, false));
    assert_eq!(item.title, "Song");
    assert_eq!(item.slides[0].text(), "Line one\nLine two");
}

/// Real SongSelect downloads can't be committed (they're copyrighted): set
/// `OPENPRESENTER_TEXT_SAMPLES` to a folder of `.txt` files to check that
/// each imports with a title, sections and a CCLI number. Skipped when the
/// variable isn't set (as in CI).
#[test]
fn real_sample_files_import_when_available() {
    let Some(folder) = std::env::var_os("OPENPRESENTER_TEXT_SAMPLES") else {
        return;
    };
    let mut checked = 0;
    for entry in std::fs::read_dir(folder)
        .expect("the samples folder exists")
        .flatten()
    {
        let path = entry.path();
        if path.extension().is_some_and(|extension| extension == "txt") {
            let item = read_text_file(&path, &options(2, true)).expect("reads");
            assert!(item.slides.len() > 1, "{}", path.display());
            assert!(item.info.ccli_number.is_some(), "{}", path.display());
            assert!(
                item.slides
                    .iter()
                    .skip(1)
                    .all(|slide| slide.label.is_some()),
                "{}: every slide is in a section",
                path.display()
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "no .txt files in the samples folder");
}

#[test]
fn plain_text_files_are_titled_after_the_file_at_the_deck_size() {
    let folder = std::env::temp_dir().join(format!("import-text-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    let path = folder.join("How Great Thou Art.txt");
    std::fs::write(&path, "O Lord my God\n\nThen sings my soul").expect("writes");
    let options = Options {
        size: SlideSize::STANDARD,
        lines_per_slide: 2,
        title_slide: true,
    };
    let item = read_text_file(&path, &options).expect("imports");
    assert_eq!(item.title, "How Great Thou Art");
    assert_eq!(item.slides.len(), 2);
    assert_eq!(item.slides[1].text(), "Then sings my soul");
    assert_eq!(item.slides[1].elements[0].frame().width, 1296);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn pasted_lyrics_take_the_typed_title_else_their_own() {
    let plain = "\r\nLight of the morning\r\nShine on the hill\r\n\r\nSecond slide\r\n";
    let item = read_pasted_text(plain, "  ", &options(2, true));
    assert_eq!(item.title, "Light of the morning");
    assert_eq!(item.slides.len(), 2);
    assert_eq!(
        read_pasted_text(plain, " My Song ", &options(2, true)).title,
        "My Song"
    );

    let song = "Morning Light\n\nVerse 1\nOne\nTwo\nThree\nFour\n\nChorus\nFive";
    let item = read_pasted_text(song, "", &options(2, false));
    assert_eq!(item.title, "Morning Light");
    assert_eq!(labels(&item), ["Verse 1", "Verse 1", "Chorus"]);
    let item = read_pasted_text(song, "My Song", &options(2, false));
    assert_eq!(item.title, "My Song");
    assert_eq!(labels(&item).len(), 3, "the text's title is no slide");

    let untitled = read_pasted_text("Verse 1\nOne\nTwo", "", &options(2, false));
    assert_eq!(untitled.title, "One");
}
