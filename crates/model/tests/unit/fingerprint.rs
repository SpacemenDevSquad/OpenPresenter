use crate::DATA_FINGERPRINT;

#[test]
fn the_data_fingerprint_is_a_hash_name() {
    // It is compared as text with another program's: a full hash, never
    // empty.
    assert_eq!(DATA_FINGERPRINT.len(), 32);
    assert!(
        DATA_FINGERPRINT
            .chars()
            .all(|digit| digit.is_ascii_hexdigit())
    );
}
