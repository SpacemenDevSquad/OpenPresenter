# 0040 — No switch on screen, tidy after a crash, and managing the video folder by hand

- **Status:** Accepted
- **Date:** 2026-11-25
- **Phase:** 9 (step 2)
- **Builds on:** ADR-0039 (replaces its live switch to the converted video, and ADR-0037's removal of unused videos)

## Context

The owner asked:
1. What happens if the app is closed in the middle of a conversion? Is the temporary folder cleared at startup when nothing is waiting?
2. The output status dot: **red** for "Output disconnected", **green** for "Output connected".
3. A **Debug** settings page to show the output engine's frame-time overlay (FPS), for example while videos play.
4. **No switching from the temporary copy to the converted video while it is live**: that is sure to cause problems. The copy keeps playing until its slide is no longer live; only then is it deleted, and the switch happens.
5. In **Settings → Video**: **purge** the video folder, see **how large** it is, and **open** it. Unlike pictures, videos can't be cleaned up automatically, because a saved playlist may still refer to one.

## Decision

- **Videos are never removed automatically.** Pictures travel inside playlist files, so they can be cleaned up safely; a saved playlist only refers to its videos. ADR-0037's automatic removal of unused videos is dropped (`remove_unused_media` is gone).
  - **Settings → Video** shows the **video folder's size** and has **Open Video Folder** (Finder or the file manager) and **Purge Videos…**.
  - Purge asks first, and is refused while videos convert. It deletes every video and the database's records of them (`clear_media`). The output engine is told, so slides that used one show the placeholder.
- **After a crash or a forced quit:** a conversion can't continue from where it stopped. When OpenPresenter next connects to the output engine, it first **tidies the video folder** (`media::tidy_media_folder`):
  - it deletes half-written files, waiting copies and videos the database doesn't know;
  - it deletes the `converting` folder if nothing is waiting;
  - then videos still waiting **start converting again**.
- **No switch on screen:**
  - `convert_video` no longer deletes the waiting copy.
  - The operator deletes it only when its video isn't on screen (the live slide, or a display's screen while a slide is live). It checks when the conversion finishes and whenever the live slide changes.
  - The output engine matches the playing video by **name**, not file. When the video's file changes while it plays, it keeps playing its copy. The converted file is used the next time the slide goes live.
- **The output status dot:** green with "Output connected", **red** with "Output disconnected".
- **Settings → Debug → "Show frame times on the displays"**: off by default, saved by the operator. **`Command::SetDebugOverlay`** (**protocol 14**) shows or hides the `--debug` overlay (draw time and frames per second) on every output window. It is sent after connecting and whenever it changes.

## Consequences

- Protocol 14.
- The video folder only shrinks when the user purges it. Its size is shown so they can tell when.
- A crash mid-conversion costs the conversion's progress, not the video.
