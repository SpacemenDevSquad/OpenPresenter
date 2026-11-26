# 0049 — Autosaving

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 6: autosaving)

## Context

The owner designed autosaving:
- A **Saving** section in Settings → Configuration with **Autosave** (on by default) and how often, **every X seconds** (15 by default).
- It autosaves **the open playlist to its file**.
- Only a playlist **with a file** is autosaved. A new playlist that was never saved isn't, and neither is one whose file is on an external drive that isn't connected.

## Decision

- A timer on the operator ticks every X seconds (5 to 3600; 15 by default). On a tick, the playlist is saved if all of these hold:
  - autosave is on;
  - it has **unsaved changes**;
  - it **has a file**;
  - the file's **folder exists** (a disconnected drive's folder doesn't);
  - no autosave is already being written.
- It is written **on a background thread** with the same atomic write as File → Save (a temporary file renamed over the old one), so the window never waits. The playlist is copied first. Changes made while it writes leave it unsaved, for the next tick.
- Skipped or failed autosaves say nothing; they are logged and tried again at the next tick. File → Save still reports errors.
- A tick while a dialog is open waits for the next tick.
- Saved in `settings` (`save.autosave`, `save.autosave_seconds`). Library decks were already saved as they are edited.

## Alternatives considered

- **Saving after every change** — the owner chose a fixed interval; a playlist with many pictures would be written very often while editing.
- **A separate recovery copy** — the owner asked for the playlist's own file to be saved.
- **Autosaving a never-saved playlist somewhere hidden** — the owner chose not to autosave those.

## Consequences

- Work in a saved playlist is at most X seconds behind its file.
- A new playlist is only protected once it has been saved once.
