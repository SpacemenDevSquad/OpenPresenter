# 0005 — Slides, decks and elements

- **Status:** Accepted

## Decision

**A slide is an ordered list of elements**, the last on top. Each has a `Frame` in whole slide pixels (so it can be compared and hashed) and a rotation in whole degrees about its center. New kinds of element fit into the same list, editor and layer order.

| Element | Notes |
|---|---|
| Text box | Style, styled parts, background and outline |
| Rectangle, circle, shape | Triangle, star and heart are one `Shape` with a kind. Outlines are drawn inside the frame |
| Line | Two or more points, with or without an arrowhead at each end |
| Image, video, sound, live input | See 0009, 0011, 0012, 0013 |

**Text boxes.** A box has one style, plus `spans`: parts whose font, size, weight, color and so on differ. Broken spans are ignored, never a crash, and spans follow the text as it is typed. All caps keeps the text as typed and draws it in capitals. Raised and lowered text (for verse numbers, footnotes and exponents) is drawn at 60% of its size, above or below the line, without changing the line's height. Their underline and strikethrough are drawn at their size and level, not the line's. Autosize can have a smallest and a largest size; text that doesn't fit at the smallest overflows, so the user can see it.

**Gradients.** The background of a shape or a text box can run from its color to a second one, at an angle in degrees clockwise (0 is left to right, 90 top to bottom). Each end is reached exactly at the edge of the box. Pictures, videos and outlines have one color.

**Around letters.** Line spacing (in percent of the usual), an outline and a shadow are always the whole box's, never a styled part's. The outline grows outward, so letters keep their shape. The shadow is the shape of the letters and their outline, moved, blurred and filled with a color or a gradient. Both may reach past the box. A soft shadow is blurred at a smaller size, because drawing it whole took three times as long; it adds about 7 ms to a 1080p slide on an M-series Mac, on the background thread that draws slides ahead.

**Lines** go smoothly through their points; with only two they are straight. The frame is the box around the points, so moving an element works the same for all. A line is never turned or resized as a box: its points are moved. An arrowhead grows with the line's width, and is shorter on a short line.

**Rotated elements** are drawn upright into an image, which is then turned. Videos and moving pictures are turned by the GPU.

**Hidden elements** (the eye in the element list) are drawn nowhere, never play, and can't be selected.

**Each deck has its own** aspect ratio (16:9, 16:10, 4:3, or one of the user's own), transition and song details. Settings → Deck's Create New Ratio adds aspect ratios by ratio (16:8), resolution (1920 × 1080) or an added display's or output's resolution, copied once. They are 1080 slide pixels tall like the presets, so font sizes mean the same, are named by their shape to one (2:1, 2.35:1), and are kept in the operator's settings. Every Aspect ratio menu offers them. Deleting one changes no deck: it keeps its size. A display of another shape shows black bars. The transition into a slide is its own deck's.

**Transitions** are None (a cut, the default), Fade, Card (the new slide slides over the old one), Wipe (a soft edge), Block (the slide turns like a cube), Push and Confetti (the old slide breaks into small pieces that tumble and fall away, like Keynote's). All but None have a time; Card, Wipe, Block and Push have a direction, the way the new slide travels: Left comes in from the right. A deck stores the time and direction even while None or Fade hides them, so switching back keeps them. A slide can override its deck's transition (Edit → Slides → Transition): its own then plays whenever it comes on screen, going forward or back, and ticking the box starts it from the deck's. Settings → Deck only sets what new decks start with.

**Labels** (Verse 1, Chorus…) are on every slide of a section, not just the first, so labeling some slides never changes others. Only the operator shows them. Set Label lists the last 10 the user set, one per name with its latest color, for all presentations (in `settings`); imported labels don't join, or one import would push out the rest. macOS 27 hides pictures in menus unless each item asks, so `menu_pictures.rs` asks, or the labels' colors wouldn't show.

**Slide actions** (Edit → Slides → Slide Actions) are a slide's list of triggers: run a macro, show or hide a prop, start, stop or reset a timer. They run in order when a different slide goes live (judged by the slide's tag, so a click on the live slide or an edit to it runs nothing), never on a mirror, which follows its master's. Each finds its macro, prop or timer by a random key the library gives the row when it is added (`key` in `macros`, `props` and `timers`), never by row id or name: row ids start at 1 in every library, so a playlist brought from another computer would set off whatever had the same number. A key that isn't here does nothing, and the trigger shows the name it had, marked missing. A slide split in Reflow leaves its actions on the first half. A slide with actions shows the Macros tab's symbol in its top left corner in the Show and Edit slide lists, before the disabled eye.

**Disabled slides** can't go live, and Next and Previous skip them. The output engine enforces this, so keys on an output window and future remotes obey it too. A live slide that gets disabled stays up until the next move.

**Dividers** are playlist items with a name and a color and no slides, so they don't affect slide numbers.

## Why not

- **Splitting a box with mixed styles into several boxes:** positions would be guessed.
- **A "section starts here" marker:** labeling slides 3 to 5 would also change 6 onward.
- **Removing disabled slides before sending them:** the two programs would number slides differently.

## Watch out

- A turned text box cuts off text that reaches past the box.
