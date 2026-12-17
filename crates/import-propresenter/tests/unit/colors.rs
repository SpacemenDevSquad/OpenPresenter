use crate::colors::{PRESETS, fill};
use model::{Color, Item, Slide, SlideLabel, SlideSize};

fn deck(labels: &[(&str, Option<Color>)]) -> (Item, Vec<usize>) {
    let size = SlideSize::default();
    let mut uncolored = Vec::new();
    let slides = labels
        .iter()
        .enumerate()
        .map(|(index, (name, color))| {
            let mut slide = Slide::blank(size);
            if !name.is_empty() {
                if color.is_none() {
                    uncolored.push(index);
                }
                slide.label = Some(SlideLabel {
                    name: (*name).into(),
                    color: color.unwrap_or(SlideLabel::DEFAULT_COLOR),
                });
            }
            slide
        })
        .collect();
    (Item::deck("Song", size, slides), uncolored)
}

fn colors(deck: &Item) -> Vec<Option<Color>> {
    deck.slides
        .iter()
        .map(|slide| slide.label.as_ref().map(|label| label.color))
        .collect()
}

const ORANGE: Color = Color::rgba(0xF9, 0x73, 0x16, 0xFF);

const VIOLET: Color = PRESETS[0];

const BLUE: Color = PRESETS[1];

const RED: Color = PRESETS[2];

const GREEN: Color = PRESETS[3];

#[test]
fn presets_go_in_turn_and_repeat() {
    let (mut song, uncolored) = deck(&[
        ("Title", None),
        ("Verse 1", None),
        ("Chorus", None),
        ("Verse 2", None),
        ("Chorus", None),
        ("Bridge", None),
    ]);
    fill(std::slice::from_mut(&mut song), &[uncolored]);
    assert_eq!(
        colors(&song),
        [VIOLET, BLUE, RED, GREEN, RED, VIOLET].map(Some)
    );
}

#[test]
fn neighbors_never_share_a_preset() {
    // Verse 1's turn would be blue, the color Chorus already has next
    // to it, so it gets the next one.
    let (mut song, uncolored) = deck(&[("Intro", None), ("Verse 1", None), ("Chorus", Some(BLUE))]);
    fill(std::slice::from_mut(&mut song), &[uncolored]);
    assert_eq!(colors(&song), [VIOLET, RED, BLUE].map(Some));
}

#[test]
fn a_blank_slide_separates_sections() {
    let (mut song, uncolored) = deck(&[("Verse 1", Some(VIOLET)), ("", None), ("Verse 2", None)]);
    fill(std::slice::from_mut(&mut song), &[uncolored]);
    // Not next to Verse 1, so violet (its turn) is fine.
    assert_eq!(colors(&song), [Some(VIOLET), None, Some(VIOLET)]);
}

#[test]
fn a_name_colored_elsewhere_in_the_song_or_import_keeps_that_color() {
    let (first, first_uncolored) = deck(&[
        ("Verse 1", Some(ORANGE)),
        ("Chorus 1", None),
        ("Verse 1", None),
    ]);
    let (second, second_uncolored) = deck(&[("Chorus 1", Some(GREEN)), ("Verse 1", None)]);
    let mut decks = [first, second];
    fill(&mut decks, &[first_uncolored, second_uncolored]);
    // Verse 1 from the same song, Chorus 1 from the other song.
    assert_eq!(colors(&decks[0]), [ORANGE, GREEN, ORANGE].map(Some));
    // Verse 1 is colored in the first song.
    assert_eq!(colors(&decks[1]), [GREEN, ORANGE].map(Some));
}
