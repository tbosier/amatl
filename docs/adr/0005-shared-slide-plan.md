# 5. One slide plan for all outputs

Status: accepted

## Context

A slide that fits in the web deck but overflows in the PDF is worse than
one that overflows everywhere, because the author only checks one.

## Decision

Before rendering, measure each slide's title and text with the bundled
fonts and give charts the height that is left (`crates/amatl-render/src/plan.rs`).
All three backends read the same chart heights.

## Consequences

Charts shrink to make room for text in every output at once. When even a
small chart does not fit, the author gets one warning that names the
slide.
