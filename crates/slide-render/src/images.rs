//! Pictures on slides (ADR-0009): decoding stored WebP, GIF (its first
//! frame: the output engine plays them, ADR-0009) and SVG pictures, and drawing
//! them stretched to their frame, with rounded corners if asked.
//!
//! Pictures come from an [`ImageSource`] the program provides (the library
//! database, or a file's own pictures). Decoded pictures are kept, so a
//! picture used on many slides is decoded once. A program that decodes
//! faster itself (a browser) can hand them over decoded instead.

use crate::Placement;
use crate::shapes::paths::rounded_rectangle;
use model::{Crop, Frame, ImageBox, ImageId, ImageKind, MediaId, StoredImage};
use std::collections::HashMap;
use std::sync::Arc;

/// Where a renderer gets pictures from.
pub trait ImageSource: Send {
    /// The stored picture named `id`, or `None` if it isn't there.
    fn load(&self, id: &ImageId) -> Option<StoredImage>;

    /// Video `media`'s poster (ADR-0011), drawn where the video can't
    /// play. `None` (the default) draws a gray box instead.
    fn poster(&self, _media: &MediaId) -> Option<StoredImage> {
        None
    }
}

impl<F> ImageSource for F
where
    F: Fn(&ImageId) -> Option<StoredImage> + Send,
{
    fn load(&self, id: &ImageId) -> Option<StoredImage> {
        self(id)
    }
}

/// At most this many decoded pictures are kept; more empties the store
/// (they are decoded again when needed). A slide rarely has more than a
/// few, and a playlist's thumbnails are drawn one slide at a time.
const MAX_KEPT: usize = 48;

/// Below this many image pixels per picture pixel, a picture is shrunk
/// smoothly first: drawing a 4K photo into a thumbnail directly would
/// shimmer.
const SHRINK_BELOW: f32 = 0.5;

/// A decoded picture.
enum Decoded {
    /// Pixels, premultiplied RGBA.
    Raster(tiny_skia::Pixmap),
    /// A drawing, drawn at the size it is shown.
    Svg(Box<resvg::usvg::Tree>),
}

/// The renderer's pictures.
#[derive(Default)]
pub(crate) struct Images {
    source: Option<Box<dyn ImageSource>>,
    decoded: HashMap<ImageId, Option<Arc<Decoded>>>,
    /// Videos' posters. Only found ones are kept: a poster is made after
    /// its video is added, so a missing one is looked for again.
    posters: HashMap<MediaId, Arc<Decoded>>,
    /// Pictures and posters the program decoded itself, drawn before
    /// anything from the source, until it lets go of them.
    given: HashMap<ImageId, Arc<Decoded>>,
    given_posters: HashMap<MediaId, Arc<Decoded>>,
}

impl Images {
    pub(crate) fn set_source(&mut self, source: Box<dyn ImageSource>) {
        self.source = Some(source);
        self.decoded.clear();
        self.posters.clear();
    }

