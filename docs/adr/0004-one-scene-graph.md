# 4. One scene graph for charts and diagrams

Status: accepted

## Context

Charts and diagrams appear in three outputs. Drawing each one three
times, in Typst, SVG and DrawingML, would let them disagree.

## Decision

Lay out every chart and diagram once, in Amatl's own coordinates, as a
small scene of rectangles, paths, circles and text with colors named by
role (ink, muted, series). Each backend only translates the scene.

## Consequences

A chart has the same ticks, labels and line positions everywhere. Shapes
can carry keys, which is how Morph and the web animation know which line
or node is which across frames. Text width is measured with the bundled
fonts, so labels that fit in one output fit in the others.
