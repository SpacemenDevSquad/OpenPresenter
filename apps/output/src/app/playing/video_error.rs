//! A video that can't play says so on the display.

use crate::app::running::Running;
use model::Slide;
use slide_render::SlideRenderer;

impl Running {
    /// Player `id` can't play its video (ADR-0011): it stops, and a message
    /// shows in its place, saying why as far as is known.
    pub(crate) fn video_failed(&mut self, id: u64) {
        if let Some(playing) = self.playing.iter_mut().find(|playing| playing.id == id) {
            playing.player = None;
        }
        self.show_video_message(id);
    }

    /// Draws the message for player `id`'s video, which can't play, into
    /// its texture, and shows it on every output.
    pub(crate) fn show_video_message(&mut self, id: u64) {
        let Some(playing) = self.playing.iter().find(|playing| playing.id == id) else {
            return;
        };
        let (width, height) = playing.texture.size();
        let missing = playing.file.as_ref().is_none_or(|file| !file.is_file());
        let decoder = match crate::video::decoders::chosen() {
            protocol::VideoDecoder::Auto => None,
            protocol::VideoDecoder::Hardware => Some(
                "This video can't play with hardware decoding.\nChoose Auto in Settings → Video → Video decoder.",
            ),
            protocol::VideoDecoder::Software => Some(
                "This video can't play with software decoding.\nChoose Auto in Settings → Video → Video decoder.",
            ),
        };
        let text = match playing.state {
            // The most useful thing to say first.
            _ if missing => "Video File Missing\nPlease add video",
            model::MediaState::Converting => {
                "This video is still converting.\nIt will play here once it's ready."
            }
            // The decoder chosen may be why.
            _ if decoder.is_some() => decoder.unwrap_or_default(),
            model::MediaState::Original => {
                "This computer can't play this video.\nTurn on video conversion in Settings → Video to play it."
            }
            model::MediaState::Unconvertible => {
                "This video couldn't be converted or played on this computer."
            }
            model::MediaState::Converted => "This video can't be played.",
        };
        let renderer = self.badge_renderer.get_or_insert_with(SlideRenderer::new);
        let message = match video_message(renderer, text, width, height) {
            Ok(message) => message,
            Err(error) => {
                tracing::warn!(%error, "couldn't draw the video's message");
                return;
            }
        };
        let Some(gpu) = &self.gpu else {
            return;
        };
        let Some(playing) = self.playing.iter().find(|playing| playing.id == id) else {
            return;
        };
        gpu.write_video_frame(&playing.texture, width, height, width * 4, &message.rgba);
        for output in &self.outputs {
            if let Some((_, _, composer)) = &output.composer {
                composer.compose(gpu);
                output.window().request_redraw();
            }
        }
    }
}

/// A video's message (ADR-0011), drawn at the video's size:
/// light text, centered, on gray (so the video's shape shows on black).
fn video_message(
    renderer: &mut SlideRenderer,
    text: &str,
    width: u32,
    height: u32,
) -> Result<slide_render::RenderedSlide, slide_render::RenderError> {
    let size = model::SlideSize {
        width: width.max(1),
        height: height.max(1),
    };
    let mut background = model::Rectangle::new_on(size);
    background.frame = model::Frame {
        x: 0,
        y: 0,
        width: size.width,
        height: size.height,
        rotation: 0,
    };
    background.fill = model::Color::rgb(0x3A, 0x3A, 0x45);
    let mut message = model::TextBox::filling(size, text);
    message.style.font_size = (size.height / 18).max(8);
    message.style.color = model::Color::rgb(0xE8, 0xE8, 0xEE);
    let slide = Slide {
        elements: vec![
            model::Element::Rectangle(background),
            model::Element::Text(message),
        ],
        ..Slide::default()
    };
    renderer.render(&slide, size, size.width, size.height)
}

#[cfg(test)]
#[path = "../../../tests/unit/app/playing/video_error.rs"]
mod tests;
