# Outputs

`amatl build` writes a PDF and a web page for every document, and a
PowerPoint file for decks. They come from one parsed document, so numbers,
labels and references agree across all of them.

## What each output does with each feature

| Feature | PDF | Web page | PowerPoint (decks) |
|---|---|---|---|
| Text, lists, links | yes | yes | yes, as editable text |
| Math | typeset by Typst | MathML, no script needed | Office Math (editable), with a picture for viewers that lack it |
| Numbered equations and references | yes | yes, as links | yes |
| Theorems, proofs, callouts | yes | yes | yes |
| Tables | yes | yes | native tables |
| Charts and diagrams | vector | inline SVG, with the numbers in a "Data" disclosure | native shapes you can recolor and move |
| Images (SVG and bitmaps) | yes | yes, embedded | yes; SVG keeps a PNG copy for older viewers |
| Footnotes | page foot | end of page; on slides, the slide foot | slide foot |
| Citations and bibliography | yes | yes | yes |
| Animation | every frame, small and labeled (or the last, with `print=final`) | step, play and pause; arrow keys step frames on slides | one slide per frame, joined by the animation's transition (Morph for `morph`) |
| Reveal | content shows | appears on the next key or click | click-to-appear builds |
| Speaker notes | left out | notes panel (`N` key) | PowerPoint speaker notes |
| Table of contents | yes | yes | no |

The web page is one file with its fonts and images inside. It makes no
network requests, and its Content-Security-Policy allows only its own
script. It works from a USB stick or an email attachment.

## Fonts

The PDF and the web page carry their fonts. A PowerPoint file cannot, so
on a computer without them PowerPoint and Keynote substitute other fonts.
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
- PowerPoint: every part of every example deck validates against the
  ECMA-376 schemas for PresentationML and DrawingML, and loads in
  python-pptx. The decks were opened in macOS Quick Look and in Keynote, and
  every slide was looked at.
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
