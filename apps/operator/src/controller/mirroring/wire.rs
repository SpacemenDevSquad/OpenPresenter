//! What the master's and the mirrors' operators say to each other
//! (ADR-0024), as `postcard` inside the network crate's messages. Both are
//! the same build, which the network crate checks before anything here is
//! sent.

use super::changes::Change;
use model::{InputDevice, LiveKind, MediaId, Presentation, StoredImage, StoredMedia, Tag};
use presentation_file::{PackedFont, PackedSound};
use protocol::{Command, LiveState};
use serde::{Deserialize, Serialize};

/// Someone editing the playlist, as everyone is told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Person {
    /// 0 for the master's person; a mirror's connection + 1 for the rest.
    pub(crate) id: u64,
    pub(crate) name: String,
    /// Their highlight color, as `0xRRGGBB`.
    pub(crate) color: u32,
    /// The slide they have open in Edit, by its tag.
    pub(crate) slide: Option<u64>,
    /// The elements they hold (selected), by their tags. Nobody else may
    /// select, change or delete them.
    pub(crate) elements: Vec<u64>,
    /// When they last changed the playlist, counted by the master: the
    /// slide's highlight is the color of whoever on it changed it last.
    pub(crate) last_edit: u64,
}

/// The pictures, sounds and fonts some slides need, as `.opp` files carry
/// them, and their videos' records and posters (the files follow only
/// to the master, see `videos`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Media {
    pub(crate) images: Vec<StoredImage>,
    pub(crate) sounds: Vec<PackedSound>,
    pub(crate) fonts: Vec<PackedFont>,
    pub(crate) videos: Vec<SharedVideo>,
}

impl Media {
    pub(crate) fn is_empty(&self) -> bool {
        self.images.is_empty()
            && self.sounds.is_empty()
            && self.fonts.is_empty()
            && self.videos.is_empty()
    }
}

/// A video's record, and the picture the editor shows of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SharedVideo {
    pub(crate) media: StoredMedia,
    pub(crate) poster: Option<StoredImage>,
}

/// What the master sends a mirror.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ToMirror {
    /// Just signed in: the playlist and everything it needs.
    Welcome {
        /// Who the mirror is among [`ToMirror::People`].
        you: u64,
        /// The playlist's name, as the master's title shows it.
        name: String,
        /// The master has changes not yet saved.
        unsaved: bool,
        playlist: Presentation,
        /// Its tags, which `playlist` doesn't carry.
        tags: Tags,
        media: Media,
        /// What is on screen.
        live: LiveState,
    },
    /// Someone changed the playlist.
    Change { change: Change, media: Media },
    /// What is on screen changed.
    Live(LiveState),
    /// Who is editing, and where.
    People(Vec<Person>),
    /// Whether this mirror may change what is live (slides, clear, black,
    /// the quick menu), on signing in and whenever it changes.
    LiveControl(bool),
    /// The master's quick menu, whenever it changes.
    Quick(QuickMenu),
    /// A prop's picture for the quick menu, as `0xRRGGBBAA` bytes.
    PropPicture {
        id: i64,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    /// Send this part of video `id`'s file, from `offset` on: a mirror
    /// added it, and the master hasn't got it.
    SendVideo { id: MediaId, offset: u64 },
    /// The playlist's name, and whether it has changes not yet saved,
    /// whenever the master's title shows something new.
    Title { name: String, unsaved: bool },
    /// The master's cameras, sound inputs and displays, as asked for.
    Inputs(MasterInputs),
    /// A moment of the Live Input preview the mirror asked for by
    /// `number`.
    Preview { number: u64, frame: PreviewFrame },
}

/// What a mirror sends the master.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ToMaster {
    /// Its person's name and color, first and whenever they change.
    Me { name: String, color: u32 },
    /// It changed the playlist.
    Change { change: Change, media: Media },
    /// The slide it has open in Edit and the elements it holds, by their
    /// tags, whenever they change.
    Holding {
        slide: Option<u64>,
        elements: Vec<u64>,
    },
    /// Save the playlist (File → Save on the mirror).
    Save,
    /// Do this live (a slide clicked, Next, black…), as the master's own
    /// buttons would.
    Command(Command),
    /// A button of the master's quick menu was pressed.
    Quick(QuickAction),
    /// The part of a video's file the master asked for: from `offset`,
    /// of `total` bytes in all (0 if the mirror hasn't got it either).
    VideoPart {
        media: StoredMedia,
        offset: u64,
        total: u64,
        bytes: Vec<u8>,
    },
    /// Send the master's cameras, sound inputs and displays: a Live
    /// Input chooses from them, since it plays on the master.
    ListInputs,
    /// Preview this source of the master's (`None`: stop), numbered so
    /// that what comes from an earlier one can be told apart.
    Preview {
        number: u64,
        wish: Option<PreviewWish>,
    },
}

