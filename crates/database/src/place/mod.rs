//! Where the library is, moving it, and its backups (ADR-0004).

pub(crate) mod backups;
pub(crate) mod change;
pub(crate) mod copying;
pub(crate) mod location;
pub(crate) mod removal;

#[cfg(test)]
#[path = "../../tests/unit/place/support.rs"]
mod test_support;
