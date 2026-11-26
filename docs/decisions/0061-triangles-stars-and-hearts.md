# 0061 — Triangles, stars and hearts

- **Status:** Accepted
- **Date:** 2026-11-26
- **Phase:** 10 (added by the owner)

## Context

The owner asked for a triangle, a star and a heart in the list of shapes, next to the rectangle and the circle. The owner also asked for the **+ Add Element** menu to name its two groups, **Shapes** and **Content**.

## Decision

- **Model:** one new element, `Element::Shape`, with a `ShapeKind` (Triangle, Star, Heart). It has the same settings as a circle (`Ellipse`): a frame, a fill and an outline, with no corners, plus a class name. One element with a kind keeps every `match` on elements to one new arm, and more shapes later only need a new kind. Rectangles and circles stay as they are.
- **Drawing:** each shape is a path filling its frame. Stretched, it stretches, as a circle becomes an oval. The triangle points up, with its base along the bottom. The star is a regular five-pointed star with one point at the top, stretched to fill its frame. The heart is drawn with six curves. The outline is drawn inside the frame, as for other shapes, with round corners so a star's points don't spike past it.
- **Editor:** the menu lists Rectangle, Circle, Triangle, Star and Heart under **Shapes**, then Text Box, Image, Video and Audio under **Content**. The headings are menu items that can't be chosen. A new shape starts like a new circle: centered, 30% of the slide's height across, logo blue, no outline. Like a circle, it has no Corners setting.
- **Versions:** `.opp`/`.opd`/`.oplib` **format 20** and **protocol version 22**. Older files aren't converted before 1.0. The library database stores decks as JSON, so it needs no schema change.

## Alternatives considered

- **Three new element types:** each would need its own arm in every `match`, for no gain.
- **Folding circles into `Shape`:** tidier, but it rewrites working code and its saved form for no gain the owner can see.

## Consequences

- Importers never make these shapes.
