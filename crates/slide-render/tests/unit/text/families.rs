use crate::fonts::{BUNDLED_FAMILIES, DEFAULT_FAMILY, is_bundled};
use crate::renderer::{RenderedSlide, SlideRenderer};
use crate::test_support::{render_slide, styled};
use crate::text::families::{font_families, nearest_weight};
use cosmic_text::fontdb;

#[test]
fn bundled_families_report_their_weights() {
    let families = font_families();
    let names: Vec<&str> = families.iter().map(|family| family.name.as_str()).collect();
    assert_eq!(&names[..BUNDLED_FAMILIES.len()], BUNDLED_FAMILIES);
    let weights = |name: &str| {
        families
            .iter()
            .find(|family| family.name == name)
            .expect(name)
            .weights
            .clone()
    };
    // Variable fonts: their axis ranges (Montserrat 100–900, Oswald
    // 200–700, Playfair Display 400–900); Bebas Neue has one weight.
    assert_eq!(
        weights("Montserrat"),
        [100, 200, 300, 400, 500, 600, 700, 800, 900]
    );
    assert_eq!(weights("Oswald"), [200, 300, 400, 500, 600, 700]);
    assert_eq!(weights("Playfair Display"), [400, 500, 600, 700, 800, 900]);
    assert_eq!(weights("Bebas Neue"), [400]);
}

#[test]
fn the_nearest_weight_is_picked() {
    assert_eq!(nearest_weight(&[400, 700], 600), 700);
    assert_eq!(nearest_weight(&[400, 700], 500), 400);
    assert_eq!(
        nearest_weight(&[400, 600], 500),
        400,
        "the lighter on a tie"
    );
    assert_eq!(nearest_weight(&[], 300), 300);
}

#[test]
fn every_bundled_family_is_loaded() {
    let renderer = SlideRenderer::new();
    let database = renderer.font_system.db();
    for family in BUNDLED_FAMILIES {
        let query = fontdb::Query {
            families: &[fontdb::Family::Name(family)],
            ..fontdb::Query::default()
        };
        let id = database.query(&query).expect(family);
        let face = database.face(id).expect("face exists");
        assert!(
            face.families.iter().any(|(name, _)| name == family),
            "{family} matched {:?}",
            face.families
        );
    }
    assert!(is_bundled("noto sans"));
    assert!(!is_bundled("Comic Sans MS"));
    assert_eq!(DEFAULT_FAMILY, model::DEFAULT_FONT_FAMILY);
}

#[test]
fn every_bundled_family_draws_differently() {
    let images: Vec<RenderedSlide> = BUNDLED_FAMILIES
        .iter()
        .map(|family| {
            render_slide(&styled("Grace", |style| {
                style.font_family = (*family).into()
            }))
        })
        .collect();
    for (index, image) in images.iter().enumerate() {
        for other in &images[index + 1..] {
            assert_ne!(image, other);
        }
    }
}

#[test]
fn a_missing_family_falls_back_to_the_default() {
    let mut renderer = SlideRenderer::new();
    assert!(!renderer.has_family("No Such Font Family 123"));
    assert!(renderer.has_family("Montserrat"));
    let missing = render_slide(&styled("Grace", |style| {
        style.font_family = "No Such Font Family 123".into()
    }));
    assert_eq!(missing, render_slide(&styled("Grace", |_| {})));
}
