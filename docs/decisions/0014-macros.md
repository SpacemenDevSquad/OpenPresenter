# 0014 — Macros

- **Status:** Accepted

## Decision

People build their own shortcuts by snapping blocks together, as in Scratch, on the **Macros tab**. A macro has a name and a symbol, and can be pinned to the Show tab or given a hotkey (0015). Macros are in the library database.

**Sharing.** Right-click → Export Macro… saves one as a `.opm` file (0004): its name, symbol and blocks, with its pin and hotkey left behind. File → Import Macro…, dropping the file or double-clicking it adds it to the end of the list, with a number if the name is taken. Prop, screen, timer and "start macro" choices name things in the library it came from, so importing clears them, and the person importing picks their own; display names and class names are plain words and stay. A macro's own variables are named in plain words, so their names stay. (Variables a macro asks for when it is imported may replace this later.) The blocks are kept as JSON text inside the file, as in the database.

**The canvas** (`controller/macros/canvas.rs`, tested without a window) keeps blocks in stacks. Dragging a block takes everything under it. Blocks snap within 32 units; hat blocks start a stack; dropping on the palette deletes. The palette's blocks have working menus: a block dragged out takes what they chose, and the palette keeps it until OpenPresenter quits. The view never pans away from the blocks. Each macro has its own undo.

**Blocks:**

| Category | What they do |
|---|---|
| Events | When this macro runs; end, start, or start and wait for a macro |
| Slides | Forward or back by slides or decks; the display variable; change or hide elements by class |
| Props | Props on and off; black and clear, on one display or all |
| Screens | Change a display's screen |
| Audio | Output, monitoring or this slide's volume |
| Timers | The library's timers: start, stop, reset, add time; "when it ends", "is done", "is running"; the timer block |
| Logic | Wait, repeat, if, if … else, "is" and "is not"; "join" |
| Variables | "set (variable) to …", for each kind; "When (variable) changes" |

**Running** (`controller/macros/run.rs`) is in the operator, with the same commands a remote could send.

- Every stack under "When this macro runs" runs at once. A macro clicked (pinned, or with Run on the Macros tab) stays lit until done and can't be started twice; one started by a block is a run of its own, at most 32 at a time.
- A run uses the macro as it was when started.
- A prop is read from the library when its block runs, so the latest edit shows.
- "is" says what it checks from its two sides: a prop on a display is "is currently overlaying", a display and a screen "is set to". The output engine reports which props are on screen, so conditions follow what is really there. An empty side never holds.
- Macros, props and screens are referred to by id, so renaming breaks nothing.

**Timers** are the library's, the ones the Show tab's Timers list shows: there is one set, made and changed there, and macro blocks choose one from a menu, by id, or take a timer block dropped in. Start, stop and reset do what the list's buttons do. They count in the operator by the computer's clock. A timer is "done" from reaching zero until it has time again (reset, or time added). "When timer T ends" stacks start in every macro, however the timer was started. A timer shows through a class ("set class X text boxes to…"), on slides, props and screens. Only the slides, props and screens that change are redrawn, once a second.

**Variables** belong to one macro. A "set" block names one, chooses its kind (text, number, display, prop, screen or timer) and gives it a value. Every "set" block with the same name sets the same variable; a new one from the palette gets a name no other has. Clicking the name renames it everywhere; dragging it out gives a round copy, which goes into any place of its kind: numbers into counts, seconds and volumes, and text too; text into text; displays, props, screens and timers into their menus. A place keeps its own value under the copy, and gets it back when the copy is pulled out. Either side of "is" takes a copy, a display, prop, screen or timer block, or typed text ("(count) is 3"): text and numbers compare as numbers when both are, otherwise as text with case ignored.

- Each run starts with every variable blank. A place whose variable is blank, or of the wrong kind, does nothing; a blank side of "is" never holds.
- A place stores `Input::Set(value)` or `Input::Variable(name)`; the runner fills it in when the block runs. A text variable keeps a timer in it counting.
- "When (variable) changes" stacks start in the same run when a "set" block gives the variable a different value. One still running isn't started again, so stacks that set each other's variables can't go round forever.
- Changing a "set" block's kind changes every "set" block and copy with that name. Copies already in places of another kind stay, and do nothing.

**Temporary changes:** class changes last until restart, and "this slide's volume" until another slide goes live. Screen choices and device volumes are saved, like the same settings.

## Why not

- **Running macros in the output engine:** every step would need a message of its own.
- **Timers made by macro blocks:** two sets of timers, one only macros could see, confused people; a timer is now made once, in the Show tab, and used everywhere.
- **Tracking props in the operator:** wrong after an output restart.
- **`jiff` for timers:** `chrono` was already in the build through Slint, and timers need only the local time of day. Its "unmaintained" advisory is allowed in `deny.toml` until Slint drops it. `jiff` is in the build now too, for text boxes showing the time in other zones (ADR-0010), so timers can move to it then.

## Watch out

- If the operator closes, macros and timers stop.
- The operator's preview shows neither props nor changes made by class.
