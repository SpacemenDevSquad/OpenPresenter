//! Reading the boxes a HEIC file is made of (ISO/IEC 14496-12): each has
//! a size and a four-letter kind, and some hold other boxes.

use crate::MediaError;

/// A damaged or unusual file.
pub(super) fn damaged(what: &str) -> MediaError {
    MediaError::NotAPicture(format!("damaged HEIC picture: {what}"))
}

/// Reads numbers from the front of some bytes, refusing to run past them.
#[derive(Clone)]
pub(super) struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    pub(super) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    pub(super) fn take(&mut self, count: usize) -> Result<&'a [u8], MediaError> {
        if count > self.bytes.len() {
            return Err(damaged("a box ends too soon"));
        }
        let (taken, rest) = self.bytes.split_at(count);
        self.bytes = rest;
        Ok(taken)
    }

    pub(super) fn rest(&self) -> &'a [u8] {
        self.bytes
    }

    pub(super) fn u8(&mut self) -> Result<u8, MediaError> {
        Ok(self.take(1)?[0])
    }

    pub(super) fn u16(&mut self) -> Result<u16, MediaError> {
        Ok(u16::from_be_bytes([self.u8()?, self.u8()?]))
    }

    pub(super) fn u32(&mut self) -> Result<u32, MediaError> {
        Ok(u32::from_be_bytes([
            self.u8()?,
            self.u8()?,
            self.u8()?,
            self.u8()?,
        ]))
    }

    /// A number `size` bytes long: 0 (none, read as 0), 2, 4 or 8.
    pub(super) fn sized(&mut self, size: u8) -> Result<u64, MediaError> {
        match size {
            0 => Ok(0),
            2 => Ok(self.u16()?.into()),
            4 => Ok(self.u32()?.into()),
            8 => Ok((u64::from(self.u32()?) << 32) | u64::from(self.u32()?)),
            _ => Err(damaged("a number of an unknown size")),
        }
    }

    /// A 16- or 32-bit item number, as the box's version says.
    pub(super) fn item_id(&mut self, wide: bool) -> Result<u32, MediaError> {
        if wide {
            self.u32()
        } else {
            Ok(self.u16()?.into())
        }
    }

    pub(super) fn kind(&mut self) -> Result<[u8; 4], MediaError> {
        let mut kind = [0; 4];
        kind.copy_from_slice(self.take(4)?);
        Ok(kind)
    }

    /// The version and flags at the start of a "full" box.
    pub(super) fn version_and_flags(&mut self) -> Result<(u8, u32), MediaError> {
        let version = self.u8()?;
        let flags = u32::from_be_bytes([0, self.u8()?, self.u8()?, self.u8()?]);
        Ok((version, flags))
    }
}

/// One box: its kind and what is inside it.
pub(super) struct Box<'a> {
    pub(super) kind: [u8; 4],
    pub(super) body: &'a [u8],
}

/// The boxes one after another in `bytes`.
pub(super) fn boxes(bytes: &[u8]) -> Result<Vec<Box<'_>>, MediaError> {
    let mut reader = Reader::new(bytes);
    let mut found = Vec::new();
    while !reader.rest().is_empty() {
        let whole = reader.rest().len();
        let size = reader.u32()?;
        let kind = reader.kind()?;
        let (header, size) = match size {
            0 => (8, whole as u64),
            1 => (16, reader.sized(8)?),
            size => (8, u64::from(size)),
        };
        let body = usize::try_from(size)
            .ok()
            .and_then(|size| size.checked_sub(header))
            .ok_or_else(|| damaged("a box's size"))?;
        found.push(Box {
            kind,
            body: reader.take(body)?,
        });
    }
    Ok(found)
}

#[cfg(test)]
#[path = "../../../tests/unit/pictures/heic/boxes.rs"]
mod tests;
