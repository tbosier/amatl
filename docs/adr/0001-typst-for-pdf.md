# 1. Typst for PDF

Status: accepted

## Context

Papers need real typesetting: justified text with hyphenation, math, page
breaks that keep figures with their captions, and footnotes at the foot of
the page. LaTeX does this well, but it is a large install that many
analysts do not have and cannot get approved on a work laptop.

## Decision

Embed the Typst compiler as a library. Amatl writes Typst markup from its
own document tree and compiles it in memory with the bundled fonts. Users
never see Typst and never install anything.

## Consequences

One binary builds PDFs offline in well under a second. The Typst version
is pinned in `Cargo.toml`, so output does not shift under a document. Typst
features Amatl does not expose stay unavailable, which is the point:
documents cannot reach past the language into a general programming
system.
