//! # Scripture
//!
//! Bible translations (ADR-0022): the list the Free Use Bible API
//! (bible.helloao.org) offers, downloading one, and the compact file each
//! is kept in, `media/scripture/<id>.bin`; and the translations a
//! YouVersion Platform key can use, which are internet only. Nothing is
//! bundled with OpenPresenter: a translation is downloaded only when the
//! user asks. A downloaded translation can be looked up by a typed
//! reference ("John 3:16") and searched by its words.
//!
//! ## Boundaries
//!
//! - Goes online only when called: listing and downloading are the
//!   user's choice. Both block; call them off the window thread.
//! - Reads and writes files in the folder it is given. No UI, no database.
//! - Used by the operator only.

mod bible;
mod books;
mod catalog;
mod convert;
mod download;
mod error;
mod languages;
mod reference;
mod search;
mod source;
mod youversion;
mod youversion_text;

pub use bible::{
    BIBLE_EXTENSION, Bible, Book, Chapter, FORMAT_VERSION, Translation, Verse, bible_file,
    downloaded, plain_id, read_bible, read_translation, write_bible,
};
pub use catalog::{Listing, fetch_catalog, parse_catalog};
pub use convert::convert;
pub use download::download_translation;
pub use error::ScriptureError;
pub use languages::{Language, language_first};
pub use reference::{Reference, VerseAt, look_up, parse_reference};
pub use search::WordIndex;
pub use youversion::{
    YouVersionBible, fetch_youversion_bibles, parse_youversion_page, sort_bibles,
};
pub use youversion_text::{
    YouVersionOutline, fetch_youversion_chapter, fetch_youversion_outline,
    parse_youversion_copyright, parse_youversion_html, parse_youversion_index,
};

#[cfg(test)]
#[path = "../tests/unit/support.rs"]
mod test_support;
