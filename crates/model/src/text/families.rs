//! Which fonts slides use.

use crate::elements::element::Element;
use crate::slides::slide::Slide;

/// Every font family the text on `slides` names: each text box's own, and
/// those of its styled parts. Each once (ignoring capitals), in order of
/// first use. Used to carry fonts in files and to purge unused ones.
pub fn font_families_used<'a>(slides: impl IntoIterator<Item = &'a Slide>) -> Vec<String> {
    let mut families: Vec<String> = Vec::new();
    let mut add = |family: &str| {
        let family = family.trim();
        if !family.is_empty()
            && !families
                .iter()
                .any(|known| known.eq_ignore_ascii_case(family))
        {
            families.push(family.to_string());
        }
    };
    for slide in slides {
        for element in &slide.elements {
            if let Element::Text(text) = element {
                add(&text.style.font_family);
                for span in &text.spans {
                    if let Some(family) = &span.font_family {
                        add(family);
                    }
                }
            }
        }
    }
    families
}

#[cfg(test)]
#[path = "../../tests/unit/text/families.rs"]
mod tests;
