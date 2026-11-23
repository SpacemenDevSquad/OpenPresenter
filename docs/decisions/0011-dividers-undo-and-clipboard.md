# 0011 — Playlist dividers, undo/redo and copy/paste

- **Status:** Accepted
- **Date:** 2026-11-23
- **Phase:** 4

## Context

The project owner asked for:
- copy and paste of elements and slides;
- undo and redo;
- adding, deleting and duplicating slides;
- tabs in the Show sidebar: Library, **Playlist** and Reflow (coming later).

The Playlist tab lists the playlist's songs; a click scrolls the grid to a song without changing the live slide. Its **+** creates a new song ("Untitled", one blank slide) or a **divider**: a full-width bar with large text that splits the playlist into sections.

The owner chose:
- **Undo** covers every change to the open playlist (or opened library song): editor edits, slides added or deleted, songs and dividers added, removed or renamed. History is cleared when another playlist is opened. Going live isn't undoable.
- **Slide tools** are in the Edit tab's slide list (shortcuts and a + button) and on right-click in the Show grid; a left click there still goes live.
- **A divider** has a name and a colour.
- **New songs and dividers** go after the selected Playlist entry, or at the end if none is selected.

## Decision

### Dividers in the model

- `Item` gains `kind: ItemKind`, which is `Song` or `Divider { color }`.
- A divider has no slides, so live control, slide numbering and the output engine don't change.
- `.opp` format 2 and protocol 2 are still unreleased, so they change in place and the fixtures are replaced. No database change is needed: library songs are never dividers.

### Undo and redo

- The operator keeps whole copies, not a list of individual changes. Every *finished* change commits the previous state to an undo stack: 200 steps, one stack for the playlist and one for the opened library song.
- A drag or a typing session commits once, when it ends.
- Undo while a change is still in progress undoes it too.
- A playlist is kilobytes of text, so copies are cheap. They are also far simpler and safer than recording each kind of change separately.
- Undoing restores the copy, marks the playlist unsaved and sends it to the output with `UpdatePresentation`. A library song is saved to the database again.

### Copy and paste

- The app has its own clipboard: one slide (with its slide size, so it's scaled when pasted into another size) or one element. It isn't shared with other apps.
- In the Edit tab, ⌘C / ⌘V / ⌘D / Delete act on the selected **element** when the slide was clicked last, and on the selected **slide** when the slide list was clicked last.
- A pasted or duplicated element is moved 40 slide pixels down and right, so it doesn't hide on top of the original.
- **Shortcuts are handled by the Show and Edit tabs themselves, not by menu items.** A menu shortcut would also catch ⌘C/⌘V/⌘Z while typing in a text field (the hex box, the font search, a text box). The Edit menu lists the same actions without shortcuts.

### Live slide when slides move

- Slides are numbered across the playlist, so adding or deleting slides renumbers those after them.
- As when an item is removed (Phase 4, part 2), the operator sends the edited playlist and then the live slide's new number.
- If the live slide itself was deleted, nothing stays live.

### Scrolling to a song

The grid's items are laid out by Slint. Each item watches a counter: when the Playlist tab bumps it and names that item, the item scrolls the grid to its own position. The bump happens a moment later (30 ms), so a grid that was just rebuilt has laid itself out first.

## Alternatives considered

| Option | Why not |
|---|---|
| Record each change as a command (with an inverse) | Many kinds of change, each needing its own undo code; easy to get subtly wrong. Copies cost little here. |
| Use the system clipboard | It would need a text format for slides and elements, and pasting OpenPresenter data into other apps isn't wanted. |
| Menu shortcuts for ⌘C/⌘V/⌘Z | They would take copy/paste and undo away from text fields. |
| A divider as a special slide | It would go live, and it would count in slide numbers, which a section bar shouldn't. |

## Consequences

- Phase 5 (playlists) can build drag-to-reorder on the Playlist tab, and its changes undo the same way.
- The Edit menu has no shortcut labels. The keys are listed in the README instead.
- Very large playlists with embedded media (later phases) may need a smarter undo that doesn't copy media. Media will be stored outside the copied model then.
