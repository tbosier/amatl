# 3. Native PowerPoint objects

Status: accepted

## Context

Decks get edited after they are written: a manager changes a title, a
designer recolors a chart. A PowerPoint file made of slide pictures
cannot be edited.

## Decision

Write Office Open XML by hand. Titles are title placeholders, text is
paragraphs, tables are tables, equations are Office Math, and charts and
diagrams are ordinary shapes. Animation frames become ordered slides
joined by a Morph transition. The parts of the example deck were
checked by hand against the ISO/IEC 29500 transitional schemas, with each
Office extension replaced by its fallback. That check is not part of the
automated tests, which cover the package structure.

## Consequences

Everything stays editable. Viewers differ, so equations carry a picture
fallback, SVG images carry a PNG copy, and Morph falls back to a fade. We
have not been able to test in PowerPoint itself; see docs/outputs.md for
what has been checked.
