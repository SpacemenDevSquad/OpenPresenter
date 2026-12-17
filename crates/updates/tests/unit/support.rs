//! What the tests beside it share.

use crate::source::public_key;
use crate::version::Version;

const TEST_KEY: &str = include_str!("../fixtures/test-key.pub");

pub(crate) const MANIFEST: &[u8] = include_bytes!("../fixtures/latest.json");

pub(crate) fn key() -> minisign_verify::PublicKey {
    public_key(TEST_KEY).expect("the test key reads")
}

pub(crate) fn version(text: &str) -> Version {
    Version::parse(text).expect("a version")
}