    /// Picture `id`, decoded by the program into `width` x `height`
    /// straight RGBA. False if the pixels don't make that size.
    pub(crate) fn give_picture(
        &mut self,
        id: ImageId,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> bool {
        let Some(decoded) = raster_of(width, height, rgba) else {
            return false;
        };
        self.given.insert(id, Arc::new(decoded));
        true
    }

    /// Video `media`'s poster, decoded by the program, as for
    /// [`Images::give_picture`].
    pub(crate) fn give_poster(
        &mut self,
        media: MediaId,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> bool {
        let Some(decoded) = raster_of(width, height, rgba) else {
            return false;
        };
        self.given_posters.insert(media, Arc::new(decoded));
        true
    }

    /// Lets go of every given picture and poster but these.
    pub(crate) fn keep_given(&mut self, pictures: &[ImageId], posters: &[MediaId]) {
        self.given.retain(|id, _| pictures.contains(id));
        self.given_posters
            .retain(|media, _| posters.contains(media));
    }

    /// Looks again for pictures that weren't found before.
    pub(crate) fn forget_missing(&mut self) {
        self.decoded.retain(|_, decoded| decoded.is_some());
    }

    /// Draws `video`'s poster into its frame (ADR-0011), cropped like it
    /// (ADR-0006). Returns false if it has none (or it can't be read).
    pub(crate) fn draw_poster(
        &mut self,
        video: &model::VideoBox,
        placement: Placement,
        mask: Option<&tiny_skia::Mask>,
        pixmap: &mut tiny_skia::Pixmap,
    ) -> bool {
        let known = self
            .given_posters
            .get(&video.media)
            .or_else(|| self.posters.get(&video.media));
        let poster = match known {
            Some(poster) => poster.clone(),
            None => {
                let Some(decoded) = self
                    .source
                    .as_ref()
                    .and_then(|source| source.poster(&video.media))
                    .and_then(|stored| decode(&stored))
                    .map(Arc::new)
                else {
                    return false;
                };
                if self.posters.len() >= MAX_KEPT {
                    self.posters.clear();
                }
                self.posters.insert(video.media.clone(), decoded.clone());
                decoded
            }
        };
        draw_decoded(
            &poster,
            video.frame,
            video.crop,
            video.corner_radius,
            placement,
            mask,
            pixmap,
        );
        true
    }

    /// Draws `image`'s picture into its frame. A picture that can't be
    /// found or read is left out (and logged once).
    pub(crate) fn draw(
        &mut self,
        image: &ImageBox,
        placement: Placement,
        mask: Option<&tiny_skia::Mask>,
        pixmap: &mut tiny_skia::Pixmap,
    ) {
        let Some(decoded) = self.decoded(&image.image) else {
            return;
        };
        draw_decoded(
            &decoded,
            image.frame,
            image.crop,
            image.corner_radius,
            placement,
            mask,
            pixmap,
        );
    }

    fn decoded(&mut self, id: &ImageId) -> Option<Arc<Decoded>> {
        if let Some(given) = self.given.get(id) {
            return Some(given.clone());
        }
        if let Some(found) = self.decoded.get(id) {
            return found.clone();
        }
        if self.decoded.len() >= MAX_KEPT {
            self.decoded.clear();
        }
        let decoded = match self.source.as_ref().and_then(|source| source.load(id)) {
            Some(stored) => decode(&stored).map(Arc::new),
            None => {
                tracing::warn!(image = id.as_str(), "a picture on a slide wasn't found");
                None
            }
        };
        self.decoded.insert(id.clone(), decoded.clone());
        decoded
    }
}

/// Draws a decoded picture stretched into `frame`, with rounded corners;
/// cropped (ADR-0006), only the part left, the whole picture drawn larger
/// around the frame and cut to it.
fn draw_decoded(
    decoded: &Decoded,
    frame: Frame,
    crop: Crop,
    corner_radius: u32,
    placement: Placement,
    mask: Option<&tiny_skia::Mask>,
    pixmap: &mut tiny_skia::Pixmap,
) {
    let scale = placement.scale;
    let left = placement.left + frame.x as f32 * scale;
    let top = placement.top + frame.y as f32 * scale;
    let width = frame.width as f32 * scale;
    let height = frame.height as f32 * scale;
    let radius = corner_radius as f32 * scale;
    let Some(path) = rounded_rectangle(left, top, width, height, radius) else {
        return;
    };
    let [whole_x, whole_y, whole_width, whole_height] = crop.whole(frame);
    let whole_left = placement.left + whole_x as f32 * scale;
    let whole_top = placement.top + whole_y as f32 * scale;
    let whole_width = whole_width as f32 * scale;
    let whole_height = whole_height as f32 * scale;
    let picture = match decoded {
        Decoded::Raster(picture) => shrunk(picture, whole_width, whole_height),
        Decoded::Svg(tree) => drawn_svg(tree, whole_width, whole_height),
    };
    let Some(picture) = picture else {
        return;
    };
    let picture = picture.as_ref();
    let transform = tiny_skia::Transform::from_row(
        whole_width / picture.width() as f32,
        0.0,
        0.0,
        whole_height / picture.height() as f32,
        whole_left,
        whole_top,
    );
    let paint = tiny_skia::Paint {
        shader: tiny_skia::Pattern::new(
            picture.as_ref(),
            tiny_skia::SpreadMode::Pad,
            tiny_skia::FilterQuality::Bicubic,
            1.0,
            transform,
        ),
        anti_alias: true,
        ..tiny_skia::Paint::default()
    };
    pixmap.fill_path(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        tiny_skia::Transform::identity(),
        mask,
    );
}

/// Decodes a stored picture.
fn decode(stored: &StoredImage) -> Option<Decoded> {
    let raster = |format| {
        let picture = image::load_from_memory_with_format(&stored.bytes, format)
            .map_err(|error| tracing::warn!(%error, image = stored.id.as_str(), "couldn't read a picture"))
            .ok()?
            .into_rgba8();
        let (width, height) = picture.dimensions();
        let mut data = picture.into_raw();
        premultiply(&mut data);
        tiny_skia::Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(width, height)?)
            .map(Decoded::Raster)
    };
    match stored.kind {
        ImageKind::WebP => raster(image::ImageFormat::WebP),
        // The first frame: the output engine plays the animation itself
        // (ADR-0009).
        ImageKind::Gif => raster(image::ImageFormat::Gif),
        ImageKind::Svg => resvg::usvg::Tree::from_data(
            &stored.bytes,
            &resvg::usvg::Options::default(),
        )
        .map_err(
            |error| tracing::warn!(%error, image = stored.id.as_str(), "couldn't read a drawing"),
        )
        .ok()
        .map(|tree| Decoded::Svg(Box::new(tree))),
    }
}

/// `width` x `height` straight RGBA pixels as a decoded picture; `None` if
/// they don't make that size.
fn raster_of(width: u32, height: u32, mut rgba: Vec<u8>) -> Option<Decoded> {
    premultiply(&mut rgba);
    tiny_skia::Pixmap::from_vec(rgba, tiny_skia::IntSize::from_wh(width, height)?)
        .map(Decoded::Raster)
}

/// Straight RGBA to premultiplied, as tiny-skia stores pixels.
fn premultiply(data: &mut [u8]) {
    for pixel in data.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha < 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u32::from(*channel) * alpha + 127) / 255) as u8;
            }
        }
    }
}

