//! Playing an animated GIF on a slide (ADR-0054), like a video
//! (`crate::video`): a small thread decodes its frames and keeps the newest
//! one for the window thread, which copies it to the GPU. Only the newest
//! frame is kept, so a slow window never builds up a queue.
//!
//! Frames are kept after the first pass when they fit in
//! [`MAX_KEPT_BYTES`], so a looping GIF is decoded once; a larger one is
//! decoded again on each loop instead of filling memory.

use image::AnimationDecoder;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Decoded frames kept for looping, at most (RGBA bytes).
const MAX_KEPT_BYTES: usize = 64 * 1024 * 1024;

/// The shortest time a frame shows. GIFs asking for less (often 0) show
/// each frame for 100 ms, as web browsers do.
const MIN_DELAY: Duration = Duration::from_millis(20);
const DEFAULT_DELAY: Duration = Duration::from_millis(100);

/// A decoded frame: width, height and RGBA bytes, premultiplied (GIF
/// pixels are either opaque or fully see-through).
pub struct GifFrame {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

/// One playing GIF. Dropping it stops it.
pub struct GifPlayer {
    latest: Arc<Mutex<Option<Arc<GifFrame>>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl GifPlayer {
    /// Starts playing the GIF whose bytes `load` reads (on the player's
    /// thread, so reading never holds up the window), looping. `wake` is
    /// called (on the player's thread) whenever a new frame is ready.
    pub fn start(
        load: impl FnOnce() -> Option<Vec<u8>> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> std::io::Result<Self> {
        let latest: Arc<Mutex<Option<Arc<GifFrame>>>> = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (store, stopping) = (latest.clone(), stop.clone());
        let thread = std::thread::Builder::new()
            .name("gif".into())
            .spawn(move || match load() {
                Some(bytes) => play(&bytes, &store, &stopping, &wake),
                None => tracing::warn!("an animated GIF couldn't be read from the database"),
            })?;
        Ok(Self {
            latest,
            stop,
            thread: Some(thread),
        })
    }

    /// The newest frame, if one arrived since the last call.
    pub fn take_frame(&self) -> Option<Arc<GifFrame>> {
        self.latest.lock().ok()?.take()
    }
}

impl Drop for GifPlayer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            // It checks `stop` at least every frame (at most 100 ms apart
            // while waiting).
            let _ = thread.join();
        }
    }
}

