use super::fill_chapter;
use scripture::Verse;

fn verse(number: u16, text: &str) -> Verse {
    Verse {
        number,
        text: text.into(),
    }
}

#[test]
fn a_fetched_chapter_fills_the_outline_s_verses_by_number() {
    let mut outline = vec![verse(1, ""), verse(2, ""), verse(4, "")];
    fill_chapter(
        &mut outline,
        vec![
            verse(1, "First."),
            verse(3, "Not in the outline."),
            verse(4, "Fourth."),
        ],
    );
    // The places stay where they were, since the verses listed point at
    // them; a verse with no words stays empty.
    assert_eq!(
        outline,
        [verse(1, "First."), verse(2, ""), verse(4, "Fourth.")]
    );
}
