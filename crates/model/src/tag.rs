//! Names for playlist items, slides and elements while they are open, so
//! two people editing one playlist mean the same thing even after slides
//! move (ADR-0024).

use crate::presentation::Presentation;
use std::collections::HashSet;
use std::hash::{BuildHasher, Hash, Hasher};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

/// The name of a playlist item, slide or element while it is open.
///
/// Never saved: `serde` skips it, and loading gives each thing a new one.
/// It takes no part in comparing or hashing, so two slides that look the
/// same are equal whatever their tags, undo and thumbnails work as before,
/// and a slide's tag follows it wherever editing moves it. A copy keeps
/// the tag, so whoever duplicates something gives the copy a new one
/// ([`Tag::new`]).
#[derive(Debug, Clone, Copy)]
pub struct Tag(u64);

impl Tag {
    /// A tag no other is likely to have, on this computer or another: a
    /// random half for this run of the program and a counted half.
    pub fn new() -> Self {
        static RUN: OnceLock<u32> = OnceLock::new();
        static COUNT: AtomicU32 = AtomicU32::new(0);
        // std's hasher is seeded randomly for every run, so hashing nothing
        // gives a random number without a dependency.
        let run =
            *RUN.get_or_init(|| std::collections::hash_map::RandomState::new().hash_one(()) as u32);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        Self((u64::from(run) << 32) | u64::from(count))
    }

    /// The tag as a number, to send to another computer.
    pub fn raw(self) -> u64 {
        self.0
    }

    /// A tag from [`Tag::raw`], as another computer sent it.
    pub fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    /// True when both name the same thing (`==` is always true, see
    /// [`Tag`]).
    pub fn same(self, other: Tag) -> bool {
        self.0 == other.0
    }
}

impl Default for Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for Tag {
    /// Always equal: what a thing is called doesn't change what it is.
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for Tag {}

impl Hash for Tag {
    /// Adds nothing, to agree with `==`.
    fn hash<H: Hasher>(&self, _state: &mut H) {}
}

/// Gives every copy in `presentation` a tag of its own: an item, slide or
/// element whose tag something earlier in the playlist already has (a
/// duplicate, or something pasted) gets a new one. The first keeps its tag,
/// so whatever was there before keeps its name.
pub fn retag_copies(presentation: &mut Presentation) {
    let mut seen = HashSet::new();
    let mut fresh = |tag: &mut Tag| {
        if !seen.insert(tag.raw()) {
            *tag = Tag::new();
            seen.insert(tag.raw());
        }
    };
    for item in &mut presentation.items {
        fresh(&mut item.tag);
        for slide in &mut item.slides {
            fresh(&mut slide.tag);
            for element in &mut slide.elements {
                fresh(element.tag_mut());
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/tag.rs"]
mod tests;