/// The master's cameras, sound inputs and displays (ADR-0024).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MasterInputs {
    pub(crate) cameras: Vec<InputDevice>,
    pub(crate) sounds: Vec<InputDevice>,
    pub(crate) displays: Vec<MasterDisplay>,
}

/// One of the master's connected displays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MasterDisplay {
    pub(crate) device: InputDevice,
    /// The master outputs to it.
    pub(crate) output: bool,
}

/// A source of the master's for a Live Input's preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PreviewWish {
    pub(crate) kind: LiveKind,
    /// The camera's, sound input's or display's id.
    pub(crate) id: String,
    /// A display's pointer shows.
    pub(crate) pointer: bool,
}

/// A moment of a preview on the master, a few times a second.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum PreviewFrame {
    /// A picture, as a small JPEG.
    Picture(Vec<u8>),
    /// How loud the sound is, from 0 (silent) to 255.
    Level(u8),
    /// The source isn't connected on the master.
    Unavailable,
}

/// The master's quick menu (ADR-0024): its pinned macros, props and
/// timers, as its Show tab shows them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct QuickMenu {
    pub(crate) macros: Vec<QuickMacro>,
    pub(crate) props: Vec<QuickProp>,
    pub(crate) timers: Vec<QuickTimer>,
}

/// A pinned macro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct QuickMacro {
    pub(crate) id: i64,
    pub(crate) name: String,
    /// Its place in `model::MacroSymbol::ALL`.
    pub(crate) symbol: i32,
    /// A run from its button is going.
    pub(crate) running: bool,
}

/// A prop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct QuickProp {
    pub(crate) id: i64,
    pub(crate) name: String,
    /// On a display now.
    pub(crate) on: bool,
}

/// A timer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct QuickTimer {
    pub(crate) id: i64,
    pub(crate) name: String,
    /// As the master shows it ("4:59").
    pub(crate) time: String,
    pub(crate) running: bool,
}

/// A press in the master's quick menu. Each says what it wants, not what
/// to toggle, so sending it twice does no harm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum QuickAction {
    RunMacro(i64),
    SetProp { id: i64, on: bool },
    SetTimer { id: i64, running: bool },
    ResetTimer(i64),
}

/// A slide's tag, and its elements'.
type SlideTags = (u64, Vec<u64>);

/// The tags of a playlist's items, slides and elements, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Tags(Vec<(u64, Vec<SlideTags>)>);

impl Tags {
    /// The tags of everything in `presentation`.
    pub(crate) fn of(presentation: &Presentation) -> Self {
        Self(
            presentation
                .items
                .iter()
                .map(|item| {
                    let slides = item
                        .slides
                        .iter()
                        .map(|slide| {
                            let elements = slide
                                .elements
                                .iter()
                                .map(|element| element.tag().raw())
                                .collect();
                            (slide.tag.raw(), elements)
                        })
                        .collect();
                    (item.tag.raw(), slides)
                })
                .collect(),
        )
    }

    /// Gives everything in `presentation` its tag, as [`Tags::of`] read
    /// them from the same playlist.
    pub(crate) fn give(&self, presentation: &mut Presentation) {
        for (item, (tag, slides)) in presentation.items.iter_mut().zip(&self.0) {
            item.tag = Tag::from_raw(*tag);
            for (slide, (tag, elements)) in item.slides.iter_mut().zip(slides) {
                slide.tag = Tag::from_raw(*tag);
                for (element, tag) in slide.elements.iter_mut().zip(elements) {
                    *element.tag_mut() = Tag::from_raw(*tag);
                }
            }
        }
    }
}

/// `message` as bytes to send.
pub(crate) fn encode<T: Serialize>(message: &T) -> Option<Vec<u8>> {
    postcard::to_stdvec(message)
        .inspect_err(|error| tracing::warn!(%error, "couldn't encode a mirroring message"))
        .ok()
}

/// The message in `bytes`, or `None` if it isn't one.
pub(crate) fn decode<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Option<T> {
    postcard::from_bytes(bytes)
        .inspect_err(|error| tracing::warn!(%error, "couldn't read a mirroring message"))
        .ok()
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/mirroring/wire.rs"]
mod tests;
