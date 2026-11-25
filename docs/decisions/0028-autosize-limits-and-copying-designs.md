# 0028 — Autosize limits, one import box when pasting, and copying props and themes

- **Status:** Accepted (updated: props and themes don't paste into each other, see Update)
- **Date:** 2026-11-24
- **Phase:** 8

## Context

The owner asked for three changes:
1. Copying and pasting a theme's import box made **two import boxes** in one theme. A theme must never have more than one.
2. **Autosize** gets a **smallest and largest size**, as two number fields shown only while Autosize is on.
3. Props and themes can be **copied, pasted and duplicated** from their right-click menu.

## Decision

- **One import box:** when elements are pasted or duplicated, a copied import box stays one only if the slide is a theme that has none yet. Otherwise it becomes an ordinary text box, keeping its "Text" placeholder, which can then be edited. A theme pasted into the Props list loses its import box the same way, since props have none.
- **Autosize limits:** `TextStyle::autosize_min` and `autosize_max`, both `Option<u32>` in slide pixels. `None` means no limit.
  - The renderer searches sizes from Min (or 1) up to the lower of Max and the tallest line the box allows.
  - If the text doesn't fit even at Min, it is drawn at Min and overflows: the user asked for a smallest size.
  - If Min is larger than Max, Min wins.
  - The toolbar's **Min** and **Max** fields appear under Autosize only while it is on. Empty means no limit and shows "None", or "Multiple" when the selected boxes differ. The arrows step from the box's limit, or from the size it is drawn at when it has none.
- **Format 9 and protocol 9**, for the two new style fields. The JSON in the database reads them as `None`.
- **Copying props and themes:** the right-click menu has **Copy**, **Paste**, **Duplicate** and **Delete**. Right-clicking the list's empty space offers **Paste**.
  - A paste or duplicate goes to the **end** of the list being shown, named `Name [1]` (or the next free number), and is selected.
  - The copy can be pasted into either list.
  - Pictures on a copied design are kept while it is on the clipboard.

## Alternatives considered

- **Shrinking below Min when the text doesn't fit:** that ignores the setting. Overflow is visible, so the user can fix it.
- **Pasting right after the right-clicked design:** that needs reordering in the database, which designs don't have yet. The end of the list is simple and predictable.

## Consequences

- Format and protocol 9 (older files aren't converted before 1.0).

## Update (same day)

The owner decided **props and themes stay separate**: a copied prop pastes only into Props, and a copied theme only into Themes. The clipboard remembers which kind was copied, and Paste is grayed out in the other list. Pasting a theme into Props, and stripping its import box, no longer happens.
