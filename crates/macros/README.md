# Macros

Macros without a window (ADR-0014): the blocks on the Macros canvas, turning them into a macro and back, running a macro one action at a time, and how timers count. The operator draws the canvas, carries the actions out and keeps the clock.

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | The crate's parts. |
| [`src/canvas/mod.rs`](src/canvas/mod.rs) | The blocks on the canvas, as plain data. |
| [`src/canvas/kinds.rs`](src/canvas/kinds.rs) | Lists the kinds of blocks and what each can do. |
| [`src/canvas/lists.rs`](src/canvas/lists.rs) | Keeps the stacks of blocks, and the ones inside others. |
| [`src/canvas/palette.rs`](src/canvas/palette.rs) | What the palette's blocks' menus chose, for the blocks dragged out. |
| [`src/canvas/values.rs`](src/canvas/values.rs) | Reads and changes the values in a block. |
| [`src/canvas/embedding.rs`](src/canvas/embedding.rs) | Puts blocks inside the fields of other blocks. |
| [`src/canvas/variables.rs`](src/canvas/variables.rs) | The macro's variables on the canvas: where they fit, renaming them, and changing their kind. |
| [`src/canvas/dragging.rs`](src/canvas/dragging.rs) | Drags blocks and snaps them together. |
| [`src/canvas/selection.rs`](src/canvas/selection.rs) | Selects, copies and deletes blocks. |
| [`src/canvas/places.rs`](src/canvas/places.rs) | Works out where every block is. |
| [`src/canvas/sizes.rs`](src/canvas/sizes.rs) | Works out how large every block is. |
| [`src/canvas/from_macro.rs`](src/canvas/from_macro.rs) | Lays a saved macro out as blocks. |
| [`src/canvas/to_macro.rs`](src/canvas/to_macro.rs) | Turns the blocks back into a macro. |
| [`src/runner/mod.rs`](src/runner/mod.rs) | Steps through a macro, one action at a time. |
| [`src/runner/actions.rs`](src/runner/actions.rs) | Lists what a running macro can ask for. |
| [`src/runner/conditions.rs`](src/runner/conditions.rs) | Tells whether a condition is true right now. |
| [`src/runner/variables.rs`](src/runner/variables.rs) | A run's variables, and the values blocks take from them. |
| [`src/timers/times.rs`](src/timers/times.rs) | Reads and writes lengths and times of day. |
| [`src/timers/counting.rs`](src/timers/counting.rs) | How a timer counts by the clock: the time left, stopping at zero, and the time of day it counts to. |
| [`src/timers/mod.rs`](src/timers/mod.rs) | Timers: how they count, and the times they show. |
| [`tests/unit/`](tests/unit/) | The tests, laid out in the same folders as `src/`. `canvas/support.rs` holds what several of them share. |
