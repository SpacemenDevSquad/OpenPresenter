//! Bible translations (ADR-0022): downloading them from bible.helloao.org
//! in the background, adding YouVersion ones (internet only), and their
//! folder and key in Settings → Media.

pub(crate) mod catalog;
pub(crate) mod downloads;
pub(crate) mod settings;
pub(crate) mod youversion;

use std::collections::VecDeque;

/// Where the pop-up's translations come from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Source {
    /// The Free Use Bible API: downloaded, to use offline.
    #[default]
    FreeBible,
    /// YouVersion Platform: added, internet only.
    YouVersion,
}

/// What the Download Translation pop-up and the downloads know.
#[derive(Debug, Default)]
pub(crate) struct Scripture {
    /// The source the pop-up shows.
    pub(crate) source: Source,
    /// The translations bible.helloao.org offers, once fetched (kept for
    /// the rest of the session).
    pub(crate) catalog: Option<Vec<scripture::Listing>>,
    /// That list is being fetched.
    pub(crate) fetching: bool,
    /// Why it couldn't be fetched, the last time it was tried.
    pub(crate) catalog_error: Option<String>,
    /// The translations YouVersion offers, and the key they were listed
    /// with (a new key lists them again).
    pub(crate) youversion: Option<(String, Vec<scripture::YouVersionBible>)>,
    /// That list is being fetched.
    pub(crate) youversion_fetching: bool,
    /// Why it couldn't be fetched, the last time it was tried.
    pub(crate) youversion_error: Option<String>,
    /// The places in the shown source's list the pop-up shows now (what
    /// matches the search).
    pub(crate) shown: Vec<usize>,
    /// The translation downloading now, and how far it is (0 to 1).
    pub(crate) current: Option<(scripture::Listing, f32)>,
    /// Translations waiting to download, in order.
    pub(crate) queue: VecDeque<scripture::Listing>,
    /// How many have finished since the queue was last empty, and how many
    /// were asked for in that time.
    pub(crate) done: usize,
    pub(crate) total: usize,
}
