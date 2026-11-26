# 0062 — The slide's element list

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 10 (added by the owner)

## Context

On a crowded slide, elements hide behind each other and are hard to click. The owner asked for a list of every element on the slide, right above **+ Add Element**, in a box of a fixed height that scrolls (like the Library categories box), where clicking an element selects it.

The owner chose:
- **Front first**, as in Keynote and PowerPoint's selection pane.
- **Kind and content**: a small icon and a name.
- **⌘/Shift-click** to select several, and **drag to reorder**.
- **About six rows** tall.

## Decision

- **Box:** a 170 px box above **+ Add Element**, in the Edit and Overlays tabs, listing the slide's elements front first.
- **Rows:** each row has an icon for its kind and a name. A text box shows the first words of its first line (up to 40 characters). A video or sound shows its name, or its file's name if it has none. Anything else shows its kind: "Rectangle", "Circle", "Triangle", "Star", "Heart", or "Image" (pictures keep no file name).
- **Names cache:** video and sound names are looked up in the database once each and kept, because the rows are rebuilt while dragging. Media can't be renamed, so the kept names don't go stale.
- **Clicking:** a click selects the element, the same as clicking it on the slide. ⌘-click or Shift-click adds it to the selection or takes it out. The keyboard then works on the selection (arrow keys, ⌘Delete, ⌘C, and so on).
- **Dragging:** dragging a row up or down shows a violet line where it will go. Dropping it moves the element in front of or behind the others there, selects it, and saves it as one undo step.
- **Add Element menu:** every entry now starts with "Add" ("Add Text Box", "Add Rectangle", …). **Content** comes first, because it is used most, then **Shapes**.

## Alternatives considered

- **Back first** (the order elements are drawn in): reads upside down compared with the slide.
- **A list that grows with the slide:** a slide with many elements would push the inspector off screen.

## Consequences

- Pictures show as "Image": showing their file name would mean keeping it in the database and in files.
