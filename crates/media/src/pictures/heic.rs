//! HEIC/HEIF pictures (iPhone photos), read with the computer's own decoder
//! (the owner's choice, ADR-0009): no codec is bundled.
//!
//! - **macOS** has one built in; its `sips` tool turns the picture into a
//!   PNG, which is then converted like any other picture.
//! - **Windows and Linux**: not yet; the picture is refused with a message
//!   to export it as JPEG or PNG.

use crate::MediaError;

/// True for HEIC/HEIF files: an ISO media file whose brand is one of the
/// HEIF ones.
pub(crate) fn is_heic(bytes: &[u8]) -> bool {
    bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && matches!(
            &bytes[8..12],
            b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"mif1" | b"msf1"
        )
}

/// The picture as PNG bytes.
#[cfg(target_os = "macos")]
pub(crate) fn to_png(bytes: &[u8]) -> Result<Vec<u8>, MediaError> {
    let folder = std::env::temp_dir().join(format!(
        "openpresenter-heic-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos())
    ));
    let failed =
        |what: &str| MediaError::Convert(format!("couldn't read the HEIC picture ({what})"));
    std::fs::create_dir_all(&folder).map_err(|_| failed("temporary folder"))?;
    let input = folder.join("picture.heic");
    let output = folder.join("picture.png");
    let result = (|| {
        std::fs::write(&input, bytes).map_err(|_| failed("temporary file"))?;
        let status = std::process::Command::new("/usr/bin/sips")
            .args(["-s", "format", "png"])
            .arg(&input)
            .arg("--out")
            .arg(&output)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map_err(|_| failed("sips"))?;
        if !status.success() {
            return Err(failed("sips"));
        }
        std::fs::read(&output).map_err(|_| failed("converted file"))
    })();
    let _ = std::fs::remove_dir_all(&folder);
    result
}

/// The picture as PNG bytes: not on this computer yet.
#[cfg(not(target_os = "macos"))]
pub(crate) fn to_png(_bytes: &[u8]) -> Result<Vec<u8>, MediaError> {
    Err(MediaError::HeicUnsupported)
}

#[cfg(test)]
#[path = "../../tests/unit/pictures/heic.rs"]
mod tests;
