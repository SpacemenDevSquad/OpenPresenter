//! The Reflow tab's rows (ADR-0006): each deck's title, its slides'
//! text boxes, and the dividers between.

use crate::ui::ReflowRow;
use model::{Element, Item, ItemKind};
use slint::SharedString;

/// Where `slide`'s text boxes are among its elements.
pub(crate) fn text_box_indices(slide: &model::Slide) -> Vec<usize> {
    slide
        .elements
        .iter()
        .enumerate()
        .filter(|(_, element)| matches!(element, Element::Text(_)))
        .map(|(index, _)| index)
        .collect()
}

/// The rows for `items`: dividers, and each deck's title and slides,
/// numbered from 1 in every deck.
pub(crate) fn rows_for(items: &[Item]) -> Vec<ReflowRow> {
    let mut rows = Vec::new();
    let mut index = 0usize;
    for item in items {
        if let ItemKind::Divider { color } = item.kind {
            rows.push(ReflowRow {
                heading: item.title.as_str().into(),
                divider: true,
                divider_color: crate::controller::editor::colors::to_slint_color(color),
                slide: -1,
                element: -1,
                ..ReflowRow::default()
            });
            continue;
        }
        rows.push(ReflowRow {
            heading: if item.title.is_empty() {
                "Untitled".into()
            } else {
                item.title.as_str().into()
            },
            slide: -1,
            element: -1,
            ..ReflowRow::default()
        });
        for (place, slide) in item.slides.iter().enumerate() {
            // Every slide of a section has its label (ADR-0005).
            let section = slide
                .label
                .as_ref()
                .map(|label| crate::controller::editor::colors::to_slint_color(label.color));
            let label: SharedString = slide
                .label
                .as_ref()
                .map(|label| label.name.as_str().into())
                .unwrap_or_default();
            let boxes: Vec<(usize, &str)> = slide
                .elements
                .iter()
                .enumerate()
                .filter_map(|(element, found)| match found {
                    // A screen's box showing another slide's text isn't
                    // its own text (ADR-0010).
                    Element::Text(text_box) if text_box.text_source.is_none() => {
                        Some((element, text_box.text.as_str()))
                    }
                    _ => None,
                })
                .collect();
            let row = |element: i32, text: &str, first: bool| ReflowRow {
                heading: SharedString::new(),
                divider: false,
                divider_color: slint::Color::default(),
                slide: index as i32,
                element,
                first,
                joins: place > 0 && element >= 0,
                disabled: slide.disabled,
                number: if first {
                    format!("Slide {}", place + 1).into()
                } else {
                    SharedString::new()
                },
                label: if first {
                    label.clone()
                } else {
                    SharedString::new()
                },
                has_section: section.is_some(),
                section_color: section.unwrap_or_default(),
                text: text.into(),
                held: false,
                held_color: slint::Color::default(),
            };
            if boxes.is_empty() {
                rows.push(row(-1, "", true));
            }
            for (position, (element, text)) in boxes.iter().enumerate() {
                rows.push(row(*element as i32, text, position == 0));
            }
            index += 1;
        }
    }
    rows
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/playlist/reflow_rows.rs"]
mod tests;
