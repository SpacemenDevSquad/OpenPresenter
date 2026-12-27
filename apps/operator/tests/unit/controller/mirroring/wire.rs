use super::*;
use model::{Item, SlideSize};

fn playlist() -> Presentation {
    let size = SlideSize::default();
    let slides = vec![
        model::Slide::from_text("Amazing grace", size),
        model::Slide::from_text("How sweet the sound", size),
    ];
    Presentation {
        items: vec![Item::deck("Amazing Grace", size, slides)],
    }
}

fn all_tags(presentation: &Presentation) -> Vec<u64> {
    presentation
        .items
        .iter()
        .flat_map(|item| {
            std::iter::once(item.tag.raw()).chain(item.slides.iter().flat_map(|slide| {
                std::iter::once(slide.tag.raw())
                    .chain(slide.elements.iter().map(|element| element.tag().raw()))
            }))
        })
        .collect()
}

#[test]
fn a_welcomed_playlist_keeps_its_tags() {
    let sent = playlist();
    let welcome = ToMirror::Welcome {
        you: 3,
        name: "Sunday.opp".into(),
        unsaved: false,
        playlist: sent.clone(),
        tags: Tags::of(&sent),
        media: Media::default(),
        live: LiveState::default(),
    };
    let bytes = encode(&welcome).expect("encodes");
    let Some(ToMirror::Welcome {
        mut playlist, tags, ..
    }) = decode(&bytes)
    else {
        panic!("not a welcome");
    };
    // Tags aren't saved with the playlist.
    assert_ne!(all_tags(&playlist), all_tags(&sent));
    tags.give(&mut playlist);
    assert_eq!(all_tags(&playlist), all_tags(&sent));
    assert_eq!(playlist, sent);
}

#[test]
fn bytes_that_are_not_a_message_are_none() {
    assert_eq!(decode::<ToMaster>(&[0xff, 0xff, 0xff]), None);
}
