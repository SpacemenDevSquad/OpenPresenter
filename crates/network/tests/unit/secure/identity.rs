use super::*;

#[test]
fn a_saved_key_signs_as_the_same_openpresenter() {
    let identity = Identity::generate().expect("a key");
    let again = Identity::from_text(&identity.to_text()).expect("reads");
    assert_eq!(again.public_key(), identity.public_key());
    assert_ne!(
        Identity::generate().expect("a key").public_key(),
        identity.public_key()
    );
}

#[test]
fn a_damaged_key_is_refused_and_never_shown() {
    assert_eq!(
        Identity::from_text("not hex").err(),
        Some(IdentityError::Damaged)
    );
    assert_eq!(
        Identity::from_text("abcd").err(),
        Some(IdentityError::Damaged)
    );
    let identity = Identity::generate().expect("a key");
    assert!(!format!("{identity:?}").contains(&identity.to_text()));
}
