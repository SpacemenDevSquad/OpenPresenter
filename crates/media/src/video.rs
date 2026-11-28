//! Adding a video (ADR-0037): every video is stored as **H.264 MP4**
//! (sound as AAC), without metadata, at most 4K, named by a fingerprint of
//! the stored file and kept once in the media folder.
//!
//! - A video that already is H.264 (sound AAC or none) and fits 4K is only
//!   **rewritten** into MP4: fast, and no quality is lost.
//! - Anything else is **converted** with the computer's own encoder
//!   (VideoToolbox, Media Foundation, VA-API…); nothing like x264 is
//!   bundled. A computer without one is told to convert the video first,
//!   for example with HandBrake.
//!
//! Both go through GStreamer, on the caller's (background) thread, and
//! report their progress.

use crate::MediaError;
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_pbutils::prelude::DiscovererStreamInfoExt;
use model::{MediaHasher, MediaId, MediaKind, MediaState, StoredMedia};
use std::io::Read;
use std::path::{Path, PathBuf};

/// File extensions the Add Video dialog offers.
pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "m4v", "mov", "webm", "mkv", "avi"];

/// How long reading a video's details may take before giving up.
const DISCOVER_TIMEOUT_SECONDS: u64 = 15;

/// The largest a stored video can be (Settings → Video → Set max imported
/// video resolution, ADR-0048), by its shorter side: 2160 lines (4K, the
/// largest kept, as for pictures), 1440, 1080, 720 or 480. Either way
/// round: a 1080 limit keeps landscape videos within 1920 × 1080 and
/// portrait ones within 1080 × 1920.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaxResolution(u32);

impl MaxResolution {
    /// 4K: the largest any video is kept, and the limit unless the user
    /// sets a smaller one.
    pub const UHD: Self = Self(2160);

    /// The limits offered, largest first.
    pub const CHOICES: [Self; 5] = [Self(2160), Self(1440), Self(1080), Self(720), Self(480)];

    /// The limit with this many lines (its shorter side), if offered.
    pub fn from_lines(lines: u32) -> Option<Self> {
        Self::CHOICES.into_iter().find(|choice| choice.0 == lines)
    }

    /// Its shorter side, in pixels: 2160, 1440, 1080, 720 or 480.
    pub fn lines(self) -> u32 {
        self.0
    }

    /// What it is called: "4K (2160p)", "1080p"…
    pub fn name(self) -> String {
        match self.0 {
            2160 => "4K (2160p)".into(),
            lines => format!("{lines}p"),
        }
    }

    /// Its longer and shorter sides (16:9; 480p is 854 × 480).
    fn sides(self) -> (u32, u32) {
        let long = (self.0 * 16).div_ceil(9);
        (long + long % 2, self.0)
    }
}

/// The computer's own H.264 encoders, best first (ADR-0037).
#[cfg(target_os = "macos")]
const VIDEO_ENCODERS: &[&str] = &["vtenc_h264_hw", "vtenc_h264"];
#[cfg(target_os = "windows")]
const VIDEO_ENCODERS: &[&str] = &["mfh264enc", "nvh264enc", "qsvh264enc", "amfh264enc"];
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const VIDEO_ENCODERS: &[&str] = &["vah264enc", "vaapih264enc", "v4l2h264enc"];

/// AAC encoders for the sound, best first.
#[cfg(target_os = "macos")]
const AUDIO_ENCODERS: &[&str] = &["atenc"];
#[cfg(target_os = "windows")]
const AUDIO_ENCODERS: &[&str] = &["mfaacenc"];
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const AUDIO_ENCODERS: &[&str] = &["avenc_aac", "fdkaacenc", "voaacenc"];

/// What a video file holds, as far as storing it is concerned.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Probe {
    width: u32,
    height: u32,
    duration_ms: u64,
    /// The video is H.264 already.
    h264: bool,
    /// Its sound: `None` for none, `Some(true)` if it is AAC already.
    audio: Option<bool>,
}

/// The media folder's folder for copies waiting to be converted.
pub const CONVERTING_FOLDER: &str = "converting";

/// Adds the video at `path` (ADR-0039): reads it, names it by a fingerprint
/// of the file, and copies it into `media_folder`. With `convert`, the
/// copy waits in the `converting` folder for [`convert_video`]; without, it
/// is kept as it is. `known` looks up a video already added from the same
/// file: if its file is there, nothing is copied again. Reads the whole
/// file: call it off the UI thread.
pub fn add_video(
    path: &Path,
    media_folder: &Path,
    convert: bool,
    known: impl Fn(&MediaId) -> Option<StoredMedia>,
) -> Result<StoredMedia, MediaError> {
    let probe = probe(path)?;
    add_media(
        path,
        media_folder,
        convert,
        known,
        (
            MediaKind::Video,
            probe.width,
            probe.height,
            probe.duration_ms,
        ),
    )
}

