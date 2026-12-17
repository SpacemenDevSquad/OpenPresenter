//! Compressing with Brotli.

use crate::container::format::{BROTLI_QUALITY, BROTLI_WINDOW_BITS, MAX_PRESENTATION_BYTES};
use crate::error::FileError;
use std::io::{Read, Write};

pub(crate) fn compress(data: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut compressed = Vec::new();
    {
        let mut writer = brotli::CompressorWriter::new(
            &mut compressed,
            4096,
            BROTLI_QUALITY,
            BROTLI_WINDOW_BITS,
        );
        writer.write_all(data)?;
        writer.flush()?;
    }
    Ok(compressed)
}

pub(crate) fn decompress(compressed: &[u8]) -> Result<Vec<u8>, FileError> {
    let mut data = Vec::new();
    brotli::Decompressor::new(compressed, 4096)
        .take(MAX_PRESENTATION_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(|error| FileError::Damaged(format!("decompression failed ({error})")))?;
    if data.len() as u64 > MAX_PRESENTATION_BYTES {
        return Err(FileError::Damaged(
            "the presentation data is unreasonably large".into(),
        ));
    }
    Ok(data)
}
