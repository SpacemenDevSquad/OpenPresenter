use crate::error::UpdateError;
use crate::source::{PUBLIC_KEY, public_key};

#[test]
fn the_developers_built_in_key_reads() {
    public_key(PUBLIC_KEY).expect("crates/updates/update-key.pub is a minisign public key");
}

#[test]
fn a_build_without_a_key_says_so() {
    assert!(matches!(public_key("  \n"), Err(UpdateError::NotSetUp)));
}
