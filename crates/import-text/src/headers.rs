//! Lines that name a section: Verse 1, Chorus.

/// Section names a header may start with (any capitalization).
const SECTION_NAMES: &[&str] = &[
    "verse",
    "chorus",
    "pre-chorus",
    "prechorus",
    "pre chorus",
    "post-chorus",
    "bridge",
    "tag",
    "intro",
    "outro",
    "ending",
    "interlude",
    "instrumental",
    "refrain",
    "coda",
    "vamp",
    "misc",
    "turnaround",
    "hook",
    "breakdown",
];

/// True for a section header: a known section name, optionally followed
/// by a short number or letter ("Verse 1", "Chorus 2", "Verse 1a") and a
/// colon, possibly in brackets ("[Bridge]").
pub(crate) fn is_header(line: &str) -> bool {
    let name = header_name(line).to_lowercase();
    if name.len() > 30 {
        return false;
    }
    SECTION_NAMES.iter().any(|section| {
        name.strip_prefix(section).is_some_and(|rest| {
            let rest = rest.trim();
            rest.is_empty() || (rest.len() <= 3 && rest.chars().all(|c| c.is_ascii_alphanumeric()))
        })
    })
}

/// A header as a label: without brackets or a final colon ("[Verse 1]:" →
/// "Verse 1").
pub(crate) fn header_name(line: &str) -> String {
    line.trim()
        .trim_start_matches(['[', '('])
        .trim_end_matches(':')
        .trim_end_matches([']', ')'])
        .trim()
        .to_string()
}

#[cfg(test)]
#[path = "../tests/unit/headers.rs"]
mod tests;
