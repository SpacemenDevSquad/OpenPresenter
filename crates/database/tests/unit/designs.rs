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

/// The database keeps its version when an element gets a new setting: slides
/// saved without it must still open (ADR-0004).
#[test]
fn slides_saved_before_gradients_and_text_effects_open() {
    fn strip(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(fields) => {
                for new in ["gradient", "line_spacing", "letter_outline", "shadow"] {
                    fields.remove(new);
                }
                fields.values_mut().for_each(strip);
            }
            serde_json::Value::Array(values) => values.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let size = SlideSize::default();
    let mut slide = Slide::from_text("Words", size);
    slide
        .elements
        .push(model::Element::Rectangle(model::Rectangle::new_on(size)));
    slide
        .elements
        .push(model::Element::Ellipse(model::Ellipse::new_on(size)));
    slide
        .elements
        .push(model::Element::Shape(model::Shape::new_on(
            size,
            model::ShapeKind::Star,
        )));
    let mut saved = serde_json::to_value(&slide).expect("encodes");
    strip(&mut saved);
    assert!(!saved.to_string().contains("shadow"));
    let opened: Slide = serde_json::from_value(saved).expect("opens");
    assert_eq!(opened, slide);
}