/// File extensions of sounds that can be added (ADR-0055).
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "aif", "aiff", "wma",
];

/// Adds the sound at `path` (ADR-0055), as [`add_video`] adds a video: named
/// by a fingerprint and copied into `media_folder`, waiting in the
/// `converting` folder for [`convert_video`] with `convert`. Reads the
/// whole file: call it off the UI thread.
pub fn add_audio(
    path: &Path,
    media_folder: &Path,
    convert: bool,
    known: impl Fn(&MediaId) -> Option<StoredMedia>,
) -> Result<StoredMedia, MediaError> {
    let probe = probe_audio(path)?;
    add_media(
        path,
        media_folder,
        convert,
        known,
        (MediaKind::Audio, 0, 0, probe.duration_ms),
    )
}

/// Copies a video or sound into the media folder (see [`add_video`]):
/// `details` are its kind, width, height and length.
fn add_media(
    path: &Path,
    media_folder: &Path,
    convert: bool,
    known: impl Fn(&MediaId) -> Option<StoredMedia>,
    (kind, width, height, duration_ms): (MediaKind, u32, u32, u64),
) -> Result<StoredMedia, MediaError> {
    let id = fingerprint(path)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Some(mut stored) = known(&id)
        && media_folder.join(&stored.file).is_file()
    {
        if stored.name.is_empty() {
            stored.name = name;
        }
        return Ok(stored);
    }
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .filter(|extension| !extension.is_empty())
        .unwrap_or_else(|| "media".into());
    let (file, state) = if convert {
        (
            format!("{CONVERTING_FOLDER}/{}.{extension}", id.as_str()),
            MediaState::Converting,
        )
    } else {
        (format!("{}.{extension}", id.as_str()), MediaState::Original)
    };
    copy_into(path, &media_folder.join(&file))?;
    Ok(StoredMedia {
        id,
        width,
        height,
        duration_ms,
        file,
        state,
        name,
        kind,
    })
}

/// Converts a video waiting in the `converting` folder to H.264 MP4 as
/// `<name>.mp4` (ADR-0038, ADR-0039), keeping its name; a sound to AAC as
/// `<name>.m4a` (ADR-0055; AAC is only rewritten, and `max` doesn't
/// apply). The waiting copy
/// stays: it may be playing on screen. Delete it with
/// [`remove_waiting_copy`] once it isn't (ADR-0040). A video larger than
/// `max` is shrunk to fit it (ADR-0048). `progress` is called with 0.0 to
/// 1.0. If it can't be converted, the copy is kept as it was
/// ([`MediaState::Unconvertible`]) and the error returned with it. Slow:
/// call it off the UI thread.
pub fn convert_video(
    media: &StoredMedia,
    media_folder: &Path,
    max: MaxResolution,
    progress: impl Fn(f32),
) -> Result<StoredMedia, Box<(StoredMedia, MediaError)>> {
    let waiting = media_folder.join(&media.file);
    let sound = media.kind == MediaKind::Audio;
    let file = format!(
        "{}.{}",
        media.id.as_str(),
        if sound { "m4a" } else { "mp4" }
    );
    let destination = media_folder.join(&file);
    // Written under a temporary name, so a half-written file is never taken
    // for the video.
    let partial = media_folder.join(format!(".{file}.partial"));
    let converted = (|| {
        if sound {
            let probe = probe_audio(&waiting)?;
            run(
                &audio_pipeline(probe.aac)?,
                &waiting,
                &partial,
                probe.duration_ms,
                &progress,
            )?;
            std::fs::rename(&partial, &destination).map_err(|source| MediaError::Io {
                path: destination.clone(),
                source,
            })?;
            return Ok(StoredMedia {
                duration_ms: probe_audio(&destination)?.duration_ms,
                file: file.clone(),
                state: MediaState::Converted,
                ..media.clone()
            });
        }
        let probe = probe(&waiting)?;
        let pipeline = if probe.h264 && probe.audio != Some(false) && fits(&probe, max) {
            rewrite_pipeline(&probe)
        } else {
            convert_pipeline(&probe, max)?
        };
        run(&pipeline, &waiting, &partial, probe.duration_ms, &progress)?;
        std::fs::rename(&partial, &destination).map_err(|source| MediaError::Io {
            path: destination.clone(),
            source,
        })?;
        let stored = self::probe(&destination)?;
        Ok(StoredMedia {
            id: media.id.clone(),
            width: stored.width,
            height: stored.height,
            duration_ms: stored.duration_ms,
            file: file.clone(),
            state: MediaState::Converted,
            name: media.name.clone(),
            kind: MediaKind::Video,
        })
    })();
    match converted {
        Ok(stored) => Ok(stored),
        Err(error) => {
            let _ = std::fs::remove_file(&partial);
            // Kept as it was, out of the waiting folder.
            let name = waiting
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let kept = if std::fs::rename(&waiting, media_folder.join(&name)).is_ok() {
                let _ = std::fs::remove_dir(media_folder.join(CONVERTING_FOLDER));
                name
            } else {
                media.file.clone()
            };
            Err(Box::new((
                StoredMedia {
                    file: kept,
                    state: MediaState::Unconvertible,
                    ..media.clone()
                },
                error,
            )))
        }
    }
}

