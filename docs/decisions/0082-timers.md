# 0082 — Timers in macros

- **Status:** Accepted
- **Date:** 2026-11-27
- **Phase:** 11 (step 12)

## Context

The owner wants timers made entirely with macro blocks, mainly to put a countdown on a screen through a class name (for example "Service starts in 5:09" on a lobby TV). A timer counts down for a length ("1 hour") or to a time of day ("until 11 AM").

The owner chose:
- **"create timer NAME (NAME)":** naming a timer is a block, like a Scratch definition. Its round timer is dragged out as copies, one for each place it is used. It does nothing when the macro runs.
- **A timer belongs to its macro.**
- **Separate blocks** for a length and a time of day, each also "… and keep going" past zero (overtime); without it a timer stops at 0:00.
- **Stop, pause and resume; add or take time; "When timer T ends"; "timer T is done / is running".**
- **Automatic format:** 5:09, or 1:05:09 from an hour up.
- **A "join" block,** so text and a timer share one text box.
- **`chrono`** for the local time of day. It was already in the build through Slint. A RustSec advisory since marks it unmaintained (not a security problem); it is allowed in `deny.toml` until Slint drops it.

## Decision

- **Blocks** (a dark teal **Timers** category): create timer; count down for / until (each with "and keep going"); stop, pause and resume timer; add LENGTH to timer; When timer T ends (a hat); timer T is done / is running (pointed, for "if"); join (round). Timers themselves are round blocks, named by text; renaming the "create timer" block renames every use in its macro.
- **Model:** new `Block` variants; `TextValue` (typed text, a timer, or two joined) for "set class C text boxes to …", saved as a plain string when it is just text, so macros saved before keep their text; `Condition::timer` for a timer check in an "if" (absent on "is" conditions).
- **Places:** a timer's place (takes a timer), and a text place that is typed in or takes a timer or "join". A filled place is pulled out like a variable (ADR-0071).
- **Lengths** are typed hours:minutes:seconds, minutes:seconds or minutes ("-" takes time off). **Times of day** are "11:00 AM", "11am", "23:00" and so on; one up to an hour ago counts as today's (started late: zero, or overtime), anything older as tomorrow's.
- **Counting** happens in the operator, by the computer's clock. While a timer counts, a ticker looks four times a second: a timer reaching zero ends (it stops at 0:00 unless it keeps going) and its macro's "When timer T ends" stacks start; text boxes showing a timer get their new text (a protocol `SetClassText`, at most once a second). Nothing runs while no timer counts. Timers are gone when OpenPresenter quits or their macro is deleted.
- **Output engine:** a class's text changing now redraws only the looks (screens) it changed, keeping every other display's images, so a ticking timer doesn't redraw slides or interrupt videos elsewhere. A drawing made from a look's older text is dropped when it arrives.

## Alternatives considered

- **Timers in Settings, or shared by all macros:** the owner wants them inside their macro.
- **The output engine counting** (it would keep counting if the operator closed): macros, and so timers, belong to the operator; the protocol carries only the text shown.
- **One countdown block that guesses length or time of day:** "1:00" would be ambiguous.
- **`jiff` in place of `chrono`:** maintained, but a new dependency; `chrono` is in the build anyway.

## Consequences

- If the operator closes, timers on screen stop changing until it runs them again.
- A screen showing a timer redraws once a second.