/// The player's thread: shows each frame for its time, looping until
/// stopped.
fn play(bytes: &[u8], latest: &Mutex<Option<Arc<GifFrame>>>, stop: &AtomicBool, wake: &impl Fn()) {
    let mut kept: Vec<(Arc<GifFrame>, Duration)> = Vec::new();
    let mut keeping = true;
    let mut kept_bytes = 0;
    let mut due = Instant::now();
    let show = |frame: Arc<GifFrame>, delay: Duration, due: &mut Instant| -> bool {
        // Wait for its time in short steps, so stopping is quick.
        while Instant::now() < *due {
            if stop.load(Ordering::Relaxed) {
                return false;
            }
            std::thread::sleep((*due - Instant::now()).min(Duration::from_millis(100)));
        }
        if let Ok(mut latest) = latest.lock() {
            *latest = Some(frame);
        }
        wake();
        // Behind (the computer was busy): carry on from now, don't rush.
        *due = (*due + delay).max(Instant::now());
        !stop.load(Ordering::Relaxed)
    };
    loop {
        if !kept.is_empty() && !keeping {
            for (frame, delay) in &kept {
                if !show(frame.clone(), *delay, &mut due) {
                    return;
                }
            }
            continue;
        }
        let decoder = match image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)) {
            Ok(decoder) => decoder,
            Err(error) => {
                tracing::warn!(%error, "couldn't read an animated GIF");
                return;
            }
        };
        let mut shown_any = false;
        for frame in decoder.into_frames() {
            let frame = match frame {
                Ok(frame) => frame,
                Err(error) => {
                    tracing::warn!(%error, "an animated GIF frame couldn't be read");
                    break;
                }
            };
            let (numerator, denominator) = frame.delay().numer_denom_ms();
            let delay = Duration::from_millis(u64::from(numerator / denominator.max(1)));
            let delay = if delay < MIN_DELAY {
                DEFAULT_DELAY
            } else {
                delay
            };
            let buffer = frame.into_buffer();
            let (width, height) = (buffer.width(), buffer.height());
            let mut rgba = buffer.into_raw();
            // Premultiplied for the GPU: see-through pixels carry no color.
            for pixel in rgba.as_chunks_mut::<4>().0 {
                if pixel[3] == 0 {
                    pixel[..3].fill(0);
                }
            }
            let frame = Arc::new(GifFrame {
                width,
                height,
                rgba,
            });
            if keeping {
                kept_bytes += frame.rgba.len();
                if kept_bytes > MAX_KEPT_BYTES {
                    keeping = false;
                    kept.clear();
                } else {
                    kept.push((frame.clone(), delay));
                }
            }
            shown_any = true;
            if !show(frame, delay, &mut due) {
                return;
            }
        }
        if !shown_any {
            return;
        }
        // The first pass is over: from now on, loop from the kept frames
        // if they all fit, else decode again each time.
        keeping = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// A 2-frame, 4 x 4 GIF: red, then blue, each for 30 ms.
    fn two_frames() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
            encoder
                .set_repeat(image::codecs::gif::Repeat::Infinite)
                .expect("repeat");
            for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
                let buffer = image::RgbaImage::from_pixel(4, 4, image::Rgba(color));
                let frame = image::Frame::from_parts(
                    buffer,
                    0,
                    0,
                    image::Delay::from_numer_denom_ms(30, 1),
                );
                encoder.encode_frame(frame).expect("encodes");
            }
        }
        bytes
    }

    #[test]
    fn frames_follow_one_another_and_loop() {
        let (wake, woken) = mpsc::channel();
        let bytes = two_frames();
        let player = GifPlayer::start(
            move || Some(bytes),
            move || {
                let _ = wake.send(());
            },
        )
        .expect("starts");
        let mut reds = 0;
        let mut blues = 0;
        while reds < 2 || blues < 2 {
            woken
                .recv_timeout(Duration::from_secs(5))
                .expect("a frame arrives");
            if let Some(frame) = player.take_frame() {
                assert_eq!((frame.width, frame.height), (4, 4));
                match frame.rgba[..4] {
                    [255, 0, 0, 255] => reds += 1,
                    [0, 0, 255, 255] => blues += 1,
                    ref other => panic!("unexpected color {other:?}"),
                }
            }
        }
        let started = Instant::now();
        drop(player);
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "stops quickly"
        );
    }

    /// Set `OPENPRESENTER_GIF_SAMPLE` to an animated GIF to play its first
    /// frames. Skipped when it isn't set (as in CI).
    #[test]
    fn a_real_gif_plays_when_available() {
        let Some(path) = std::env::var_os("OPENPRESENTER_GIF_SAMPLE") else {
            return;
        };
        let bytes = std::fs::read(path).expect("reads");
        let (wake, woken) = mpsc::channel();
        let player = GifPlayer::start(
            move || Some(bytes),
            move || {
                let _ = wake.send(());
            },
        )
        .expect("starts");
        let started = Instant::now();
        let mut frames = 0;
        while frames < 10 {
            woken
                .recv_timeout(Duration::from_secs(5))
                .expect("a frame arrives");
            if let Some(frame) = player.take_frame() {
                assert_eq!(frame.rgba.len(), (frame.width * frame.height * 4) as usize);
                frames += 1;
            }
        }
        eprintln!("10 frames in {:.2} s", started.elapsed().as_secs_f32());
    }
}
