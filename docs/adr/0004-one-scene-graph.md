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

At a given size, a chart has the same ticks, labels and line positions in
every output. Sizes do differ: the web page draws an article's charts at
several widths so phones get a narrower one, and a narrower chart can get
fewer ticks than the PDF's. Shapes
can carry keys, which is how Morph and the web animation know which line
or node is which across frames. Text width is measured with the bundled
fonts, so labels that fit at one size fit at that size in the PDF and the
web page, which carry those fonts. PowerPoint uses them only where they
are installed, and a substitute font can run wider.
