//! The copyright lines under a SongSelect download.

use model::DeckInfo;

/// What a song's footer says.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Footer {
    pub(crate) info: DeckInfo,
    /// The church's CCLI license number, for the Title slide.
    pub(crate) license: Option<String>,
}

/// Takes the footer (song details) off the end: the last block, when it
/// has a CCLI song number, a copyright line or a CCLI license line.
pub(crate) fn take_footer(paragraphs: &mut Vec<Vec<&str>>) -> Option<Vec<String>> {
    let last = paragraphs.last()?;
    let is_footer = last.iter().any(|line| {
        let lower = line.to_lowercase();
        lower.starts_with("ccli song")
            || lower.starts_with("ccli license")
            || lower.starts_with('©')
            || lower.starts_with("(c)")
            || lower.starts_with("copyright")
    });
    if !is_footer {
        return None;
    }
    paragraphs
        .pop()
        .map(|lines| lines.iter().map(|line| line.to_string()).collect())
}

/// Reads a footer's lines: authors, "CCLI Song #…", "© …", "CCLI License
/// #…"; SongSelect's terms-of-use line is left out.
pub(crate) fn read_footer(lines: &[String]) -> Footer {
    let mut footer = Footer::default();
    for line in lines {
        let line = line.trim();
        let lower = line.to_lowercase();
        if lower.starts_with("ccli song") {
            footer.info.ccli_number = digits_of(line).and_then(|digits| digits.parse().ok());
        } else if lower.starts_with("ccli license") {
            footer.license = digits_of(line);
        } else if let Some(rest) = line
            .strip_prefix('©')
            .or_else(|| line.strip_prefix("(c)"))
            .or_else(|| line.strip_prefix("(C)"))
            .or_else(|| {
                lower
                    .starts_with("copyright")
                    .then(|| &line["copyright".len()..])
            })
        {
            footer.info.copyright = rest.trim().to_string();
        } else if lower.starts_with("for use solely") || lower.contains("www.ccli.com") {
            // SongSelect's terms of use.
        } else if footer.info.author.is_empty() {
            footer.info.author = line.to_string();
        }
    }
    footer
}

/// The first run of digits in `line`.
fn digits_of(line: &str) -> Option<String> {
    let digits: String = line
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    (!digits.is_empty()).then_some(digits)
}
