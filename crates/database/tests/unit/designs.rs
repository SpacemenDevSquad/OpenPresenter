use crate::Database;
use crate::designs::DesignKind;
use model::{Design, Slide, SlideSize};

#[test]
fn designs_are_kept_in_order_and_saved_by_kind() {
    let database = Database::open_in_memory().expect("opens");
    let first = database
        .add_design(DesignKind::Prop, &Design::new("Logo"))
        .expect("adds");
    let second = database
        .add_design(DesignKind::Prop, &Design::new("Lower third"))
        .expect("adds");
    database
        .add_design(DesignKind::Theme, &Design::new("Worship"))
        .expect("adds");
    let names = |database: &Database, kind| {
        database
            .designs(kind)
            .expect("reads")
            .into_iter()
            .map(|(_, design)| design.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&database, DesignKind::Prop), ["Logo", "Lower third"]);
    assert_eq!(names(&database, DesignKind::Theme), ["Worship"]);
    let mut edited = Design::new("Church logo");
    edited.slide = Slide::from_text("Welcome", SlideSize::default());
    edited.slide_size = SlideSize::STANDARD;
    // A prop's own transition is kept (ADR-0014).
    edited.transition = Some(model::Transition {
        kind: model::TransitionKind::Wipe,
        duration_ms: 1500,
        direction: model::Direction::Down,
    });
    database
        .save_design(DesignKind::Prop, first, &edited)
        .expect("saves");
    assert_eq!(
        database.designs(DesignKind::Prop).expect("reads")[0],
        (first, edited)
    );
    database
        .delete_design(DesignKind::Prop, second)
        .expect("deletes");
    assert_eq!(names(&database, DesignKind::Prop), ["Church logo"]);
    assert_eq!(
        names(&database, DesignKind::Theme),
        ["Worship"],
        "themes are separate"
    );
}
