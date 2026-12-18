//! Decoded HEVC pictures (brightness and color, "YUV") into RGBA, and the
//! turns and crops a HEIC file asks for afterwards.

use gstreamer::glib;
use gstreamer_video::prelude::*;
use image::{RgbaImage, imageops};
use {gstreamer as gst, gstreamer_video as gst_video};

/// How a picture's colors are stored: the `nclx` part of a HEIC file, or
/// what the HEVC stream says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Colors {
    /// The matrix's number (ITU-T H.273): 0 is RGB, 1 BT.709, 5 and 6
    /// BT.601, 9 BT.2020.
    pub(crate) matrix: u16,
    /// Whether values use the whole range (iPhones) or 16–235.
    pub(crate) full_range: bool,
}

impl Colors {
    /// What the decoder says the stream uses, when the file doesn't.
    pub(crate) fn of_stream(colorimetry: &gst_video::VideoColorimetry) -> Self {
        use gst_video::VideoColorMatrix as Matrix;
        let matrix = match colorimetry.matrix() {
            Matrix::Rgb => 0,
            Matrix::Bt709 => 1,
            Matrix::Bt2020 => 9,
            Matrix::Smpte240m => 7,
            _ => 6,
        };
        Self {
            matrix,
            // Unknown counts as full, as most HEIC pictures are.
            full_range: colorimetry.range() != gst_video::VideoColorRange::Range16_235,
        }
    }

    /// The red and blue weights of the matrix (Kr, Kb).
    fn weights(self) -> Option<(f32, f32)> {
        match self.matrix {
            0 => None,
            1 => Some((0.2126, 0.0722)),
            7 => Some((0.212, 0.087)),
            9 | 10 => Some((0.2627, 0.0593)),
            _ => Some((0.299, 0.114)),
        }
    }
}

/// Something done to the picture after decoding, in the file's order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Turn {
    /// Cut to a clean aperture (`clap`): its size, and how far its center
    /// is from the picture's.
    Crop {
        width: f64,
        height: f64,
        horizontal: f64,
        vertical: f64,
    },
    /// Turned anticlockwise this many quarters (`irot`).
    Rotate(u8),
    /// Mirrored (`imir`).
    Mirror { top_to_bottom: bool },
}

/// Draws a decoded tile into `picture` with its top left at (`left`,
/// `top`); what falls outside is left out.
pub(crate) fn place(
    frame: &gst_video::VideoFrameRef<&gst::BufferRef>,
    colors: Colors,
    picture: &mut RgbaImage,
    left: u32,
    top: u32,
) -> Result<(), glib::BoolError> {
    let info = frame.info();
    let format = info.format_info();
    let gray = format.n_components() == 1;
    let components = if gray { 1 } else { 3 };
    let mut planes = Vec::new();
    for component in 0..components {
        planes.push((
            frame.comp_data(u32::from(component))?,
            info.comp_stride(component) as usize,
            info.comp_pstride(component) as usize,
            format.w_sub()[usize::from(component)],
            format.h_sub()[usize::from(component)],
        ));
    }
    let depth = format.depth()[0];
    let most = ((1u32 << depth) - 1) as f32;
    let middle = (1u32 << (depth - 1)) as f32;
    let scale = (1u32 << (depth - 8)) as f32;
    let width = info.width().min(picture.width().saturating_sub(left));
    let height = info.height().min(picture.height().saturating_sub(top));
    let weights = colors.weights();
    let to_byte = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
    for y in 0..height {
        for x in 0..width {
            let mut values = [middle; 3];
            for (component, (data, stride, step, w_sub, h_sub)) in planes.iter().enumerate() {
                let at = (y >> h_sub) as usize * stride + (x >> w_sub) as usize * step;
                values[component] = match *step {
                    1 => f32::from(data.get(at).copied().unwrap_or(0)),
                    _ => f32::from(u16::from_le_bytes([
                        data.get(at).copied().unwrap_or(0),
                        data.get(at + 1).copied().unwrap_or(0),
                    ])),
                };
            }
            let [luma, blue, red] = values;
            let (luma, blue, red) = if colors.full_range {
                (luma / most, (blue - middle) / most, (red - middle) / most)
            } else {
                (
                    (luma - 16.0 * scale) / (219.0 * scale),
                    (blue - middle) / (224.0 * scale),
                    (red - middle) / (224.0 * scale),
                )
            };
            let pixel = match weights {
                // Stored as green, blue, red.
                None => [to_byte(red + 0.5), to_byte(luma), to_byte(blue + 0.5), 255],
                Some((kr, kb)) => {
                    let kg = 1.0 - kr - kb;
                    let r = luma + 2.0 * (1.0 - kr) * red;
                    let b = luma + 2.0 * (1.0 - kb) * blue;
                    let g = (luma - kr * r - kb * b) / kg;
                    [to_byte(r), to_byte(g), to_byte(b), 255]
                }
            };
            picture.put_pixel(left + x, top + y, image::Rgba(pixel));
        }
    }
    Ok(())
}

/// Does `turn` to the picture.
pub(crate) fn apply(picture: RgbaImage, turn: Turn) -> RgbaImage {
    match turn {
        Turn::Rotate(1) => imageops::rotate270(&picture),
        Turn::Rotate(2) => imageops::rotate180(&picture),
        Turn::Rotate(3) => imageops::rotate90(&picture),
        Turn::Rotate(_) => picture,
        Turn::Mirror {
            top_to_bottom: false,
        } => imageops::flip_horizontal(&picture),
        Turn::Mirror {
            top_to_bottom: true,
        } => imageops::flip_vertical(&picture),
        Turn::Crop {
            width,
            height,
            horizontal,
            vertical,
        } => {
            let (full_width, full_height) =
                (f64::from(picture.width()), f64::from(picture.height()));
            let left = horizontal + (full_width - 1.0) / 2.0 - (width - 1.0) / 2.0;
            let top = vertical + (full_height - 1.0) / 2.0 - (height - 1.0) / 2.0;
            let fits = width >= 1.0
                && height >= 1.0
                && left >= -0.5
                && top >= -0.5
                && left + width <= full_width + 0.5
                && top + height <= full_height + 0.5;
            if !fits {
                // A crop that makes no sense (or NaN) is left out.
                return picture;
            }
            let (left, top) = (left.round().max(0.0) as u32, top.round().max(0.0) as u32);
            let width = (width.round() as u32).min(picture.width() - left);
            let height = (height.round() as u32).min(picture.height() - top);
            imageops::crop_imm(&picture, left, top, width, height).to_image()
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/pictures/heic/pixels.rs"]
mod tests;
