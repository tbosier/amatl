# 2. A separate HTML backend

Status: accepted

## Context

The web page is where people read on phones, step through animations and
copy numbers out of charts. A PDF converted to HTML, or Typst's HTML
export, would give a page that looks like paper and behaves like an image.

## Decision

Write HTML directly from the document tree: semantic elements, MathML for
math, inline SVG for charts and diagrams, one stylesheet and one small
script, all in a single file with its fonts.

## Consequences

The page reflows, works without a network, passes a strict
Content-Security-Policy and can be read by screen readers. The cost is a
second renderer to keep in step with the PDF. The shared slide plan
(ADR 5) and the shared scene graph (ADR 4) keep the two from drifting
where it matters most.