/// Deletes a converted video's waiting copy (`file`, relative to the media
/// folder), and the `converting` folder once it is empty (ADR-0040).
pub fn remove_waiting_copy(media_folder: &Path, file: &str) {
    match std::fs::remove_file(media_folder.join(file)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, file, "couldn't delete a converted video's copy"),
    }
    // Only removed once empty (another video may be waiting).
    let _ = std::fs::remove_dir(media_folder.join(CONVERTING_FOLDER));
}

/// Tidies the media folder at startup (ADR-0040), after a crash or a forced
/// quit: deletes half-written files, waiting copies and videos the
/// database doesn't know (`recorded` answers, for a video's name, the file
/// it is recorded with), and the `converting` folder once it is empty.
/// Returns how many files were deleted. Only call it while nothing is being
/// added or converted.
pub fn tidy_media_folder(
    media_folder: &Path,
    recorded: impl Fn(&MediaId) -> Option<String>,
) -> usize {
    let mut deleted = 0;
    let mut tidy = |folder: &Path, prefix: &str| {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let half_written = name.ends_with(".partial");
            let known = name
                .split('.')
                .next()
                .and_then(MediaId::from_hex)
                .and_then(|id| recorded(&id))
                .is_some_and(|file| file == format!("{prefix}{name}"));
            if (half_written || !known) && std::fs::remove_file(&path).is_ok() {
                tracing::info!(file = name, "removed a leftover video file");
                deleted += 1;
            }
        }
    };
    tidy(
        &media_folder.join(CONVERTING_FOLDER),
        &format!("{CONVERTING_FOLDER}/"),
    );
    tidy(media_folder, "");
    let _ = std::fs::remove_dir(media_folder.join(CONVERTING_FOLDER));
    deleted
}

/// Copies a file into the media folder, under a temporary name first (so a
/// half-copied file is never taken for a video).
fn copy_into(from: &Path, to: &Path) -> Result<(), MediaError> {
    let io = |source| MediaError::Io {
        path: to.to_path_buf(),
        source,
    };
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(io)?;
    }
    let partial = to.with_extension("partial");
    std::fs::copy(from, &partial)
        .and_then(|_| std::fs::rename(&partial, to))
        .map_err(|source| {
            let _ = std::fs::remove_file(&partial);
            io(source)
        })
}

/// The video's size, length and codecs, from GStreamer.
fn probe(path: &Path) -> Result<Probe, MediaError> {
    crate::gstreamer_setup::init().map_err(|error| MediaError::Convert(error.to_string()))?;
    let uri = file_uri(path)?;
    let discoverer =
        gstreamer_pbutils::Discoverer::new(gst::ClockTime::from_seconds(DISCOVER_TIMEOUT_SECONDS))
            .map_err(|error| MediaError::Convert(error.to_string()))?;
    let info = discoverer
        .discover_uri(&uri)
        .map_err(|error| MediaError::NotAVideo(error.to_string()))?;
    let stream = info
        .video_streams()
        .into_iter()
        .next()
        .ok_or_else(|| MediaError::NotAVideo("it has no video".into()))?;
    let codec = |caps: Option<gst::Caps>| {
        caps.and_then(|caps| {
            caps.structure(0)
                .map(|structure| structure.name().to_string())
        })
        .unwrap_or_default()
    };
    let audio = info.audio_streams().into_iter().next().map(|audio| {
        DiscovererStreamInfoExt::caps(&audio).is_some_and(|caps| {
            caps.structure(0).is_some_and(|structure| {
                structure.name() == "audio/mpeg"
                    && structure.get::<i32>("mpegversion").ok() == Some(4)
            })
        })
    });
    Ok(Probe {
        width: stream.width(),
        height: stream.height(),
        duration_ms: info.duration().map_or(0, |duration| duration.mseconds()),
        h264: codec(DiscovererStreamInfoExt::caps(&stream)) == "video/x-h264",
        audio,
    })
}

