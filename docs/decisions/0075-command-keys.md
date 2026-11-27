# 0075 — Command keys the user can change, and a Hotkeys page

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 11)

## Context

The owner wants Settings to have three parts: **Configuration**, **Connections** and **Hotkeys**. Hotkeys has two sections:
- **Macros:** a hotkey for each macro (ADR-0074, which put it in Configuration before).
- **Commands:** the keys of the app's own commands (copy, paste, undo, new…). They start with each platform's defaults (macOS, and Windows/Linux), and the user can change any of them, with or without modifiers. Menu items without a default key are listed too, to be given one.

Until now about 60 shortcuts were written into the UI: menu shortcuts (`@keys(Control + S)`) and key handlers that compared the typed text (`event.text == "z"`) in the Show grid, the editor, the Macros tab, Reflow and the Playback window. Slint's own key bindings also match by typed text, which ⌥ changes on a Mac.

The owner chose:
- **One key per command.**
- **Typing and dialog keys stay fixed:** arrows, Home/End, Shift-selection and Esc while typing, and Return/Esc in fields and dialogs.

## Decision

- **One list of commands** (`apps/operator/src/commands.rs`): an id, a name, a heading, and a default for macOS and one for Windows and Linux, as `global-hotkey` text. Commands that used to have several keys are split: Next Slide (→), Next Slide (Clicker) (Page Down), Next Slide (Space Bar); Previous Slide (←) and Previous Slide (Clicker) (Page Up). Redo is ⌘⇧Z on a Mac and Ctrl+Y elsewhere (⌘Y and Ctrl+Shift+Z no longer redo by default).
- **Matched by the physical key.** The winit hook (ADR-0016, ADR-0074) notes which commands the pressed key is, just before Slint handles the same key. The key handlers ask `Commands.pressed("undo")` (a Slint pure callback) in place of comparing text. Several commands may share a key when they apply in different places (Italic while typing; Import Text File… otherwise).
- **Menus** show their command's key: their `shortcut` is a `keys` property of the `Commands` global, set from Rust with `slint::Keys::from_parts`, and the menu handles the key itself.
- **Saved** in the settings table as `hotkeys.command.<id>`: the key, `none`, or `default`. Choosing the default key again saves `default`, so it keeps following the platform.
- **Settings → Hotkeys** is a page of its own (Commands, then Macros), with Configuration and Connections. Each command has a key field (click, then press the keys; Esc cancels), **Clear** and, once changed, **Default**. A changed key another command also has says which ("Also Italic"). Opening another tab or Settings page stops recording.
- **Commands work only in OpenPresenter.** Copy in every app would break the others; macro hotkeys stay the only keys that work from other apps.

## Alternatives considered

- **Slint's `KeyBinding` elements:** built for this, but they match the typed text, so ⌥ combinations on a Mac would fail as in ADR-0074.
- **Several keys per command:** the owner chose one.
- **Leaving the typing keys in the list:** the owner chose to keep them fixed, like every text field.

## Consequences

- Text fields (search, names, Reflow's text) keep the system's own copy, paste and undo keys whatever the commands are set to.
- A new shortcut is added to the list, not written into a key handler.
- Hotkeys moved out of Configuration (ADR-0074's "Settings → Hotkeys" is now this page's Macros section).
