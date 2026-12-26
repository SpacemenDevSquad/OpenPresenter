//! Settings → Connections → Networking → Web Remote: the address browsers
//! open, as a QR code beside the section, so a phone's camera opens it
//! without typing. Shown only while the Web Remote is hosted.

use super::web_remote::HOST_SETTING;
use crate::controller::Controller;
use crate::ui;
use qrcode::{Color, QrCode};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

/// The light border around the code, in modules. The standard asks for
/// four; phones' cameras read two, which keeps the code large beside the
/// section.
const QUIET_ZONE: usize = 2;

impl Controller {
    /// Shows the QR code while browsers are given the Web Remote at an
    /// address, and hides it otherwise.
    pub(crate) fn show_web_qr(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let settings = ui.global::<ui::NetworkSettings>();
        let image = self
            .web_address()
            .filter(|_| self.setting_on(HOST_SETTING))
            .and_then(|address| qr_image(&address));
        settings.set_show_web_qr(image.is_some());
        settings.set_web_qr(image.unwrap_or_default());
    }
}

/// `text` as a QR code: the side in modules, and whether each module is
/// dark, row by row, with the quiet zone around it. `None` if it is too
/// long for one.
pub(crate) fn qr_modules(text: &str) -> Option<(usize, Vec<bool>)> {
    let code = QrCode::new(text.as_bytes()).ok()?;
    let width = code.width();
    let colors = code.to_colors();
    let side = width + 2 * QUIET_ZONE;
    let mut dark = vec![false; side * side];
    for (index, color) in colors.iter().enumerate() {
        let (row, column) = (index / width, index % width);
        dark[(row + QUIET_ZONE) * side + column + QUIET_ZONE] = *color == Color::Dark;
    }
    Some((side, dark))
}

/// `text` as a QR code image, one pixel a module: drawn large with
/// pixelated scaling, so the edges stay sharp.
fn qr_image(text: &str) -> Option<Image> {
    let (side, dark) = qr_modules(text)?;
    let side_pixels = u32::try_from(side).ok()?;
    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(side_pixels, side_pixels);
    for (pixel, dark) in pixels.make_mut_slice().iter_mut().zip(dark) {
        let shade = if dark { 0 } else { 255 };
        *pixel = Rgba8Pixel::new(shade, shade, shade, 255);
    }
    Some(Image::from_rgba8(pixels))
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/networking/qr.rs"]
mod tests;
