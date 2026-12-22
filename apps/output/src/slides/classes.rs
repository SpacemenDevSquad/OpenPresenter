//! Changes macros make to elements by class name (ADR-0014), on slides,
//! props and screens: text boxes showing other text, and elements hidden.
//! Kept only while the output engine runs: they are never saved, and are
//! gone after a restart.

use model::{Element, Screen, Slide};

/// The changes made to elements by class.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ClassChanges {
    /// Text boxes of these classes show this text instead.
    texts: Vec<(String, String)>,
    /// Elements of these classes are hidden.
    hidden: Vec<String>,
}

impl ClassChanges {
    /// Text boxes of class `class` show `text`. Returns true if it changed.
    pub fn set_text(&mut self, class: &str, text: &str) -> bool {
        match self.texts.iter_mut().find(|(known, _)| known == class) {
            Some((_, old)) if old == text => false,
            Some((_, old)) => {
                *old = text.to_string();
                true
            }
            None => {
                self.texts.push((class.to_string(), text.to_string()));
                true
            }
        }
    }

    /// Hides (or shows again) the elements of class `class`. Returns true
    /// if it changed.
    pub fn set_hidden(&mut self, class: &str, hidden: bool) -> bool {
        let known = self.hidden.iter().any(|known| known == class);
        if known == hidden {
            return false;
        }
        if hidden {
            self.hidden.push(class.to_string());
        } else {
            self.hidden.retain(|known| known != class);
        }
        true
    }

    /// `screen` with the changes made to its own elements.
    pub fn apply(&self, screen: &Screen) -> Screen {
        let mut changed = screen.clone();
        if let Some(slide) = self.apply_to(&screen.slide) {
            changed.slide = slide;
        }
        changed
    }

    /// `slides`, each with the changes made.
    pub fn apply_to_all(&self, slides: &[Slide]) -> Vec<Slide> {
        slides
            .iter()
            .map(|slide| self.apply_to(slide).unwrap_or_else(|| slide.clone()))
            .collect()
    }

    /// `slide` with the changes made: its elements of a changed class show
    /// their new text, or are hidden. Elements without a class are never
    /// touched. `None` if none of its elements has a changed class.
    pub fn apply_to(&self, slide: &Slide) -> Option<Slide> {
        let touched = |element: &Element| {
            let class = element.class();
            !class.is_empty()
                && (self.hidden.iter().any(|known| known == class)
                    || (matches!(element, Element::Text(_))
                        && self.texts.iter().any(|(known, _)| known == class)))
        };
        if !slide.elements.iter().any(touched) {
            return None;
        }
        let mut changed = slide.clone();
        for element in &mut changed.elements {
            let class = element.class().to_string();
            if class.is_empty() {
                continue;
            }
            if self.hidden.contains(&class) {
                element.set_hidden(true);
            }
            if let Element::Text(text_box) = element
                && let Some((_, text)) = self.texts.iter().find(|(known, _)| *known == class)
            {
                // Its own text now, not another slide's (ADR-0010).
                text_box.text_source = None;
                text_box.set_text(text.clone());
            }
        }
        Some(changed)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/slides/classes.rs"]
mod tests;
