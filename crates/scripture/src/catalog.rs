//! The translations the Free Use Bible API offers
//! (`available_translations.json`).

use crate::error::ScriptureError;
use crate::source::{API, MAX_CATALOG_BYTES, agent, network};
use serde::Deserialize;

/// One translation that can be downloaded.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    /// The API's name for it, such as "BSB".
    pub id: String,
    /// Its name in its own language.
    pub name: String,
    /// Its name in English.
    #[serde(default)]
    pub english_name: String,
    /// Its abbreviation, such as "BSB".
    #[serde(default)]
    pub short_name: String,
    /// Its language's three-letter code, such as "spa".
    #[serde(default)]
    pub language: String,
    /// Its language's name in English, such as "Spanish".
    #[serde(default, rename = "languageEnglishName")]
    pub language_name: String,
    /// How many verses it has.
    #[serde(default, rename = "totalNumberOfVerses")]
    pub verses: u32,
}

#[derive(Deserialize)]
struct Catalog {
    translations: Vec<Listing>,
}

/// Downloads the list of translations. Blocking: call it off the window
/// thread.
pub fn fetch_catalog() -> Result<Vec<Listing>, ScriptureError> {
    let bytes = agent()
        .get(format!("{API}/available_translations.json"))
        .call()
        .map_err(network)?
        .body_mut()
        .with_config()
        .limit(MAX_CATALOG_BYTES)
        .read_to_vec()
        .map_err(network)?;
    parse_catalog(&bytes)
}

/// Reads the list's bytes: the translations that can be downloaded (ones
/// whose name can't be a folder name are left out), by name. See
/// [`language_first`](crate::language_first) for the computer's language
/// first.
pub fn parse_catalog(json: &[u8]) -> Result<Vec<Listing>, ScriptureError> {
    let catalog: Catalog =
        serde_json::from_slice(json).map_err(|error| ScriptureError::Damaged(error.to_string()))?;
    let mut listings: Vec<Listing> = catalog
        .translations
        .into_iter()
        .filter(|listing| crate::bible::plain_id(&listing.id).is_some())
        .collect();
    listings.sort_by_cached_key(|listing| listing.name.to_lowercase());
    Ok(listings)
}

#[cfg(test)]
#[path = "../tests/unit/catalog.rs"]
mod tests;
