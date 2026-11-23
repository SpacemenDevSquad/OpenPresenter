# 0015 — Slide labels and colors (sections)

- **Status:** Accepted
- **Date:** 2026-11-23
- **Phase:** 5

## Context

The owner wants to label and color-code slides by section, for example Verse 1 green, Verse 2 orange and Chorus red. The label shows only on the first slide of a section; the slides after it share its color. The owner decided:

- Sections are part of the deck, so **library decks keep them** too.
- They show **only in the operator window**, never on the projector.
- They're set in a **field in the editor** (in the Slide tab, above + Add Element), and by **selecting slides and right-clicking** them.
- **No presets** for now.
- The editor field changes **only the slide being edited** (not the whole section).
- They look like a **colored bar along the bottom of the card**, with the label on the first slide.
- Right-click offers **Set Label…** and **Remove Label**.

## Decision

- **Model:**
  - `Slide.label: Option<SlideLabel>`, with `SlideLabel { name, color }`.
  - A section is a run of consecutive slides in one deck with an equal label (same name and color); `model::section_starts` finds where each one starts.
  - Every slide carries its own label, rather than a "section starts here" marker, so labelling some slides never changes others by accident.
  - A label may have no text: setting only a color in the editor gives a color-only section.
  - A new label starts in the logo violet.
- **Storage:**
  - `#[serde(default)]` on the field keeps decks stored in the database (as JSON) loading, with no schema change.
  - `.opp`/`.oplib` files (postcard stores fields by position) go to **format 3** and the protocol to **version 3**.
  - v0.4.0's format-2 files get the "older test version" error; before 1.0 they aren't converted. The fixtures are now version 3.
- **Drawing:**
  - `slide-render` ignores labels.
  - The operator's slide card draws a 16-pixel strip of the color along its bottom edge, with the label in white on a section's first slide. The slide number moves to the right of that slide.
- **Editing:**
  - Right-click (Set Label… / Remove Label) acts on the selected slides in the Show grid when the clicked slide is selected, and on the clicked slide in the editor's list.
  - The dialog has the label and a color field; an empty label removes it.
  - The editor's field applies its text on Enter or when the field is left.
  - Every change is undoable.

## Alternatives considered

| Option | Why not |
|---|---|
| A marker on the first slide of a section | Labelling slides 3–5 would also change 6 onwards; per-slide labels are simpler to reason about. |
| Labels per playlist only | The owner wants them kept in the library. |
| Presets (Verse 1–4, Chorus…) with default colors | Not wanted for now. |
| Editing the whole section from the field | The owner chose this slide only; right-click covers several. |

## Consequences

- Arrangements (the order sections are sung in, features.md → Future) can build on these sections later.
- The Reflow editor (Phase 10) will need to show and keep labels.
