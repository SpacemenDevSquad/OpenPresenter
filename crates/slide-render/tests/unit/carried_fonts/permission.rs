use super::may_carry;

/// A font file with only an `OS/2` table whose `fsType` is `bits`.
fn font_with(bits: u16) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    bytes.extend_from_slice(&1u16.to_be_bytes()); // one table
    bytes.extend_from_slice(&[0; 6]);
    bytes.extend_from_slice(b"OS/2");
    bytes.extend_from_slice(&0u32.to_be_bytes()); // checksum
    bytes.extend_from_slice(&28u32.to_be_bytes()); // where it starts
    bytes.extend_from_slice(&10u32.to_be_bytes()); // its length
    bytes.extend_from_slice(&[0; 8]);
    bytes.extend_from_slice(&bits.to_be_bytes());
    bytes
}

#[test]
fn installable_and_editable_fonts_may_be_carried() {
    assert!(may_carry(&font_with(0x0000), 0));
    assert!(may_carry(&font_with(0x0008), 0));
    assert!(may_carry(&font_with(0x0004), 0));
}

#[test]
fn restricted_and_bitmap_only_fonts_may_not() {
    assert!(!may_carry(&font_with(0x0002), 0));
    assert!(!may_carry(&font_with(0x0200), 0));
    // Several set: the least restrictive applies.
    assert!(may_carry(&font_with(0x0002 | 0x0008), 0));
}

#[test]
fn a_font_that_says_nothing_may_be_carried() {
    assert!(may_carry(b"not a font", 0));
    assert!(may_carry(&[], 0));
}

#[test]
fn a_collection_is_read_at_its_face() {
    let face = font_with(0x0002);
    let mut collection = Vec::new();
    collection.extend_from_slice(b"ttcf");
    collection.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    collection.extend_from_slice(&1u32.to_be_bytes());
    collection.extend_from_slice(&16u32.to_be_bytes());
    // The face's table offsets count from the file's start.
    let mut moved = face.clone();
    moved[20..24].copy_from_slice(&(28u32 + 16).to_be_bytes());
    collection.extend_from_slice(&moved);
    assert!(!may_carry(&collection, 0));
}
