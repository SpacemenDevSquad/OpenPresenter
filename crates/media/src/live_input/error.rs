//! Why a live input can't open.

use gstreamer as gst;

/// Why a live input's source couldn't open.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct LiveInputError(pub(crate) String);

impl From<gst::glib::BoolError> for LiveInputError {
    fn from(error: gst::glib::BoolError) -> Self {
        Self(error.to_string())
    }
}

impl From<gst::glib::Error> for LiveInputError {
    fn from(error: gst::glib::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<gst::StateChangeError> for LiveInputError {
    fn from(error: gst::StateChangeError) -> Self {
        Self(error.to_string())
    }
}

impl From<std::num::TryFromIntError> for LiveInputError {
    fn from(error: std::num::TryFromIntError) -> Self {
        Self(error.to_string())
    }
}
