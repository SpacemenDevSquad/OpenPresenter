# 0019 — Disabled slides

- **Status:** Accepted
- **Date:** 2026-11-24
- **Phase:** 6

## Context

ProPresenter can disable slides: in its show mode they can't be put live, and moving through the show skips them. The owner asked for the same, toggled from a slide's right-click menu, for one slide or several selected slides.

The owner chose:
- **Look:** a disabled slide is dimmed, with a crossed-out eye.
- **Live slide:** a live slide that gets disabled **stays on screen** until the next move.

ProPresenter's files mark this too. All 160 slides of the owner's samples carry "is enabled = true". A disabled slide leaves the flag out.

## Decision

- **Model:** `Slide.disabled`. It is part of `.opp`/`.oplib` format 5 and protocol 5. Both are unreleased (this branch), so they change in place and the format-5 fixtures are rewritten. Library decks store slides as JSON, and old rows load as enabled.
- **Output engine:** the live state knows which slides can go live.
  - Next and Previous move to the next or previous *enabled* slide.
  - GoToSlide on a disabled slide is ignored. This also covers future remotes, which send the same commands.
  - Slides drawn ahead of time are enabled ones.
- **Operator:**
  - Right-click → **Disable Slide** / **Enable Slide**, or **Disable Slides** / **Enable Slides** when several are selected. The right-clicked slide decides: if it is disabled, all are enabled; otherwise all are disabled.
  - A click on a disabled slide doesn't put it live.
  - Disabled slides can still be selected, edited, copied and moved.
  - Changes go into undo and are saved like other slide changes.
- **ProPresenter import:** a slide without "is enabled" is imported disabled. A song where *no* slide says it is enabled comes from software that doesn't write the flag, and is imported all enabled.

## Alternatives considered

| Option | Why not |
|---|---|
| Skip disabled slides in the operator only | Keys on the output windows and future remotes would still reach them; the output decides what goes live. |
| Remove disabled slides from what the output receives | Slide numbers would differ between the two apps, breaking live control. |
| Move the output off a live slide when it is disabled | The owner chose to leave the screen alone. |

## Consequences

- A playlist whose slides are all disabled can't go live by key or click. That is intended.
- The live slide can be a disabled one (it was live when disabled); Next and Previous move on from it as usual.
