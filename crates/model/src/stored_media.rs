//! Pictures, videos and sounds as the library keeps them.

use serde::{Deserialize, Serialize};

/// An image's name: a fingerprint of its stored bytes, as 32 hexadecimal
/// digits (ADR-0009). The same picture added twice has the same name, so
/// it is stored once. Slides refer to images by name; the bytes live in
/// the library database and inside presentation, deck and library files.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ImageId(pub(crate) String);

impl ImageId {
    /// The name of an image stored as `bytes`: their 128-bit FNV-1a hash.
    /// Not a security check, only a name: two different pictures getting
    /// the same name by chance is practically impossible.
    pub fn of(bytes: &[u8]) -> Self {
        const OFFSET: u128 = 0x6c62272e07bb014262b821756295c58d;
        const PRIME: u128 = 0x0000000001000000000000000000013b;
        let hash = bytes.iter().fold(OFFSET, |hash, byte| {
            (hash ^ u128::from(*byte)).wrapping_mul(PRIME)
        });
        Self(format!("{hash:032x}"))
    }

    /// A name read back from storage; `None` unless it is 32 hexadecimal
    /// digits.
    pub fn from_hex(text: &str) -> Option<Self> {
        (text.len() == 32 && text.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| Self(text.to_ascii_lowercase()))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How an image is stored (ADR-0009): every picture is converted to one of
/// these when it is added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ImageKind {
    /// A still picture (photos and everything else), as WebP.
    WebP,
    /// An animated GIF, kept as a GIF: it plays on the output (ADR-0009),
    /// and shows its first frame in the editor and previews.
    Gif,
    /// A drawing, kept as SVG.
    Svg,
}

/// A video kept in the media folder (ADR-0011): what the database records
/// about it. The bytes stay in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMedia {
    /// Its name: a fingerprint of the file it was added from. It never
    /// changes, so slides keep pointing at it while it is converted
    /// (ADR-0011).
    pub id: MediaId,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Length in milliseconds (0 if unknown).
    pub duration_ms: u64,
    /// The file, relative to the media folder, in its kind's folder
    /// ([`MediaKind::folder`]): `videos/<id>.mp4` once converted,
    /// `videos/converting/<id>.<extension>` while converting,
    /// `videos/<id>.<extension>` if kept as it was.
    pub file: String,
    /// Converted yet, or kept as it was.
    pub state: MediaState,
    /// The name of the file it was added from, such as `Welcome.mov`
    /// (shown in the editor). Empty if unknown.
    pub name: String,
    /// A video, or a sound (ADR-0012).
    pub kind: MediaKind,
}

/// What a stored media file is (ADR-0012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum MediaKind {
    /// A video: H.264 with AAC sound, in MP4, once converted.
    #[default]
    Video,
    /// A sound: AAC, in M4A, once converted.
    Audio,
}

impl MediaKind {
    /// The name stored in the database.
    pub fn name(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Audio => "audio",
        }
    }

    /// The media folder's folder for its files: `videos` or `sounds`.
    pub fn folder(self) -> &'static str {
        match self {
            Self::Video => "videos",
            Self::Audio => "sounds",
        }
    }

    /// From its stored name (anything unknown counts as a video).
    pub fn from_name(name: &str) -> Self {
        match name {
            "audio" => Self::Audio,
            _ => Self::Video,
        }
    }
}

/// Where a stored video is in being made ready (ADR-0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MediaState {
    /// A copy waits in the media folder's `converting` folder while it is
    /// converted to H.264 MP4.
    Converting,
    /// Stored as H.264 MP4.
    Converted,
    /// Kept as it was added (video conversion is turned off).
    Original,
    /// Converting failed; the copy is kept as it was added.
    Unconvertible,
}

impl MediaState {
    /// The name stored in the database.
    pub fn name(self) -> &'static str {
        match self {
            Self::Converting => "converting",
            Self::Converted => "converted",
            Self::Original => "original",
            Self::Unconvertible => "unconvertible",
        }
    }

    /// From its stored name (anything unknown counts as converted).
    pub fn from_name(name: &str) -> Self {
        match name {
            "converting" => Self::Converting,
            "original" => Self::Original,
            "unconvertible" => Self::Unconvertible,
            _ => Self::Converted,
        }
    }
}

/// A stored image: its bytes and what they are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredImage {
    /// Its name ([`ImageId::of`] its bytes).
    pub id: ImageId,
    /// What the bytes are.
    pub kind: ImageKind,
    /// Width in pixels (an SVG's own size).
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The file's bytes.
    pub bytes: Vec<u8>,
}

/// A video file's name: a fingerprint of its bytes, as 32 hexadecimal
/// digits, like [`ImageId`] (ADR-0011). The file itself lives in the
/// media folder, named after it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MediaId(pub(crate) String);

impl MediaId {
    /// A name read back from storage; `None` unless it is 32 hexadecimal
    /// digits.
    pub fn from_hex(text: &str) -> Option<Self> {
        (text.len() == 32 && text.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| Self(text.to_ascii_lowercase()))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Works out a [`MediaId`] from a file's bytes, fed in pieces (videos are
/// too big to hold at once): the same 128-bit FNV-1a as [`ImageId::of`].
#[derive(Debug, Clone)]
pub struct MediaHasher(pub(crate) u128);

impl Default for MediaHasher {
    fn default() -> Self {
        Self(0x6c62272e07bb014262b821756295c58d)
    }
}

impl MediaHasher {
    /// Adds the next piece of the file.
    pub fn update(&mut self, bytes: &[u8]) {
        const PRIME: u128 = 0x0000000001000000000000000000013b;
        for byte in bytes {
            self.0 = (self.0 ^ u128::from(*byte)).wrapping_mul(PRIME);
        }
    }

    /// The name of everything added.
    pub fn finish(&self) -> MediaId {
        MediaId(format!("{:032x}", self.0))
    }
}

#[cfg(test)]
#[path = "../tests/unit/stored_media.rs"]
mod tests;
