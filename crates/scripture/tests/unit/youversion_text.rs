use crate::youversion::YouVersionBible;
use crate::youversion_text::{
    fetch_youversion_chapter, fetch_youversion_outline, parse_youversion_copyright,
    parse_youversion_html, parse_youversion_index,
};

fn test_bible() -> YouVersionBible {
    YouVersionBible {
        id: 9001,
        title: "Test Standard Version".into(),
        localized_title: String::new(),
        abbreviation: "TSV".into(),
        language_tag: "en".into(),
    }
}

/// Verse numbers and words, as pairs.
fn verses(html: &str) -> Vec<(u16, String)> {
    parse_youversion_html(html)
        .into_iter()
        .map(|verse| (verse.number, verse.text))
        .collect()
}

#[test]
fn verses_split_at_their_marks_without_their_labels() {
    let html = r#"<div><div class="p"><span class="yv-v" v="16"></span><span class="yv-vlbl">16</span> <span class="wj">First words of the</span> <span class="wj">verse.</span> <span class="yv-v" v="17"></span><span class="yv-vlbl">17</span><span class="wj">The second.</span></div></div>"#;
    assert_eq!(
        verses(html),
        [
            (16, "First words of the verse.".to_string()),
            (17, "The second.".to_string())
        ]
    );
}

#[test]
fn poetry_lines_and_paragraphs_join_with_spaces() {
    let html = r#"<div><div class="d"><span class="yv-v" v="1"></span><span class="yv-vlbl">1</span> A song.</div><div class="q1">The <span class="nd">Lord</span>’s line;</div><div class="q2">the next line.</div><div class="q1"><span class="yv-v" v="2"></span><span class="yv-vlbl">2</span> Another<span class="wj"> one</span> <span class="wj">”</span></div></div>"#;
    assert_eq!(
        verses(html),
        [
            (1, "A song. The Lord’s line; the next line.".to_string()),
            (2, "Another one”".to_string())
        ]
    );
}

#[test]
fn notes_headings_and_words_before_the_first_verse_are_left_out() {
    let html = r#"<div class="s1">A heading</div><div class="p">Stray words <span class="yv-v" v="3-4"></span><span class="yv-vlbl">3-4</span>Joined verses<span class="yv-n f"><span class="ft">a note</span></span> here &#34;quoted&#34; &amp; &lt;kept&gt; &#39;too&#39; &bogus</div>"#;
    assert_eq!(
        verses(html),
        [(
            3,
            "Joined verses here \"quoted\" & <kept> 'too' &bogus".to_string()
        )]
    );
    assert!(verses("").is_empty());
    assert!(verses("<div>no marks</div>").is_empty());
}

#[test]
fn the_outline_has_numbered_chapters_and_verses_with_no_words() {
    let bible = parse_youversion_index(
        &test_bible(),
        include_bytes!("../fixtures/youversion_index.json"),
    )
    .expect("reads");
    assert_eq!(bible.translation.short_name, "TSV");
    assert_eq!(bible.translation.name, "Test Standard Version");
    assert!(!bible.translation.right_to_left);
    // The book with no chapters is left out; the introduction too.
    assert_eq!(bible.books.len(), 1);
    let john = &bible.books[0];
    assert_eq!((john.id.as_str(), john.name.as_str()), ("JHN", "Test John"));
    let numbers: Vec<Vec<u16>> = john
        .chapters
        .iter()
        .map(|chapter| chapter.verses.iter().map(|verse| verse.number).collect())
        .collect();
    assert_eq!(numbers, [vec![1, 2, 4], vec![1]]);
    assert!(
        john.chapters
            .iter()
            .flat_map(|chapter| &chapter.verses)
            .all(|verse| verse.text.is_empty())
    );
    assert!(parse_youversion_index(&test_bible(), b"<html>").is_err());
}

#[test]
fn the_copyright_or_else_the_credit() {
    let read = |json: &str| parse_youversion_copyright(json.as_bytes()).expect("reads");
    assert_eq!(
        read(r#"{"copyright": "  Made\n up ", "promotional_content": "x"}"#),
        "Made up"
    );
    assert_eq!(
        read(r#"{"copyright": null, "promotional_content": "Credit"}"#),
        "Credit"
    );
    assert_eq!(
        read(r#"{"copyright": "", "promotional_content": null}"#),
        ""
    );
}

/// Fetches with a real key, only when `OPENPRESENTER_YOUVERSION_KEY` is set:
/// the BSB's outline (YouVersion 3034) and John 3, timed.
#[test]
fn a_real_key_fetches_an_outline_and_a_chapter() {
    let Ok(key) = std::env::var("OPENPRESENTER_YOUVERSION_KEY") else {
        return;
    };
    let bsb = YouVersionBible {
        id: 3034,
        title: "Berean Standard Bible".into(),
        localized_title: String::new(),
        abbreviation: "BSB".into(),
        language_tag: "en".into(),
    };
    let started = std::time::Instant::now();
    let outline = fetch_youversion_outline(&key, &bsb).expect("fetches the outline");
    let outline_time = started.elapsed();
    assert_eq!(outline.bible.books.len(), 66);
    assert!(!outline.copyright.is_empty());
    let started = std::time::Instant::now();
    let chapter = fetch_youversion_chapter(&key, 3034, "JHN", 3).expect("fetches John 3");
    let chapter_time = started.elapsed();
    assert_eq!(chapter.len(), 36);
    assert!(chapter[15].text.starts_with("For God so loved the world"));
    eprintln!("outline {outline_time:?}, chapter {chapter_time:?}");
}
