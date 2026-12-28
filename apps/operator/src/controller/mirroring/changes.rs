//! What changed in a playlist, element by element (ADR-0024): worked out
//! by comparing it with how it was, sent, and applied to another copy of
//! it. Things are found by their tags, so a change applies to the right
//! slide wherever it has moved, and changes to different elements of one
//! slide, made at once on two computers, both survive.

use model::{Element, Item, Presentation, Slide, Tag};
use serde::{Deserialize, Serialize};

/// A change to a playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Change {
    /// Every item's tag, in order, as the sender has them.
    items: Vec<u64>,
    /// Items the sender removed.
    removed: Vec<u64>,
    /// Items added or changed.
    updates: Vec<ItemUpdate>,
}

/// An item added or changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ItemUpdate {
    tag: u64,
    /// The item without its slides.
    header: Item,
    /// Every slide's tag, in order.
    slides: Vec<u64>,
    removed: Vec<u64>,
    /// Slides added or changed.
    updates: Vec<SlideUpdate>,
}

/// A slide added or changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SlideUpdate {
    tag: u64,
    /// The slide without its elements.
    header: Slide,
    /// Every element's tag, in order.
    elements: Vec<u64>,
    removed: Vec<u64>,
    /// Elements added or changed, with their tags.
    changed: Vec<(u64, Element)>,
}

/// What changed from `before` to `after`, or `None` if nothing did.
/// Copies must have tags of their own first (`model::retag_copies`).
pub(crate) fn difference(before: &Presentation, after: &Presentation) -> Option<Change> {
    let updates: Vec<ItemUpdate> = after
        .items
        .iter()
        .filter_map(|item| item_update(find(&before.items, item.tag, |item| item.tag), item))
        .collect();
    let items = tags(&after.items, |item| item.tag);
    let removed = removed(&before.items, &items, |item| item.tag);
    let reordered = items != tags(&before.items, |item| item.tag);
    (reordered || !removed.is_empty() || !updates.is_empty()).then_some(Change {
        items,
        removed,
        updates,
    })
}

/// Applies `change` to `presentation`. Things the sender didn't know of
/// yet (added here meanwhile) stay, beside what came before them.
pub(crate) fn apply(presentation: &mut Presentation, change: &Change) {
    let current = std::mem::take(&mut presentation.items);
    let order = merged_order(
        &change.items,
        &change.removed,
        &tags(&current, |item| item.tag),
    );
    presentation.items = order
        .into_iter()
        .filter_map(|tag| {
            let existing = find(&current, Tag::from_raw(tag), |item| item.tag);
            match change.updates.iter().find(|update| update.tag == tag) {
                Some(update) => Some(apply_item(existing, update)),
                None => existing.cloned(),
            }
        })
        .collect();
}

fn item_update(before: Option<&Item>, after: &Item) -> Option<ItemUpdate> {
    let empty = Vec::new();
    let before_slides = before.map_or(&empty, |item| &item.slides);
    let updates: Vec<SlideUpdate> = after
        .slides
        .iter()
        .filter_map(|slide| slide_update(find(before_slides, slide.tag, |slide| slide.tag), slide))
        .collect();
    let slides = tags(&after.slides, |slide| slide.tag);
    let removed = removed(before_slides, &slides, |slide| slide.tag);
    let header = Item {
        slides: Vec::new(),
        ..after.clone()
    };
    let changed = match before {
        None => true,
        Some(before) => {
            header
                != Item {
                    slides: Vec::new(),
                    ..before.clone()
                }
                || slides != tags(&before.slides, |slide| slide.tag)
                || !updates.is_empty()
        }
    };
    changed.then(|| ItemUpdate {
        tag: after.tag.raw(),
        header,
        slides,
        removed,
        updates,
    })
}

fn slide_update(before: Option<&Slide>, after: &Slide) -> Option<SlideUpdate> {
    let empty = Vec::new();
    let before_elements = before.map_or(&empty, |slide| &slide.elements);
    let changed: Vec<(u64, Element)> = after
        .elements
        .iter()
        .filter(|element| find(before_elements, element.tag(), Element::tag) != Some(*element))
        .map(|element| (element.tag().raw(), element.clone()))
        .collect();
    let elements = tags(&after.elements, Element::tag);
    let removed = removed(before_elements, &elements, Element::tag);
    let header = Slide {
        elements: Vec::new(),
        ..after.clone()
    };
    let differs = match before {
        None => true,
        Some(before) => {
            header
                != Slide {
                    elements: Vec::new(),
                    ..before.clone()
                }
                || elements != tags(&before.elements, Element::tag)
                || !changed.is_empty()
        }
    };
    differs.then(|| SlideUpdate {
        tag: after.tag.raw(),
        header,
        elements,
        removed,
        changed,
    })
}

fn apply_item(existing: Option<&Item>, update: &ItemUpdate) -> Item {
    let empty = Vec::new();
    let current = existing.map_or(&empty, |item| &item.slides);
    let order = merged_order(
        &update.slides,
        &update.removed,
        &tags(current, |slide| slide.tag),
    );
    let slides = order
        .into_iter()
        .filter_map(|tag| {
            let existing = find(current, Tag::from_raw(tag), |slide| slide.tag);
            match update.updates.iter().find(|slide| slide.tag == tag) {
                Some(slide) => Some(apply_slide(existing, slide)),
                None => existing.cloned(),
            }
        })
        .collect();
    Item {
        slides,
        tag: Tag::from_raw(update.tag),
        ..update.header.clone()
    }
}

fn apply_slide(existing: Option<&Slide>, update: &SlideUpdate) -> Slide {
    let empty = Vec::new();
    let current = existing.map_or(&empty, |slide| &slide.elements);
    let order = merged_order(
        &update.elements,
        &update.removed,
        &tags(current, Element::tag),
    );
    let elements = order
        .into_iter()
        .filter_map(|tag| {
            let changed = update
                .changed
                .iter()
                .find(|(changed, _)| *changed == tag)
                .map(|(_, element)| element);
            let mut element = changed
                .or_else(|| find(current, Tag::from_raw(tag), Element::tag))?
                .clone();
            *element.tag_mut() = Tag::from_raw(tag);
            Some(element)
        })
        .collect();
    Slide {
        elements,
        tag: Tag::from_raw(update.tag),
        ..update.header.clone()
    }
}

/// The sender's order, with what only this copy has kept after whatever
/// came before it here, and nothing either side removed.
fn merged_order(sent: &[u64], removed: &[u64], current: &[u64]) -> Vec<u64> {
    let mut order: Vec<u64> = sent.to_vec();
    for (index, tag) in current.iter().enumerate() {
        if order.contains(tag) || removed.contains(tag) {
            continue;
        }
        let after = current[..index]
            .iter()
            .rev()
            .find_map(|earlier| order.iter().position(|placed| placed == earlier));
        order.insert(after.map_or(0, |position| position + 1), *tag);
    }
    order
}

fn tags<T>(things: &[T], tag: impl Fn(&T) -> Tag) -> Vec<u64> {
    things.iter().map(|thing| tag(thing).raw()).collect()
}

fn removed<T>(before: &[T], now: &[u64], tag: impl Fn(&T) -> Tag) -> Vec<u64> {
    tags(before, tag)
        .into_iter()
        .filter(|raw| !now.contains(raw))
        .collect()
}

fn find<T>(things: &[T], wanted: Tag, tag: impl Fn(&T) -> Tag) -> Option<&T> {
    things.iter().find(|thing| tag(thing).same(wanted))
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/mirroring/changes.rs"]
mod tests;
