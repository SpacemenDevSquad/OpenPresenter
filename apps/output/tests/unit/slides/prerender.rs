use crate::slides::prerender::{Drawn, Prerenderer, Request};
use model::{Slide, SlideSize};
use std::sync::{Arc, mpsc};

#[test]
fn draws_requested_slides_in_order() {
    let slides: Arc<[Slide]> = vec![
        Slide::from_text("One", SlideSize::default()),
        Slide::from_text("Two", SlideSize::default()),
    ]
    .into();
    let (sender, receiver) = mpsc::channel();
    let prerenderer = Prerenderer::start(move |finished| {
        sender.send(finished).expect("test receiver alive");
    })
    .expect("thread starts");

    for slide_index in [1, 0] {
        prerenderer.request(Request {
            slides: slides.clone(),
            slide_size: SlideSize::default(),
            presentation_version: 0,
            slide_index,
            song_info: String::new(),
            screen: None,
            look: None,
            width: 64,
            height: 36,
            generation: 7,
            prop: None,
        });
    }
    let first = receiver.recv().expect("first result");
    let second = receiver.recv().expect("second result");
    assert_eq!(first.request.slide_index, 1);
    assert_eq!(second.request.slide_index, 0);
    let Drawn::Plain(image) = first.result.expect("drawn") else {
        panic!("a slide without a video is one image");
    };
    assert_eq!((image.width, image.height), (64, 36));
    assert_eq!(first.request.generation, 7);
}

#[test]
fn requests_from_older_generations_are_skipped() {
    let slides: Arc<[Slide]> = vec![
        Slide::from_text("A", SlideSize::default()),
        Slide::from_text("B", SlideSize::default()),
        Slide::from_text("C", SlideSize::default()),
    ]
    .into();
    let (sender, receiver) = mpsc::channel();
    let prerenderer = Prerenderer::start(move |finished| {
        sender.send(finished).expect("test receiver alive");
    })
    .expect("thread starts");

    for (slide_index, generation) in [(0, 1), (1, 0), (2, 1)] {
        prerenderer.request(Request {
            slides: slides.clone(),
            slide_size: SlideSize::default(),
            presentation_version: 0,
            slide_index,
            song_info: String::new(),
            screen: None,
            look: None,
            width: 16,
            height: 16,
            generation,
            prop: None,
        });
    }
    let drawn: Vec<usize> = (0..2)
        .map(|_| receiver.recv().expect("result").request.slide_index)
        .collect();
    assert_eq!(drawn, [0, 2], "slide 1 was requested for an old size");
}

#[test]
fn out_of_range_requests_are_skipped() {
    let slides: Arc<[Slide]> = vec![Slide::from_text("Only", SlideSize::default())].into();
    let (sender, receiver) = mpsc::channel();
    let prerenderer = Prerenderer::start(move |finished| {
        sender.send(finished).expect("test receiver alive");
    })
    .expect("thread starts");

    for slide_index in [5, 0] {
        prerenderer.request(Request {
            slides: slides.clone(),
            slide_size: SlideSize::default(),
            presentation_version: 0,
            slide_index,
            song_info: String::new(),
            screen: None,
            look: None,
            width: 16,
            height: 16,
            generation: 0,
            prop: None,
        });
    }
    assert_eq!(
        receiver.recv().expect("result").request.slide_index,
        0,
        "the invalid request should produce nothing"
    );
}
