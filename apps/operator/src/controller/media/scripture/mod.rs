//! Bible translations (ADR-0022): downloading them from bible.helloao.org
//! in the background, and their folder and the YouVersion key in Settings
//! → Media.

pub(crate) mod catalog;
pub(crate) mod downloads;
pub(crate) mod settings;
pub(crate) mod youversion;

use std::collections::VecDeque;

/// What the Download Translation pop-up and the downloads know.
#[derive(Debug, Default)]
pub(crate) struct Scripture {
    /// The translations bible.helloao.org offers, once fetched (kept for
    /// the rest of the session).
    pub(crate) catalog: Option<Vec<scripture::Listing>>,
    /// That list is being fetched.
    pub(crate) fetching: bool,
    /// Why it couldn't be fetched, the last time it was tried.
    pub(crate) catalog_error: Option<String>,
    /// The places in `catalog` the pop-up shows now (what matches the
    /// search).
    pub(crate) shown: Vec<usize>,
    /// The translation downloading now, and how far it is (0 to 1).
    pub(crate) current: Option<(scripture::Listing, f32)>,
    /// Translations waiting to download, in order.
    pub(crate) queue: VecDeque<scripture::Listing>,
    /// How many have finished since the queue was last empty, and how many
    /// were asked for in that time.
    pub(crate) done: usize,
    pub(crate) total: usize,
    /// YouVersion's translations for the key, kept for an hour, and the
    /// outlines of those chosen (no text), kept for the session.
    pub(crate) youversion_list: Option<crate::controller::library::verses::translations::KeptList>,
    pub(crate) youversion_outlines:
        std::collections::HashMap<u32, std::sync::Arc<scripture::YouVersionOutline>>,
}

/// What is said when the Free Use Bible API failed: the server not
/// answering in plain words (the network's own error is only logged),
/// anything else after `context` ("Couldn't get the list"), if any.
pub(crate) fn problem(context: &str, error: &scripture::ScriptureError) -> String {
    match error {
        scripture::ScriptureError::Network(_) => {
            tracing::warn!(%error, "couldn't reach the Free Use Bible API");
            "Couldn't contact bible.helloao.org server.".to_string()
        }
        other if context.is_empty() => other.to_string(),
        other => format!("{context}: {other}"),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/media/scripture/mod.rs"]
mod tests;