/// What a sound file holds, as far as storing it is concerned.
struct AudioProbe {
    duration_ms: u64,
    /// The sound is AAC already: only rewritten.
    aac: bool,
}

/// Reads a sound file's length and codec (ADR-0055).
fn probe_audio(path: &Path) -> Result<AudioProbe, MediaError> {
    crate::gstreamer_setup::init().map_err(|error| MediaError::Convert(error.to_string()))?;
    let uri = file_uri(path)?;
    let discoverer =
        gstreamer_pbutils::Discoverer::new(gst::ClockTime::from_seconds(DISCOVER_TIMEOUT_SECONDS))
            .map_err(|error| MediaError::Convert(error.to_string()))?;
    let info = discoverer
        .discover_uri(&uri)
        .map_err(|error| MediaError::NotAudio(error.to_string()))?;
    let stream = info
        .audio_streams()
        .into_iter()
        .next()
        .ok_or_else(|| MediaError::NotAudio("it has no sound".into()))?;
    let aac = DiscovererStreamInfoExt::caps(&stream).is_some_and(|caps| {
        caps.structure(0).is_some_and(|structure| {
            structure.name() == "audio/mpeg" && structure.get::<i32>("mpegversion").ok() == Some(4)
        })
    });
    Ok(AudioProbe {
        duration_ms: info.duration().map_or(0, |duration| duration.mseconds()),
        aac,
    })
}

/// Stores a sound as AAC in M4A (ADR-0055): AAC is only rewritten, anything
/// else is converted with the computer's own AAC encoder.
fn audio_pipeline(aac: bool) -> Result<String, MediaError> {
    crate::gstreamer_setup::init().map_err(|error| MediaError::Convert(error.to_string()))?;
    let middle = if aac {
        "parsebin ! audio/mpeg ! aacparse".to_string()
    } else {
        let encoder = AUDIO_ENCODERS
            .iter()
            .copied()
            .find(|name| gst::ElementFactory::find(name).is_some())
            .ok_or_else(|| {
                MediaError::Convert(
                    "this computer has no AAC sound encoder OpenPresenter can use".into(),
                )
            })?;
        format!("decodebin ! audioconvert ! audioresample ! {encoder} ! aacparse")
    };
    Ok(format!(
        "filesrc name=source ! {middle} ! queue ! mp4mux name=mux faststart=true ! filesink name=sink"
    ))
}

