//! Props on the displays.

use serde::{Deserialize, Serialize};

/// Where a prop shows (ADR-0014).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropPlace {
    /// On every display except these (by label).
    Every {
        /// The displays it was taken off.
        except: Vec<String>,
    },
    /// On these displays only (none: off screen).
    Only(Vec<String>),
}

impl PropPlace {
    /// Whether it shows on display `label` (blacking out aside).
    pub fn on(&self, label: &str) -> bool {
        match self {
            Self::Every { except } => !except.iter().any(|known| known == label),
            Self::Only(displays) => displays.iter().any(|known| known == label),
        }
    }
}

/// A prop put on screen, and where it shows (ADR-0014).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropShown {
    /// Its id in the library.
    pub prop: i64,
    /// Where it shows.
    pub place: PropPlace,
}
