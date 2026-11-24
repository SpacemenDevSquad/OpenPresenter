# 0017 — Styled parts of text, vertical alignment and a faithful ProPresenter import

- **Status:** Accepted. Supersedes the "text only" part of ADR-0016.
- **Date:** 2026-11-24
- **Phase:** 6

## Context

ADR-0016 imported ProPresenter songs as text only, with groups as slide labels. After trying the owner's real files, the owner asked for:
- **layout and styling** to come over too: "nearly flawless for the user";
- **labels to always have a color**. Many groups have no color in the file, although ProPresenter shows one. Missing colors should take turns through presets (violet, blue, red, green, then again), and two sections next to each other must never share a color.

Facts found in the owner's sample files (8 songs, 153 text boxes):
- **Group colors:** many groups carry a color plus a link to ProPresenter's app-wide Groups list. Others with the same name carry nothing; ProPresenter fills those in from that list, which exports don't include.
- **Text styling:** it is in each box's **RTF** (font, size, color, bold, alignment).
- **The box's own settings:** its attributes hold capitals (ALL CAPS here), vertical alignment, scaling, margins, background, outline and shadow.
- **Mixed sizes:** 7 boxes (title slides) mix sizes in one box: a big title, then a smaller author/CCLI line. Our text boxes had one style per box.
- **Vertical position:** ProPresenter can put text at the top, middle or bottom of its box. Ours always centered it.

The owner chose: **styled parts** in text boxes (exact), and **vertical alignment** in text boxes and the editor.

## Decision

### Model (format 5, protocol 5)

- `TextBox.spans: Vec<TextSpan>`: byte ranges of the text whose font family, size, weight, italic, underline, strikethrough or color differ from the box. `None` means "as the box".
  - Ranges that are broken (overlapping, out of order, not on character boundaries) are ignored when drawing, never a crash.
  - Spans follow typed text (`TextBox::set_text`). Text typed inside a span, or right at its end, joins it, as in a word processor.
  - They scale with the slide.
- `TextStyle.vertical_alignment`: Top, Middle (the default, as before) or Bottom.
- `.opp`/`.oplib` **format 5** and **protocol 5**. Library decks are stored as JSON, and old rows load with no spans and Middle, so the database schema doesn't change.

### Drawing

- Each part is laid out with its own attributes (cosmic-text rich text, per-part font size). With Autosize, part sizes keep their ratio to the box's size.
- Boxes without parts draw exactly as before; the existing snapshots are unchanged.

### Editor

- The toolbar still styles the **whole box**: choosing a font, weight, italic, underline, strikethrough or color clears that setting from the box's parts.
- A new **font size** scales the parts' sizes with it, so a smaller author line stays smaller.
- Styling single words in the editor is a later feature.
- The Layout section gains **Vertical**: Top / Middle / Bottom icon buttons.

### Import

**Size and position:**
- **Deck size:** the OpenPresenter preset nearest ProPresenter's slide shape (16:9, 16:10 or 4:3), instead of the Settings → Deck default. Slides are built at ProPresenter's size and scaled to it, so nothing moves.
- **Text boxes:** position and size (minus text margins).

**Fonts:**
- The family comes from ProPresenter's font record when it matches. Otherwise it comes from the RTF's PostScript name: "HelveticaNeue-Bold" → Helvetica Neue, weight 700. ("MT"/"PSMT" suffixes are dropped.)
- A font that isn't installed falls back to Noto Sans, and the editor says so (as before).

**Text styling:**
- Size, color with opacity, bold/weight, italic, underline and strikethrough.
- Paragraph alignment and ALL CAPS.
- Vertical alignment.
- Autosize when ProPresenter scales the font up. "Shrink to fit" keeps ProPresenter's size.

**Mixed styles:** the style of most of a box's text becomes the box's style. Pieces that differ become styled parts.

**Backgrounds and shapes:**
- A box's background and outline (solid, dashed, dotted).
- Shapes with a background or outline become rectangles.
- A slide's background color becomes a full-slide rectangle at the back.

**Reported, not imported:** shadows, outlines around letters, line spacing, rotation (imported straight), gradient and picture backgrounds, small caps and title case. One line per song names the kinds found.

**Label colors**, for a group with no color, in this order:
1. the color of a group with the same name in the same song;
2. else in the same import (the other songs of the playlist or library import, which is now read as one batch);
3. else the next preset: violet, blue, red, green, then again. A preset is skipped when a section right next to it already has that color.

Unlabeled (blank) slides separate sections.

## Alternatives considered

| Option | Why not |
|---|---|
| Split mixed-style boxes into several boxes | No format change, but line positions would be guessed, and editing the text would mean editing several boxes. |
| One style per box (the first part's) | Title slides would lose their smaller author lines. |
| Per-character styling in the editor now | Much larger editor work. The import needs only the model and renderer; the editor can add it later. |
| Keep the Settings default size for imported decks | Boxes would stretch or move on decks of another shape. |
| Ship ProPresenter's group colors | They live in the user's ProPresenter settings, not in exports. Taking colors by group name from the same import is the closest match. |

## Consequences

- Imported songs look like they did in ProPresenter, apart from the reported effects and fonts that aren't installed. This was checked with the owner's 8 sample songs; they are copyrighted, so they are not committed. Repeat with `OPENPRESENTER_PROPRESENTER_SAMPLES`.
- Text shadows, letter outlines and line spacing are now the most visible gaps. They are candidates for a later phase.
- Format-4 files aren't converted before 1.0 (owner's rule).
