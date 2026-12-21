//! Single macros, to share: `.opm` (ADR-0014).

use crate::container::reading::{decode_container, read_file};
use crate::container::writing::{encode_container, write_atomically};
use crate::error::FileError;
use crate::packed::Attachments;
use model::{Macro, MacroSymbol};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// File extension of macro files, without the dot.
pub const MACRO_EXTENSION: &str = "opm";

/// First bytes of every `.opm` file.
const MACRO_MAGIC: &[u8; 8] = b"OPENPMAC";

/// What a `.opm` file holds. Its pin and hotkey belong to the library it
/// came from, so they stay there.
#[derive(Serialize, Deserialize)]
struct SharedMacro {
    name: String,
    symbol: MacroSymbol,
    /// The blocks as JSON, as the database keeps them: `postcard` can't
    /// read back the untagged [`model::TextValue`].
    stacks: String,
}

/// Encodes `shared` as the bytes of a `.opm` file: its name, symbol and
/// blocks, compressed with Brotli like every OpenPresenter file.
pub fn encode_macro(shared: &Macro) -> Result<Vec<u8>, FileError> {
    let stacks = serde_json::to_string(&shared.stacks)
        .map_err(|error| FileError::Encode(error.to_string()))?;
    let file = SharedMacro {
        name: shared.name.clone(),
        symbol: shared.symbol,
        stacks,
    };
    encode_container(MACRO_MAGIC, &file, &Attachments::default())
}

/// Reads a macro from the bytes of a `.opm` file, as it was exported (see
/// [`Macro::imported`] for what to clear before adding it).
pub fn decode_macro(bytes: &[u8]) -> Result<Macro, FileError> {
    let (file, _): (SharedMacro, Attachments) =
        decode_container(MACRO_MAGIC, bytes, FileError::NotAMacro)?;
    let stacks = serde_json::from_str(&file.stacks)
        .map_err(|error| FileError::Damaged(error.to_string()))?;
    Ok(Macro {
        name: file.name,
        symbol: file.symbol,
        stacks,
        ..Macro::default()
    })
}

/// Exports a macro to a `.opm` file, atomically like [`save`](crate::save).
pub fn save_macro(path: &Path, shared: &Macro) -> Result<(), FileError> {
    write_atomically(path, &encode_macro(shared)?)
}

/// Opens a `.opm` macro file.
pub fn load_macro(path: &Path) -> Result<Macro, FileError> {
    decode_macro(&read_file(path)?)
}

#[cfg(test)]
#[path = "../tests/unit/macros.rs"]
mod tests;
