//! Settings → Video → Video decoder (ADR-0011): which decoders the output
//! engine plays videos with. Kept in the operator's settings and sent to
//! the output engine after connecting and whenever it changes.

use crate::controller::Controller;
use crate::ui;
use protocol::{Command, VideoDecoder};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

/// Settings key: "auto" (or none), "hardware" or "software".
const DECODER_SETTING: &str = "video.decoder";

/// The menu's choices, in order.
const CHOICES: [VideoDecoder; 3] = [
    VideoDecoder::Auto,
    VideoDecoder::Hardware,
    VideoDecoder::Software,
];

impl Controller {
    /// The decoder chosen (Auto unless changed).
    fn video_decoder(&self) -> VideoDecoder {
        self.database()
            .and_then(|database| database.setting(DECODER_SETTING).ok().flatten())
            .map_or(VideoDecoder::Auto, |saved| from_setting(&saved))
    }

    /// The menu's choice `index`: saved and sent.
    pub fn set_video_decoder(&mut self, index: i32) {
        let Some(choice) = usize::try_from(index)
            .ok()
            .and_then(|index| CHOICES.get(index).copied())
        else {
            return;
        };
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(DECODER_SETTING, to_setting(choice))
        {
            tracing::warn!(%error, "couldn't save the video decoder");
        }
        self.send_video_decoder();
    }

    /// Tells the output engine the decoder (after connecting, and when it
    /// changes), and shows it in the menu.
    pub(crate) fn send_video_decoder(&self) {
        self.link.send(Command::SetVideoDecoder {
            decoder: self.video_decoder(),
        });
        self.show_video_decoder();
    }

    /// Shows the decoder in Settings → Video's menu.
    pub(crate) fn show_video_decoder(&self) {
        let choice = self.video_decoder();
        if let Some(ui) = self.ui.upgrade() {
            let settings = ui.global::<ui::VideoSettings>();
            let names: Vec<SharedString> =
                CHOICES.iter().map(|&choice| name(choice).into()).collect();
            settings.set_decoder_names(ModelRc::new(VecModel::from(names)));
            let index = CHOICES
                .iter()
                .position(|&known| known == choice)
                .unwrap_or(0);
            settings.set_decoder(index as i32);
        }
    }
}

/// The saved word for `choice`.
fn to_setting(choice: VideoDecoder) -> &'static str {
    match choice {
        VideoDecoder::Auto => "auto",
        VideoDecoder::Hardware => "hardware",
        VideoDecoder::Software => "software",
    }
}

/// The choice a saved word stands for: Auto for anything else.
fn from_setting(saved: &str) -> VideoDecoder {
    match saved {
        "hardware" => VideoDecoder::Hardware,
        "software" => VideoDecoder::Software,
        _ => VideoDecoder::Auto,
    }
}

/// The menu's words for `choice`, with this system's hardware decoders.
fn name(choice: VideoDecoder) -> String {
    match choice {
        VideoDecoder::Auto => "Auto".into(),
        VideoDecoder::Hardware => format!("Hardware ({HARDWARE})"),
        VideoDecoder::Software => "Software".into(),
    }
}

/// This system's hardware video decoders.
#[cfg(target_os = "macos")]
const HARDWARE: &str = "VideoToolbox";
#[cfg(target_os = "windows")]
const HARDWARE: &str = "Direct3D 11";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const HARDWARE: &str = "VA-API";

#[cfg(test)]
#[path = "../../../../tests/unit/controller/media/videos/decoder.rs"]
mod tests;
