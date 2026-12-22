use crate::error::ScriptureError;
use crate::youversion::{
    YouVersionBible, added_from_text, added_to_text, fetch_youversion_bibles,
    parse_youversion_page, sort_bibles,
};

#[test]
fn a_page_lists_its_translations_and_the_next_page() {
    let (mut bibles, next) =
        parse_youversion_page(include_bytes!("../fixtures/youversion_bibles.json")).expect("reads");
    assert_eq!(next.as_deref(), Some("page-2"));
    assert_eq!(bibles.len(), 3);
    assert_eq!(bibles[0].id, 9001);
    assert_eq!(bibles[0].abbreviation, "TSV");
    // Without a name in its own language, the English one is shown.
    assert_eq!(bibles[2].name(), "Another Test Version");
    assert_eq!(bibles[1].name(), "Versión de Prueba");
    sort_bibles(&mut bibles);
    let order: Vec<u32> = bibles.iter().map(|bible| bible.id).collect();
    assert_eq!(order, [9003, 9001, 9002], "by language, then name");
}

#[test]
fn the_last_page_has_no_next_one() {
    let (bibles, next) =
        parse_youversion_page(br#"{"data": [], "next_page_token": null}"#).expect("reads");
    assert!(bibles.is_empty());
    assert_eq!(next, None);
    assert!(parse_youversion_page(b"<html>").is_err());
}

#[test]
fn no_key_is_refused_without_going_online() {
    assert!(matches!(
        fetch_youversion_bibles("  "),
        Err(ScriptureError::BadKey)
    ));
}

#[test]
fn added_translations_are_kept_as_text() {
    let bible = YouVersionBible {
        id: 3034,
        title: "Berean Standard Bible".into(),
        localized_title: String::new(),
        abbreviation: "BSB".into(),
        language_tag: "en".into(),
    };
    let text = added_to_text(std::slice::from_ref(&bible));
    assert_eq!(added_from_text(&text).expect("reads"), [bible]);
    assert!(added_from_text("not json").is_err());
}

/// Lists with a real key, only when `OPENPRESENTER_YOUVERSION_KEY` is set.
/// A made-up key must be refused as a bad key.
#[test]
fn a_real_key_lists_translations() {
    let Ok(key) = std::env::var("OPENPRESENTER_YOUVERSION_KEY") else {
        return;
    };
    assert!(matches!(
        fetch_youversion_bibles("not-a-real-key"),
        Err(ScriptureError::BadKey)
    ));
    let bibles = fetch_youversion_bibles(&key).expect("lists");
    assert!(!bibles.is_empty());
}
