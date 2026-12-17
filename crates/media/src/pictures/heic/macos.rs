//! macOS's own HEIC decoder: its `sips` tool turns the picture into a PNG.

use crate::MediaError;

/// The picture, as macOS reads it.
pub(super) fn read(bytes: &[u8]) -> Result<image::DynamicImage, MediaError> {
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
        let png = std::fs::read(&output).map_err(|_| failed("converted file"))?;
        image::load_from_memory(&png).map_err(|error| failed(&error.to_string()))
    })();
    let _ = std::fs::remove_dir_all(&folder);
    result
}
