//! Whether a font's maker lets it be passed on: the embedding bits of its
//! `OS/2` table (`fsType`).

/// `fsType` bits 0 to 3: how the font may be embedded.
const EMBEDDING_BITS: u16 = 0x000F;

/// "Restricted license": not to be embedded or passed on.
const RESTRICTED: u16 = 0x0002;

/// "Bitmap embedding only": the outlines may not be passed on.
const BITMAP_ONLY: u16 = 0x0200;

/// Whether face `index` of the font file `bytes` may be carried in a file
/// (ADR-0002). Refused when it says "restricted license" or "bitmap
/// embedding only". A font without the table, or one that can't be read
/// that far, doesn't say no.
pub(crate) fn may_carry(bytes: &[u8], index: u32) -> bool {
    match embedding_bits(bytes, index) {
        // When several are set, the least restrictive applies (OpenType
        // before version 3), so only "restricted" alone refuses.
        Some(bits) => bits & EMBEDDING_BITS != RESTRICTED && bits & BITMAP_ONLY == 0,
        None => true,
    }
}

/// The `fsType` of face `index`, if the file has one.
fn embedding_bits(bytes: &[u8], index: u32) -> Option<u16> {
    let font = if bytes.get(..4)? == b"ttcf" {
        let at = 12 + 4 * usize::try_from(index).ok()?;
        usize::try_from(read_u32(bytes, at)?).ok()?
    } else {
        0
    };
    let tables = usize::from(read_u16(bytes, font + 4)?);
    (0..tables).find_map(|table| {
        let record = font + 12 + 16 * table;
        if bytes.get(record..record + 4)? != b"OS/2" {
            return None;
        }
        let start = usize::try_from(read_u32(bytes, record + 8)?).ok()?;
        read_u16(bytes, start + 8)
    })
}

fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

#[cfg(test)]
#[path = "../../tests/unit/carried_fonts/permission.rs"]
mod tests;
