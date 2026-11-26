# 0071 — Variables, "is" conditions, and if blocks

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 11 (step 8)

## Context

The owner asked for:
- **if** and **if … else** blocks (Logic);
- **is** and **is not** blocks that compare two variables and fit into an if's condition, with their own pointed shape, as in Scratch;
- **variables:** a display, a prop and a screen, each first in its category, round as in Scratch, with a menu to choose what they stand for.

What "is" means depends on what is on its sides; for a prop and a display, it reads "is currently overlaying". Blocks should fit their words and contents cleanly. Also, the palette's blocks should line up on the left, so their notches line up, as in Scratch's palette.

The owner chose:
- these **pairs**:
  - prop and display: "is currently overlaying"; the other way round, "is currently overlaid by";
  - display and screen: "is set to"; the other way round, "is set on";
  - prop and screen: the prop is overlaying a display set to that screen ("is currently overlaying" / "is currently overlaid by");
  - two of a kind: "is" (the same one);
- **variables** also go into matching menus (a display variable into a display menu, and so on);
- **only "is" blocks** fit an if's condition, and an **empty condition doesn't hold**.

## Decision

- **Model:**
  - `Variable`: a display (label), a prop or a screen (`ScreenChoice`).
  - `Condition`: left and right sides (variables, or empty) and `negated` ("is not").
  - **New blocks:** `Block::Variable` and `Block::Compare` stand on the canvas on their own until dropped into a block. `Block::If { condition, body }` and `Block::IfElse { condition, body, else_body }`.
  - **Storage:** blocks stay in the database as JSON, so there is no schema change.
- **Knowing which props are on screen (protocol version 27):**
  - **Sharing the rule:** `PropPlace` (where a prop shows, with `on(display)`) moves into the protocol, so the output engine and the operator read it the same way.
  - **Reporting:** the output engine reports every prop on screen and where (`Event::PropsChanged`, and `OutputState::props` when the operator connects). Conditions therefore always follow what is really on screen, even after the operator restarts.
- **Checking conditions (`run::Facts`, tested):** an "if" checks its condition when it runs, against:
  - the props on screen;
  - the displays added in Settings;
  - the screen each display is set to (none: the default look).

  Either order of a pair means the same, and "is not" turns the answer around. A side left empty, or with nothing chosen, never holds, and nor does its "is not".
- **Running:** "if" runs its blocks once when the condition holds. "if … else" runs one stack or the other. Variables and "is" blocks left on their own do nothing.
- **The canvas (`canvas.rs`, tested):**
  - **Holding blocks:** if blocks are Cs like "repeat". "if … else" has a second stack under an "else" bar (40 units).
  - **Not in stacks:** variables (round, 40 units tall) and "is" blocks (pointed ends, 40 units) never snap into stacks, and nothing snaps onto them.
  - **Dropping in:** the window reports which place a dragged variable or "is" block is over, and the place lights up white. When the block is let go there, it goes in:
    - a display, prop or screen variable into a menu of the same kind (the menu takes its value);
    - any variable into a side of "is";
    - an "is" block into an if's condition.
  - **Pulling out:** a variable in "is", or an "is" block in an "if" (or a variable in that "is"), can be dragged back out as a block of its own.
  - **Wording:** "is" says what it checks from the kinds of its sides, and every shape is sized to its words and contents.
- **Palette:**
  - **Layout:** blocks line up on the left, 10 px in, so their notches line up.
  - **Variables first:** each variable is first in its category (display in Slides, prop in Props, screen in Screens).
  - **Logic:** wait, repeat, if, if … else, is and is not.

## Alternatives considered

- **Keeping track of props in the operator** from the commands it sends: simpler, but wrong after the output engine restarts, or when another client puts props on screen.
- **Keeping a variable in a menu as a separate block that can be dragged back out:** these variables stand for one chosen thing, so the menu taking its value is the same, and simpler. Variables stay separate blocks inside "is", where the kinds decide what is checked.

## Consequences

- Protocol version 27.
- A display variable on its own isn't a condition; conditions are "is" blocks.