/// The picture to draw into a `width` x `height` box: itself, or smoothly
/// shrunk when it is far larger than the box.
fn shrunk(
    picture: &tiny_skia::Pixmap,
    width: f32,
    height: f32,
) -> Option<std::borrow::Cow<'_, tiny_skia::Pixmap>> {
    let scale = (width / picture.width() as f32).max(height / picture.height() as f32);
    if scale >= SHRINK_BELOW {
        return Some(std::borrow::Cow::Borrowed(picture));
    }
    let target_width = (width.ceil() as u32).max(1);
    let target_height = (height.ceil() as u32).max(1);
    let source =
        image::RgbaImage::from_raw(picture.width(), picture.height(), picture.data().to_vec())?;
    // Premultiplied pixels shrink correctly with a plain filter.
    let small = image::imageops::resize(
        &source,
        target_width,
        target_height,
        image::imageops::FilterType::Triangle,
    );
    tiny_skia::Pixmap::from_vec(
        small.into_raw(),
        tiny_skia::IntSize::from_wh(target_width, target_height)?,
    )
    .map(std::borrow::Cow::Owned)
}

/// A drawing drawn at `width` x `height` pixels.
fn drawn_svg(
    tree: &resvg::usvg::Tree,
    width: f32,
    height: f32,
) -> Option<std::borrow::Cow<'static, tiny_skia::Pixmap>> {
    let target_width = (width.ceil() as u32).max(1);
    let target_height = (height.ceil() as u32).max(1);
    // resvg has its own (older) tiny-skia; its pixels are laid out the same.
    let mut drawn = resvg::tiny_skia::Pixmap::new(target_width, target_height)?;
    let size = tree.size();
    let transform = resvg::tiny_skia::Transform::from_scale(
        target_width as f32 / size.width(),
        target_height as f32 / size.height(),
    );
    resvg::render(tree, transform, &mut drawn.as_mut());
    tiny_skia::Pixmap::from_vec(
        drawn.take(),
        tiny_skia::IntSize::from_wh(target_width, target_height)?,
    )
    .map(std::borrow::Cow::Owned)
}

#[cfg(test)]
#[path = "../tests/unit/images.rs"]
mod tests;
