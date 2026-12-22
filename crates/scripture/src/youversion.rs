//! The translations a YouVersion Platform key can use (ADR-0022). They are
//! internet only: YouVersion's terms forbid keeping whole Bibles, so only
//! which ones the user added is kept, never their text.

use crate::error::ScriptureError;
use crate::source::{MAX_CATALOG_BYTES, agent};
use serde::{Deserialize, Serialize};

/// The API's address.
const YOUVERSION_API: &str = "https://api.youversion.com/v1";

/// The most pages of 99 asked for: far more than the catalog holds, so a
/// page token that never ends can't loop forever.
const MAX_PAGES: usize = 100;

/// One YouVersion translation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct YouVersionBible {
    /// YouVersion's number for it, such as 3034 for the BSB.
    pub id: u32,
    /// Its name, such as "Berean Standard Bible".
    pub title: String,
    /// Its name in its own language.
    #[serde(default)]
    pub localized_title: String,
    /// Its abbreviation, such as "BSB".
    #[serde(default)]
    pub abbreviation: String,
    /// Its language's tag, such as "en".
    #[serde(default)]
    pub language_tag: String,
}

impl YouVersionBible {
    /// The name to show: its own language's, else the English one.
    pub fn name(&self) -> &str {
        if self.localized_title.trim().is_empty() {
            &self.title
        } else {
            &self.localized_title
        }
    }
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    data: Vec<YouVersionBible>,
    #[serde(default)]
    next_page_token: Option<String>,
}

/// Lists every translation `key` can use, in all languages. Blocking: call
/// it off the window thread. A key YouVersion refuses is
/// [`ScriptureError::BadKey`].
pub fn fetch_youversion_bibles(key: &str) -> Result<Vec<YouVersionBible>, ScriptureError> {
    let key = key.trim();
    if key.is_empty() {
        return Err(ScriptureError::BadKey);
    }
    let agent = agent();
    let mut bibles = Vec::new();
    let mut token: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let mut request = agent
            .get(format!("{YOUVERSION_API}/bibles"))
            .header("X-YVP-App-Key", key)
            .query("language_ranges[]", "*")
            .query("page_size", "99");
        if let Some(token) = &token {
            request = request.query("page_token", token);
        }
        let bytes = request
            .call()
            .map_err(youversion_error)?
            .body_mut()
            .with_config()
            .limit(MAX_CATALOG_BYTES)
            .read_to_vec()
            .map_err(youversion_error)?;
        let (page, next) = parse_youversion_page(&bytes)?;
        bibles.extend(page);
        match next {
            Some(next) => token = Some(next),
            None => break,
        }
    }
    sort_bibles(&mut bibles);
    Ok(bibles)
}

/// Reads one page of the list: its translations, and the token for the
/// next page, if there is one.
pub fn parse_youversion_page(
    json: &[u8],
) -> Result<(Vec<YouVersionBible>, Option<String>), ScriptureError> {
    let page: Page =
        serde_json::from_slice(json).map_err(|error| ScriptureError::Damaged(error.to_string()))?;
    let next = page.next_page_token.filter(|token| !token.is_empty());
    Ok((page.data, next))
}

/// The YouVersion translations a user added, as text for the library's
/// settings.
pub fn added_to_text(bibles: &[YouVersionBible]) -> String {
    // Plain strings and numbers can't fail to become JSON.
    serde_json::to_string(bibles).unwrap_or_default()
}

/// Reads what [`added_to_text`] wrote.
pub fn added_from_text(text: &str) -> Result<Vec<YouVersionBible>, ScriptureError> {
    serde_json::from_str(text).map_err(|error| ScriptureError::Damaged(error.to_string()))
}

/// By language, then name.
pub fn sort_bibles(bibles: &mut [YouVersionBible]) {
    bibles.sort_by_cached_key(|bible| {
        (
            bible.language_tag.to_lowercase(),
            bible.name().to_lowercase(),
        )
    });
}

/// A refused key, or a network error, in words.
fn youversion_error(error: ureq::Error) -> ScriptureError {
    match error {
        ureq::Error::StatusCode(401 | 403) => ScriptureError::BadKey,
        other => ScriptureError::YouVersion(other.to_string()),
    }
}

#[cfg(test)]
#[path = "../tests/unit/youversion.rs"]
mod tests;
