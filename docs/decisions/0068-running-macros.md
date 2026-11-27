# 0068 — Running macros, and the first real blocks

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 5)

## Context

The owner asked for macros to run. Clicking a pinned macro in the Show tab runs it, and the button lights up violet so the operator can see it started. The sample blocks are replaced by nine real ones, with values that can be changed and a short tooltip on each:

| Block | Category | Value |
|---|---|---|
| **When this macro runs** | Events | — |
| **forward X slides** | Slides | slides, 1 by default |
| **back X slides** | Slides | slides, 1 by default |
| **black screen on display X** | Output | a display, chosen from a menu |
| **black screen** | Output | — (every display) |
| **clear screen on display X** | Output | a display; brings it back from black |
| **clear screen** | Output | — (every display back from black) |
| **Wait X seconds** | Logic (was Control) | seconds, 1 by default |
| **repeat X times** | Logic | times, 3 by default; holds blocks inside |

The owner chose:
- **Lit while running:** a running macro stays lit violet until it is done, and can't be started again until then, so a panicked double click doesn't run it twice.
- **Old blocks cleared:** blocks saved with the old sample blocks are cleared (no converters before 1.0).
- **Tenths of a second:** "Wait" takes tenths (0.1 to 3600 seconds).

## Decision

- **Model:** `Block` holds the blocks and their values: `Forward { slides }`, `Back { slides }`, `BlackDisplay { display }`, `Black`, `ClearDisplay { display }`, `Clear`, `Wait { tenths }`, and `Repeat { times, body }`. A "repeat" block holds its own stack, which can include other "repeat" blocks.
- **Database (schema 19):** every macro's blocks are cleared; names, symbols and pins stay.
- **Protocol (version 24):** `SetDisplayBlack { display, on }` blacks out one display, by its label as Settings → Displays lists it, or brings it back.
- **Output engine:**
  - **Per-display black:** it keeps a list of displays blacked out on their own, and a list of displays brought back while everything is black. `SetBlack` and moving to a slide reset both, as moving already turned black off.
  - **Per-window fades:** each window now has its own target and its own fade, so one display can fade to black while the others keep the slide. When nothing is blacked out on its own, every window fades together, as before.
- **Running (operator, `controller/macros/run.rs`, tested):**
  - **Which stacks run:** every stack that starts with "When this macro runs" runs at once, top to bottom.
  - **Steps:** "forward" and "back" send Next and Previous that many times, like the arrow keys. They skip disabled slides, and stop at the ends.
  - **Black and clear:** "black screen" and "clear screen" send `SetBlack`, and the display blocks send `SetDisplayBlack`. A display block with no display chosen does nothing; this is logged.
  - **Waiting and repeating:** "Wait" pauses with a timer, without blocking anything. "repeat" runs its blocks that many times, then carries on.
  - **Lit while running:** the macro is lit until every stack is done, and for at least 0.4 s, so even an instant macro visibly flashes. Clicks are ignored while it is lit.
  - **Edits mid-run:** a macro runs as it was when clicked; editing it meanwhile changes the next run.
- **The canvas (`controller/macros/canvas.rs`, tested):**
  - **"repeat" blocks:** a "repeat" block is a C. Blocks snap into it (at the top of its body or under any block inside), and it grows around them. Moving or deleting it takes what's inside, and selecting it with a box selects it by its bars.
  - **Numbers:** they sit in a white oval to click and type into. Enter or clicking elsewhere applies them, kept within their limits (1 to 999 slides or times, 0.1 to 3600 seconds). Something that isn't a number puts the old value back.
  - **Displays:** they sit in a darker oval ("choose" until set). A click opens a menu of the displays added in Settings → Displays.
  - **Saving:** every change is saved.
- **Tooltips:** hovering a block, in the palette or on the canvas, shows one sentence on what it does.

## Alternatives considered

- **Running macros in the output engine:** they would keep running if the operator crashed, but every macro step would need its own protocol message. Running them in the operator reuses the existing commands, which a remote can also send.
- **Black as a slide-level state only (`SetBlack` with a display list):** a new command is clearer and keeps `SetBlack` as it was.

## Consequences

- Database schema 19 and protocol version 24. Old macro blocks are cleared.
- Per-display black isn't in `LiveChanged` yet, so the operator's preview doesn't show it.
