//! Why a preview can't start.

use gstreamer as gst;

/// Why a preview couldn't start (logged; the editor is told it is
/// unavailable).
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct PreviewError(pub(crate) String);

impl From<gst::glib::BoolError> for PreviewError {
    fn from(error: gst::glib::BoolError) -> Self {
        Self(error.to_string())
    }
}

impl From<gst::glib::Error> for PreviewError {
    fn from(error: gst::glib::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<gst::StateChangeError> for PreviewError {
    fn from(error: gst::StateChangeError) -> Self {
        Self(error.to_string())
    }
}

impl From<std::num::TryFromIntError> for PreviewError {
    fn from(error: std::num::TryFromIntError) -> Self {
        Self(error.to_string())
    }
}
