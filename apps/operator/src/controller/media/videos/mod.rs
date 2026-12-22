//! Adding and converting videos (ADR-0011).
//!
//! A video added in the editor is copied into the videos' folder at once
//! and put on its slide, so it can already play. With video conversion on
//! (Settings → Media, the default), the copy waits in the videos' folder's
//! `converting` folder while it is converted to H.264 MP4 in the
//! background, one video at a time, with a small progress bar beside the
//! output's status. When it is done, the output engine is told. A live
//! video keeps playing its copy until its slide leaves the screen; the
//! copy is deleted then (ADR-0011). With conversion off, the video is kept
//! as it was added. Videos are never removed automatically (a saved
//! playlist may need one): Settings → Media shows the folder's size, opens
//! it, and purges it.

pub(crate) mod adding;
pub(crate) mod converting;
pub(crate) mod decoder;
pub(crate) mod settings;
pub(crate) mod stored;

#[cfg(test)]
#[path = "../../../../tests/unit/controller/media/videos.rs"]
mod tests;
