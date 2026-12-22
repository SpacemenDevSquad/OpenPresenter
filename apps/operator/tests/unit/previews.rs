use crate::previews::{Job, Previews, Purpose, Queues};
use model::{Slide, SlideSize};
use std::sync::mpsc;

fn thumbnail(version: u64, index: usize) -> Job {
    Job {
        purpose: Purpose::Thumbnail { version, index },
        slide: Slide::from_text("Hello", SlideSize::default()),
        slide_size: SlideSize::default(),
        caret_box: None,
        width: 32,
        height: 18,
    }
}

#[test]
fn draws_thumbnails_and_skips_old_versions() {
    let (sender, receiver) = mpsc::channel();
    let previews = Previews::start(move |drawn| {
        sender.send(drawn).expect("test receiver alive");
    })
    .expect("thread starts");
    previews.request(thumbnail(2, 0));
    previews.request(thumbnail(1, 0));
    previews.request(thumbnail(2, 1));
    let first = receiver.recv().expect("drawn");
    let second = receiver.recv().expect("drawn");
    assert_eq!(
        first.purpose,
        Purpose::Thumbnail {
            version: 2,
            index: 0
        }
    );
    assert_eq!(
        second.purpose,
        Purpose::Thumbnail {
            version: 2,
            index: 1
        }
    );
    assert_eq!((first.image.width, first.image.height), (32, 18));
}

fn job(purpose: Purpose) -> Job {
    Job {
        purpose,
        slide: Slide::from_text("x", SlideSize::default()),
        slide_size: SlideSize::default(),
        caret_box: None,
        width: 1,
        height: 1,
    }
}

#[test]
fn newer_previews_replace_waiting_ones_and_the_editor_goes_first() {
    let mut queues = Queues::default();
    queues.add(job(Purpose::Thumbnail {
        version: 1,
        index: 0,
    }));
    for serial in [1, 2] {
        queues.add(job(Purpose::OutputPreview { serial }));
        queues.add(job(Purpose::Editor { serial }));
    }
    let order: Vec<Purpose> = std::iter::from_fn(|| queues.next())
        .map(|job| job.purpose)
        .collect();
    assert_eq!(
        order,
        [
            Purpose::Editor { serial: 2 },
            Purpose::OutputPreview { serial: 2 },
            Purpose::Thumbnail {
                version: 1,
                index: 0
            },
        ]
    );
    assert!(queues.is_empty());
}

#[test]
fn measuring_runs_on_the_drawing_thread_with_its_renderer() {
    let previews = Previews::start(|_| {}).expect("thread starts");
    let (sender, receiver) = mpsc::channel();
    previews.measure(move |renderer| {
        let model::Element::Text(text_box) =
            &Slide::from_text("One\nTwo", SlideSize::default()).elements[0]
        else {
            panic!("a text box");
        };
        let lines = renderer.text_geometry(text_box).lines.len();
        sender.send(lines).expect("test receiver alive");
    });
    assert_eq!(receiver.recv().expect("measured"), 2);
}
