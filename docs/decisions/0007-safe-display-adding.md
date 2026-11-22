# 0007 — Safe display adding: trial period, red ring and a ✕

- **Status:** Accepted
- **Date:** 2026-11-22
- **Phase:** 3

## Context

While testing Phase 3, the project owner ticked every display in Settings, including the main one. The output covered the whole main screen, operator window included, above every other window (ADR-0003). There was no way to reach the operator or close the output (`Esc`, Cmd+Q and window closing are deliberately ignored by the output, ADR-0005), so the computer had to be restarted.

The owner asked for:

- a failsafe on the output windows themselves, such as a ✕ that appears when the mouse is over a display;
- a new way of adding displays: a list of added displays, an "Add display" button that opens a list of the others, a **red ring** around the display being pointed at (only along its edges, so pointing at the main display doesn't hide it), and after OK a **15-second confirmation** that reverts if not answered.

This ADR changes parts of ADR-0004 (assigning displays) and ADR-0005 (the `AssignDisplay` command and the Settings layout).

## Decision

### Trial period, enforced by the output engine

- `AssignDisplay` is replaced by four commands: `AddDisplay`, `ConfirmDisplay`, `RemoveDisplay` and `HighlightDisplay`. Protocol version 1 hasn't been released yet, so it stays 1.
- `AddDisplay` shows the output on the display **on trial** for `DISPLAY_TRIAL_SECONDS` (15). The output engine removes it by itself unless `ConfirmDisplay` arrives in time. Only confirmed displays are saved to `displays.toml`.
- **The timer lives in the output engine, not the operator.** The case this guards against is exactly the one where the operator is hidden behind the output (or has crashed), so the operator can't be the one to undo it.
- `DisplayInfo` reports `added` and `on_trial` instead of a screen name. The operator opens its confirmation dialog when a display is on trial, and closes it when the trial ends for any reason.

### Red ring

- `HighlightDisplay { display }` draws a red ring along that display's edges: four thin windows (10 points), one per edge, above other windows, that **let mouse clicks through**. The middle of the display stays fully usable. `HighlightDisplay { display: None }` removes it.
- On macOS the strips are placed with AppKit, like the output windows (ADR-0003). On Windows and X11 they're placed with winit. **On Wayland apps can't place windows, so there is no ring**; the dialog still works.

### ✕ failsafe

- Moving the mouse over an output window shows the pointer and a ✕ in its top-right corner for 3 seconds. Clicking the ✕ removes that display (the same as Remove in Settings, and saved).
- This covers a display added by hand-editing `displays.toml` (which bypasses the trial), or anything else that ends up covering the operator.

### Operator changes made with this

- Settings: the category sidebar is on the **left**. Displays shows the added displays, each with **Remove**, and an **Add display…** button. Its dialog lists the displays not yet added; pointing at one sends `HighlightDisplay`. OK sends `AddDisplay`, which opens the confirmation dialog ("Keep showing on …?", Keep / Revert, countdown).
- The Clear and Black buttons and their keys (C, B and `.`) are removed, at the owner's request. Clear and black will come back as macro commands; `SetClear` and `SetBlack` stay in the protocol for that.
- Colours come from the owner's palette.

## Alternatives considered

| Option | Why not |
|---|---|
| A timer in the operator only | It fails in exactly the situation it's for: the operator hidden or crashed. |
| Never allow adding the operator's own display | Single-screen setups (testing, small rooms) may want it, and it doesn't protect against hand-edited configs. The trial plus the ✕ cover every case. |
| A global keyboard shortcut to close the output | Needs OS-wide hotkeys (permissions on macOS, nothing on Wayland), and a volunteer has to know it. |
| A transparent fullscreen window for the ring | Needs per-platform transparent, click-through windows; four opaque strips are simpler and work everywhere that can place windows. |

## Consequences

- A display can't be added permanently without someone seeing the confirmation and pressing Keep.
- The output engine wakes up at the end of each trial and when an idle pointer should hide, in addition to its once-a-second check. That's negligible.
- Hand-edited `displays.toml` files skip the trial; the ✕ is the safety net there.
- No ring on Wayland.
