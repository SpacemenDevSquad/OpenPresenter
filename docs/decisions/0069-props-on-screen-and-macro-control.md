# 0069 — Props on screen, and macros that start and end macros

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 6)

## Context

Props have been made in the Overlays tab since Phase 8 (ADR-0024), with putting them on screen left for macros. The owner asked for:
- **Prop blocks:** "overlay prop X on display X", "overlay prop X", "remove prop X from display X", "remove prop X" and "remove all props".
- **Prop fade time:** a fade on and off for each prop, set in the editor's toolbar.
- **Macro blocks:** "end macro" (stops everything the macro is doing), "start macro X" (runs another macro alongside), and "start macro X and wait for finish".
- **A wider palette** that folds away, with its blocks at 80% so nothing overflows sideways.

The owner chose:
- a **blacked-out display hides props**;
- props fade over **0.5 s** unless changed;
- the palette **folds to a thin strip**;
- a macro started by a block is a **separate run**, even if that macro is already running. Only clicks on a pinned button are held back while that click's run goes.

## Decision

- **Model:** `Block` gets `EndMacro`, `StartMacro` and `StartMacroAndWait` (a macro's id), `ShowPropOn` and `HidePropFrom` (a prop's id and a display), `ShowProp` and `HideProp` (a prop's id), and `HideAllProps`. Macros and props are referred to by id, so renaming them doesn't break blocks; a deleted one shows "(deleted)". `Design::fade_ms` is a prop's fade, with `PROP_FADE_MS` (500 ms) as the default.
- **Database (schema 20):** `props.fade_ms`. A prop's **Fade (s)** field in the Overlays tab sets it.
- **Protocol (version 25):**
  - `ShowProp { prop, design, display }` puts a prop on one display or on every display (`None`), and sends the prop whole, since the output engine doesn't open the library.
  - `HideProp { prop, display }` takes it off one display or off every display.
  - `HideAllProps` takes every prop off.
- **Output engine (`props.rs`, tested):**
  - **Where a prop shows:** on every display except the ones it was taken off, or on the displays it was put on. It stays through slide changes until taken off.
  - **Drawing:** each prop is drawn see-through on the drawing thread at each window's size (`SlideRenderer::render_overlay`). It is laid over the picture with the layer shader, which now has an opacity. Props aren't part of the frame frozen for a crossfade, so they don't fade with the slides.
  - **Fading:** each window fades each prop on and off over the prop's fade time. A fade reversed halfway carries on from where it was.
  - **Black:** a display that is black, everywhere or on its own, fades its props off, and they come back when it is cleared.
  - **Limits:** a prop's videos show as placeholders.
- **Running macros:**
  - **Runs:** runs are now tracked one by one, so a macro can run more than once at the same time.
  - **"end macro":** stops every stack of its own run, and any waits, at once. Macros it started keep running.
  - **"start macro X":** starts a separate run of X and carries on.
  - **"…and wait for finish":** pauses that stack until X's run is done.
  - **Limit:** at most 32 runs at once, so a macro that starts itself stops instead of spreading forever; this is logged.
  - **Pinned buttons:** a button is lit, and held back, only while a run started from it goes.
  - **Prop blocks:** they read the prop from the library when they run, so the latest edit is shown.
- **Blocks with two choices:** a block can now hold two values, such as a prop and a display. Each opens its own menu of displays (added in Settings), macros or props. The palette shows only the numbers; menus appear once a block is on the grid. Blocks now read as three runs of words around their values, which also fixed the uneven spacing.
- **Palette:** 400 px wide, folding to a 36 px strip with its ‹ › button, blocks at 80%. Events: When this macro runs, end macro, start macro, start macro and wait. Output gains the five prop blocks.

## Alternatives considered

- **Props as part of the slide image:** every slide would be drawn again for every prop change, and props couldn't fade on their own.
- **One run per macro at most:** simpler, but the owner wants macros started by blocks to run alongside the same macro run from its button.

## Consequences

- Database schema 20 and protocol version 25.
- The operator's preview doesn't show props yet.