fn file_uri(path: &Path) -> Result<String, MediaError> {
    let absolute = std::path::absolute(path).map_err(|source| MediaError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    gst::glib::filename_to_uri(&absolute, None)
        .map(|uri| uri.to_string())
        .map_err(|error| MediaError::NotAVideo(error.to_string()))
}

fn fits(probe: &Probe, max: MaxResolution) -> bool {
    stored_size(probe.width, probe.height, max) == (probe.width, probe.height)
}

/// The size a video is stored at: shrunk (never enlarged) to fit `max`
/// either way round, keeping its shape, with even sides (H.264 needs them).
fn stored_size(width: u32, height: u32, max: MaxResolution) -> (u32, u32) {
    let (long, short) = max.sides();
    let (max_width, max_height) = if width >= height {
        (long, short)
    } else {
        (short, long)
    };
    if width <= max_width && height <= max_height {
        return (width, height);
    }
    let scale =
        (f64::from(max_width) / f64::from(width)).min(f64::from(max_height) / f64::from(height));
    let even = |side: u32| ((f64::from(side) * scale / 2.0).round() as u32 * 2).max(2);
    (even(width), even(height))
}

/// Rewrites an H.264 video (and AAC sound) into MP4 as it is.
fn rewrite_pipeline(probe: &Probe) -> String {
    let mut description = String::from(
        "filesrc name=source ! parsebin name=parse \
         parse. ! video/x-h264 ! h264parse ! queue ! mux.",
    );
    if probe.audio.is_some() {
        description.push_str(" parse. ! audio/mpeg ! aacparse ! queue ! mux.");
    }
    description.push_str(" mp4mux name=mux faststart=true ! filesink name=sink");
    description
}

/// Converts a video to H.264 (and its sound to AAC) with the computer's
/// own encoders, shrunk to fit `max`.
fn convert_pipeline(probe: &Probe, max: MaxResolution) -> Result<String, MediaError> {
    crate::gstreamer_setup::init().map_err(|error| MediaError::Convert(error.to_string()))?;
    fn first_available(names: &[&'static str]) -> Option<&'static str> {
        names
            .iter()
            .copied()
            .find(|name| gst::ElementFactory::find(name).is_some())
    }
    let video_encoder = first_available(VIDEO_ENCODERS).ok_or_else(|| {
        MediaError::Convert(
            "this computer has no H.264 video encoder OpenPresenter can use. Convert the \
             video to H.264 MP4 first, for example with HandBrake"
                .into(),
        )
    })?;
    let (width, height) = stored_size(probe.width, probe.height, max);
    let mut description = format!(
        "filesrc name=source ! decodebin name=decode \
         decode. ! queue ! videoconvert ! videoscale ! video/x-raw,width={width},height={height} \
         ! {video_encoder} ! h264parse ! queue ! mux."
    );
    if probe.audio.is_some() {
        let audio_encoder = first_available(AUDIO_ENCODERS).ok_or_else(|| {
            MediaError::Convert(
                "this computer has no AAC sound encoder OpenPresenter can use. Convert the \
                 video to H.264 MP4 first, for example with HandBrake"
                    .into(),
            )
        })?;
        description.push_str(&format!(
            " decode. ! queue ! audioconvert ! audioresample ! {audio_encoder} ! aacparse ! queue ! mux."
        ));
    }
    description.push_str(" mp4mux name=mux faststart=true ! filesink name=sink");
    Ok(description)
}

/// Runs a storing pipeline from `input` to `output`, reporting progress
/// (from the position against `duration_ms`), until it ends or fails.
fn run(
    description: &str,
    input: &Path,
    output: &Path,
    duration_ms: u64,
    progress: &impl Fn(f32),
) -> Result<(), MediaError> {
    let failed = |what: &dyn std::fmt::Display| MediaError::Convert(what.to_string());
    let pipeline = gst::parse::launch(description)
        .map_err(|error| failed(&error))?
        .downcast::<gst::Pipeline>()
        .map_err(|_| failed(&"not a pipeline"))?;
    let element = |name: &str| {
        pipeline
            .by_name(name)
            .ok_or_else(|| failed(&format!("the {name} is missing")))
    };
    element("source")?.set_property("location", path_text(input));
    element("sink")?.set_property("location", path_text(output));
    // No metadata (camera, location, editor) is copied: the writer keeps
    // only tags set on it, and none are.
    // A fixed creation date (instead of "now") makes the stored file, and
    // so its name, depend only on the video: adding it again finds it.
    if let Ok(setter) = element("mux")?.dynamic_cast::<gst::TagSetter>() {
        setter.set_tag_merge_mode(gst::TagMergeMode::KeepAll);
        if let Ok(date) = gst::DateTime::new(0.0, 2000, 1, 1, 0, 0, 0.0) {
            setter.add_tag::<gst::tags::DateTime>(&date, gst::TagMergeMode::Replace);
        }
    }
    pipeline
        .set_state(gst::State::Playing)
        .map_err(|error| failed(&error))?;
    let bus = pipeline
        .bus()
        .ok_or_else(|| failed(&"the pipeline has no bus"))?;
    let outcome = loop {
        if let Some(message) = bus.timed_pop(gst::ClockTime::from_mseconds(200)) {
            match message.view() {
                gst::MessageView::Eos(_) => break Ok(()),
                gst::MessageView::Error(error) => {
                    break Err(failed(&format!(
                        "{} ({})",
                        error.error(),
                        error.debug().unwrap_or_default()
                    )));
                }
                _ => {}
            }
        }
        if duration_ms > 0
            && let Some(position) = pipeline.query_position::<gst::ClockTime>()
        {
            progress((position.mseconds() as f32 / duration_ms as f32).clamp(0.0, 1.0));
        }
    };
    let _ = pipeline.set_state(gst::State::Null);
    if outcome.is_ok() {
        progress(1.0);
    }
    outcome
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The video's name: a fingerprint of the whole stored file, read in
/// pieces.
fn fingerprint(path: &Path) -> Result<MediaId, MediaError> {
    let io = |source| MediaError::Io {
        path: PathBuf::from(path),
        source,
    };
    let mut file = std::fs::File::open(path).map_err(io)?;
    let mut hasher = MediaHasher::default();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let read = file.read(&mut buffer).map_err(io)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_videos_shrink_to_4k_with_even_sides() {
        let uhd = MaxResolution::UHD;
        assert_eq!(stored_size(1920, 1080, uhd), (1920, 1080), "never enlarged");
        assert_eq!(stored_size(3840, 2160, uhd), (3840, 2160));
        assert_eq!(stored_size(7680, 4320, uhd), (3840, 2160));
        assert_eq!(
            stored_size(2160, 3840, uhd),
            (2160, 3840),
            "portrait 4K fits"
        );
        assert_eq!(stored_size(4096, 2160, uhd), (3840, 2026));
        let (width, height) = stored_size(5001, 3001, uhd);
        assert!(width % 2 == 0 && height % 2 == 0 && width <= 3840 && height <= 2160);
    }

    #[test]
    fn a_smaller_limit_shrinks_more_either_way_round() {
        let limit = |lines| MaxResolution::from_lines(lines).expect("offered");
        assert_eq!(limit(1080).sides(), (1920, 1080));
        assert_eq!(limit(720).sides(), (1280, 720));
        assert_eq!(limit(480).sides(), (854, 480));
        assert_eq!(limit(1440).sides(), (2560, 1440));
        assert_eq!(stored_size(3840, 2160, limit(1080)), (1920, 1080));
        assert_eq!(stored_size(1080, 1920, limit(720)), (720, 1280), "portrait");
        assert_eq!(
            stored_size(1280, 720, limit(1080)),
            (1280, 720),
            "never enlarged"
        );
        assert_eq!(stored_size(1920, 800, limit(720)), (1280, 534));
        assert_eq!(MaxResolution::from_lines(999), None);
        assert_eq!(limit(2160).name(), "4K (2160p)");
        assert_eq!(limit(720).name(), "720p");
    }

    /// Runs `description` (a pipeline ending in `filesink name=sink`) to
    /// write `path`, waiting up to `seconds`. The path is set as a property,
    /// not written into the description: there, a Windows path's
    /// backslashes would be read as escapes and the file would land
    /// elsewhere. Returns false if it couldn't be made.
    fn make_test_file(description: &str, path: &Path, seconds: u64) -> bool {
        let made = (|| {
            let pipeline = gst::parse::launch(description)
                .ok()?
                .downcast::<gst::Bin>()
                .ok()?;
            pipeline
                .by_name("sink")?
                .set_property("location", path_text(path));
            pipeline.set_state(gst::State::Playing).ok()?;
            let done = pipeline.bus()?.timed_pop_filtered(
                gst::ClockTime::from_seconds(seconds),
                &[gst::MessageType::Eos, gst::MessageType::Error],
            );
            let _ = pipeline.set_state(gst::State::Null);
            done.filter(|message| message.type_() == gst::MessageType::Eos)
        })();
        made.is_some()
    }

    /// Makes a short WebM (VP8 picture, Vorbis sound) with GStreamer's
    /// test sources, or `None` if this computer can't.
    fn test_webm(folder: &Path, seconds: u32) -> Option<PathBuf> {
        crate::gstreamer_setup::init().ok()?;
        for name in [
            "videotestsrc",
            "vp8enc",
            "audiotestsrc",
            "vorbisenc",
            "webmmux",
        ] {
            gst::ElementFactory::find(name)?;
        }
        let path = folder.join("test.webm");
        let frames = seconds * 30;
        let description = format!(
            "videotestsrc num-buffers={frames} ! video/x-raw,width=640,height=360,framerate=30/1 \
             ! vp8enc deadline=1 ! queue ! mux. \
             audiotestsrc num-buffers={} ! audioconvert ! vorbisenc ! queue ! mux. \
             webmmux name=mux ! filesink name=sink",
            seconds * 44100 / 1024,
        );
        make_test_file(&description, &path, 60).then_some(path)
    }

    /// Converts a sound file to AAC in M4A and checks it (ADR-0055).
    fn check_sound(source: &Path, folder: &Path) {
        let media = folder.join("media");
        let added = add_audio(source, &media, true, |_| None).expect("adds");
        assert_eq!(added.kind, MediaKind::Audio);
        assert_eq!(added.state, MediaState::Converting);
        assert!(added.duration_ms > 500, "{}", added.duration_ms);
        let converted =
            convert_video(&added, &media, MaxResolution::UHD, |_| {}).expect("converts");
        assert_eq!(converted.kind, MediaKind::Audio);
        assert_eq!(converted.file, format!("{}.m4a", added.id.as_str()));
        let stored = probe_audio(&media.join(&converted.file)).expect("reads back");
        assert!(stored.aac, "stored as AAC");
        assert!(
            stored.duration_ms + 200 >= added.duration_ms,
            "{} vs {}",
            stored.duration_ms,
            added.duration_ms
        );
        // AAC added again is only rewritten.
        let again = folder.join("again.m4a");
        std::fs::copy(media.join(&converted.file), &again).expect("copies");
        let waiting = add_audio(&again, &folder.join("media2"), true, |_| None).expect("adds");
        convert_video(&waiting, &folder.join("media2"), MaxResolution::UHD, |_| {})
            .expect("rewrites");
    }

    #[test]
    fn a_sound_becomes_aac_in_m4a() {
        if crate::gstreamer_setup::init().is_err()
            || AUDIO_ENCODERS
                .iter()
                .all(|name| gst::ElementFactory::find(name).is_none())
        {
            return; // No GStreamer or AAC encoder here (CI): nothing to check.
        }
        let folder = std::env::temp_dir().join(format!("media-sound-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("temp folder");
        let wav = folder.join("tone.wav");
        let made = make_test_file(
            "audiotestsrc num-buffers=100 ! audioconvert ! wavenc ! filesink name=sink",
            &wav,
            30,
        );
        if made {
            check_sound(&wav, &folder);
        }
        assert!(add_audio(&folder.join("missing.mp3"), &folder, true, |_| None).is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Set `OPENPRESENTER_AUDIO_SAMPLE` to a sound file (an MP3, say) to
    /// convert it. Skipped when it isn't set (as in CI).
    #[test]
    fn a_real_sound_converts_when_available() {
        let Some(path) = std::env::var_os("OPENPRESENTER_AUDIO_SAMPLE") else {
            return;
        };
        let folder = std::env::temp_dir().join(format!("media-real-sound-{}", std::process::id()));
        let started = std::time::Instant::now();
        check_sound(Path::new(&path), &folder);
        eprintln!("converted in {:.1} s", started.elapsed().as_secs_f32());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_poster_is_a_picture_from_the_video() {
        let folder = std::env::temp_dir().join(format!("media-poster-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("temp folder");
        let Some(webm) = test_webm(&folder, 2) else {
            let _ = std::fs::remove_dir_all(&folder);
            return; // No WebM encoder here: nothing to check.
        };
        let poster = crate::video_poster(&webm, 640, 360, 2000).expect("a poster");
        assert_eq!(poster.kind, model::ImageKind::WebP);
        assert_eq!((poster.width, poster.height), (640, 360));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_webm_waits_then_becomes_h264_mp4_under_the_same_name() {
        let folder = std::env::temp_dir().join(format!("media-convert-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("temp folder");
        let Some(webm) = test_webm(&folder, 2) else {
            let _ = std::fs::remove_dir_all(&folder);
            return;
        };
        if VIDEO_ENCODERS
            .iter()
            .all(|name| gst::ElementFactory::find(name).is_none())
        {
            let _ = std::fs::remove_dir_all(&folder);
            return; // No encoder here (CI): nothing to check.
        }
        let media = folder.join("media");
        // Added: a copy waits to be converted.
        let added = add_video(&webm, &media, true, |_| None).expect("adds");
        assert_eq!(added.state, MediaState::Converting);
        assert!(added.file.starts_with("converting/") && added.file.ends_with(".webm"));
        assert!(media.join(&added.file).is_file());
        assert_eq!((added.width, added.height), (640, 360));
        assert_eq!(added.name, "test.webm");
        // Adding it again finds the waiting copy.
        let known = added.clone();
        let again = add_video(&webm, &media, true, |id| {
            (*id == known.id).then(|| known.clone())
        })
        .expect("finds it");
        assert_eq!(again, added);
        // Converted: same name, H.264 with AAC, the waiting copy gone.
        let steps = std::cell::RefCell::new(Vec::new());
        let converted = convert_video(&added, &media, MaxResolution::UHD, |done| {
            steps.borrow_mut().push(done)
        })
        .expect("converts");
        assert_eq!(converted.id, added.id);
        assert_eq!(converted.state, MediaState::Converted);
        assert_eq!(converted.file, format!("{}.mp4", added.id.as_str()));
        let kept = probe(&media.join(&converted.file)).expect("reads back");
        assert!(kept.h264, "the stored video is H.264");
        assert_eq!(kept.audio, Some(true), "its sound is AAC");
        assert!(converted.duration_ms > 1500, "{}", converted.duration_ms);
        assert_eq!(steps.borrow().last(), Some(&1.0), "progress ends at 100%");
        assert!(
            media.join(&added.file).is_file(),
            "the copy stays while it may play"
        );
        remove_waiting_copy(&media, &added.file);
        assert!(
            !media.join(CONVERTING_FOLDER).exists(),
            "the waiting folder is cleared"
        );
        assert_eq!(
            std::fs::read_dir(&media).expect("reads").count(),
            1,
            "nothing else left"
        );
        // An H.264 MP4 is only rewritten.
        let mp4 = folder.join("already.mp4");
        std::fs::copy(media.join(&converted.file), &mp4).expect("copies");
        let waiting = add_video(&mp4, &media, true, |_| None).expect("adds");
        let rewritten =
            convert_video(&waiting, &media, MaxResolution::UHD, |_| {}).expect("rewrites");
        remove_waiting_copy(&media, &waiting.file);
        let kept = probe(&media.join(&rewritten.file)).expect("reads back");
        assert!(kept.h264 && kept.audio == Some(true));
        // Conversion off: copied as it is.
        let original = add_video(&webm, &folder.join("plain"), false, |_| None).expect("copies");
        assert_eq!(original.state, MediaState::Original);
        assert_eq!(original.file, format!("{}.webm", original.id.as_str()));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn leftovers_are_tidied_away_and_recorded_videos_kept() {
        let media = std::env::temp_dir().join(format!("media-tidy-{}", std::process::id()));
        let converting = media.join(CONVERTING_FOLDER);
        std::fs::create_dir_all(&converting).expect("temp folder");
        let kept = "a1".repeat(16);
        let waiting = "b2".repeat(16);
        let orphan = "c3".repeat(16);
        for file in [
            format!("{kept}.mp4"),
            format!(".{kept}.mp4.partial"),
            format!("{orphan}.mov"),
            "notes.txt".to_string(),
        ] {
            std::fs::write(media.join(file), b"x").expect("writes");
        }
        std::fs::write(converting.join(format!("{waiting}.webm")), b"x").expect("writes");
        std::fs::write(converting.join(format!("{orphan}.webm")), b"x").expect("writes");
        let recorded = |id: &MediaId| match id.as_str() {
            id if id == kept => Some(format!("{kept}.mp4")),
            id if id == waiting => Some(format!("{CONVERTING_FOLDER}/{waiting}.webm")),
            _ => None,
        };
        assert_eq!(tidy_media_folder(&media, recorded), 4);
        assert!(media.join(format!("{kept}.mp4")).is_file());
        assert!(
            converting.join(format!("{waiting}.webm")).is_file(),
            "still waiting"
        );
        assert!(!converting.join(format!("{orphan}.webm")).exists());
        assert!(!media.join(format!("{orphan}.mov")).exists());
        // Nothing waiting any more: the converting folder goes too.
        let none = |id: &MediaId| (id.as_str() == kept).then(|| format!("{kept}.mp4"));
        tidy_media_folder(&media, none);
        assert!(!converting.exists());
        let _ = std::fs::remove_dir_all(&media);
    }

    #[test]
    fn a_video_that_cant_be_converted_is_kept_as_it_was() {
        let folder =
            std::env::temp_dir().join(format!("media-unconvertible-{}", std::process::id()));
        let media = folder.join("media");
        std::fs::create_dir_all(media.join(CONVERTING_FOLDER)).expect("temp folder");
        let id = MediaId::from_hex(&"12".repeat(16)).expect("hex");
        let file = format!("{CONVERTING_FOLDER}/{}.mov", id.as_str());
        std::fs::write(media.join(&file), b"not a playable video").expect("writes");
        let waiting = StoredMedia {
            id: id.clone(),
            width: 1920,
            height: 1080,
            duration_ms: 1000,
            file,
            state: MediaState::Converting,
            name: "Broken.webm".into(),
            kind: MediaKind::Video,
        };
        let (kept, _error) = *convert_video(&waiting, &media, MaxResolution::UHD, |_| {})
            .expect_err("can't convert");
        assert_eq!(kept.state, MediaState::Unconvertible);
        assert_eq!(
            kept.file,
            format!("{}.mov", id.as_str()),
            "moved out of the waiting folder"
        );
        assert!(media.join(&kept.file).is_file());
        assert!(!media.join(CONVERTING_FOLDER).exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn h264_is_rewritten_and_everything_else_converted() {
        let h264 = Probe {
            width: 1920,
            height: 1080,
            duration_ms: 1000,
            h264: true,
            audio: Some(true),
        };
        let rewrite = rewrite_pipeline(&h264);
        assert!(rewrite.contains("parsebin") && !rewrite.contains("decodebin"));
        assert!(rewrite.contains("aacparse"), "the AAC sound is kept");
        let silent = Probe {
            audio: None,
            ..h264.clone()
        };
        assert!(!rewrite_pipeline(&silent).contains("audio"));
        // Converting needs an encoder; where one exists, sound is AAC.
        if let Ok(convert) = convert_pipeline(
            &Probe {
                h264: false,
                ..h264
            },
            MaxResolution::UHD,
        ) {
            assert!(convert.contains("decodebin") && convert.contains("aacparse"));
            assert!(!convert.contains("x264"), "never a bundled encoder");
        }
    }
}
