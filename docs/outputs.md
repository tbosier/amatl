# Outputs

`amatl build` writes a PDF and a web page for every document, and a
PowerPoint file for decks. They come from one parsed document, so numbers,
labels and references agree across all of them.

## What each output does with each feature

| Feature | PDF | Web page | PowerPoint (decks) |
|---|---|---|---|
| Text, lists, links | yes | yes | yes, as editable text |
| Math | typeset by Typst | MathML, no script needed | display equations as Office Math (editable), with a picture for viewers that lack it; inline math, and equations inside callouts, theorems and lists, as Office Math with a text fallback (an equation that opens a list item is set at the left, after the number); math in tables as text with italic letters and raised or lowered scripts |
| Labeled arrows and inference rules | yes | yes | yes, as Office Math; in a table, or in the text fallback of inline math, a rule is one line of text such as (A; B)/C |
| Commutative diagrams | vector arrows under typeset math; one wider than the column or taller than the page shrinks to fit, with warning N406 when the width makes it shrink below half size; warning N303 names a label left on another arrow; the web page and PowerPoint use the same layout, but only the PDF writer checks it, so a diagram the PDF leaves out (in a frame that `print=final` skips) is not checked | SVG arrows under MathML, placed by the compiler, no script needed; one wider than the screen shrinks, then scrolls | native shapes, with an Office Math equation for each object and label; inside a callout, theorem, quote or list the diagram is replaced by a description in words, with warning N403 |
| Numbered equations and references | yes, as links | yes, as links | yes, as text without a link |
| Theorems, proofs, callouts | yes | yes | yes, as text; a chart, table, image or animation inside one (or inside a quote or list) is left out, with warning N403 |
| Tables | yes | yes | native tables |
| Charts and diagrams | vector | inline SVG, with the numbers of the plotted columns in a "Data" disclosure | native shapes you can recolor and move |
| Images (PNG, JPEG, SVG) | yes | yes, embedded | yes; SVG keeps a PNG copy for older viewers (an SVG that cannot be drawn is left out, with warning N404) |
| An image inside a sentence | its alt text | the image | its alt text |
| Footnotes | page foot | end of page; on slides, the slide foot | slide foot |
| Citations and bibliography | yes | yes | yes |
| Animation | every frame, small and labeled (or the last, with `print=final`) | step, play and pause; on slides the arrow keys step every animation in view together; a link to a label in a frame opens that frame; the browser's Print shows every frame, small, or only the last with `print=final` | one slide per frame, joined by Morph for `morph`, a cut for `none` and a fade otherwise; a keyed part of an equation moves with the whole equation |
| Chart with `frame=` | as an animation; every frame on the same scales | as an animation; with `morph`, lines change shape point by point and the Data table follows the frame | as an animation; matching marks have the same name on every slide, which is how Morph pairs them. How PowerPoint reshapes a line has not been checked |
| Reveal | content shows | appears on the next arrow key, space or swipe | click-to-appear builds; on a slide with an animation, each frame's slide repeats them, so the order differs from the web deck |
| Speaker notes | left out | notes panel (`N` key), left out with `notes: false` | PowerPoint speaker notes, left out with `notes: false` |
| Table of contents | yes | yes | no |

The web page is one file with its fonts and images inside. It makes no
network requests, and its Content-Security-Policy allows only its own
script. It works from a USB stick or an email attachment.

## Before you share a deck

Speaker notes are stored inside the web page and the PowerPoint file, and
anyone who has either file can read them. Put `notes: false` in the front
matter and build again to leave them out of both. This is a setting in the
document and not a build flag, so every later build and preview keeps to it.

## Fonts

The PDF and the web page carry their fonts. Amatl does not embed fonts in
PowerPoint files, so on a computer without them PowerPoint and Keynote
substitute other fonts.
Run `amatl fonts DIR` to copy the fonts (with their licenses) for
installing, or put `pptx-fonts: safe` in the front matter to use Arial,
Georgia and Courier New.

## How each output was checked

What we have checked, and what we have not:

- PDF: built by the Typst compiler embedded in Amatl and looked at page by
  page for the examples in this repository.
- Web page: looked at in Chrome at phone, tablet and desktop widths. Deck
  navigation was tested by sending key presses to a running page. It has
  not been tested in Safari or Firefox.
- PowerPoint: the example deck was checked part by part against the
  ISO/IEC 29500 transitional schemas for PresentationML and DrawingML, with
  each Office extension replaced by its fallback, which is what the schemas
  describe. That check was run by hand, not in CI. The Office-only parts
  (Office Math and Morph) are written to Microsoft's published
  specification, but no schema check covers them. The deck was opened in
  macOS Quick Look and in Keynote, and every slide was looked at.
- Commutative diagrams: looked at in the PDF, in Chrome at 1200 and 390
  pixels, and in Quick Look for PowerPoint. The compiler sizes each object
  and label with the bundled math font. In Chrome, the widths of 227
  objects and labels were within 0.25em of those sizes, and 186 of them
  within 0.1em. Morph between diagrams in PowerPoint has not been checked.
- Not yet checked: Microsoft PowerPoint itself, and the Morph transition,
  which only PowerPoint plays. If you open a deck in PowerPoint and
  something is off, please file an issue with the file.

Known differences in other viewers:

- Quick Look draws bullets a little left of the text margin. Keynote puts
  them at the margin, which is what the file asks for.
- Keynote sets the first column of a table a few points lower than the
  others.
- Keynote imports each animation frame as its own slide. Whether it turns
  Morph into a matching Keynote transition has not been checked.
