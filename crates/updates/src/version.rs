//! Comparing versions.

/// Whether `candidate` is a newer version than `current` (false if either
/// isn't a version).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (Version::parse(candidate), Version::parse(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

/// Whether `version` is a pre-release, like `1.3.0-beta.1`.
pub fn is_pre_release(version: &str) -> bool {
    Version::parse(version).is_some_and(|version| version.is_pre_release())
}

/// A version like `1.2.3` or `1.3.0-beta.1`, ordered as semantic versioning
/// orders them: a pre-release comes before its release.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Version {
    numbers: [u64; 3],
    pre: Vec<Identifier>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Identifier {
    // Numbers sort before words (declared first).
    Number(u64),
    Word(String),
}

impl Version {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let (release, pre) = match text.trim().split_once('-') {
            Some((release, pre)) => (release, Some(pre)),
            None => (text.trim(), None),
        };
        let mut parts = release.split('.');
        let mut numbers = [0u64; 3];
        for number in &mut numbers {
            *number = parts.next()?.parse().ok()?;
        }
        if parts.next().is_some() {
            return None;
        }
        let pre = match pre {
            Some(pre) => pre
                .split('.')
                .map(|part| {
                    if part.is_empty() {
                        None
                    } else {
                        Some(part.parse().map_or_else(
                            |_| Identifier::Word(part.to_string()),
                            Identifier::Number,
                        ))
                    }
                })
                .collect::<Option<Vec<_>>>()?,
            None => Vec::new(),
        };
        Some(Self { numbers, pre })
    }

    pub(crate) fn is_pre_release(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        self.numbers.cmp(&other.numbers).then_with(|| {
            match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                // A release comes after its pre-releases.
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            }
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/version.rs"]
mod tests;
