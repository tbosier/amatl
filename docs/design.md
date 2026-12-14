# Design

Amatl makes one decision on the author's behalf: how the page looks. This
page records what was chosen and why, so a change can argue with a reason
instead of a taste.

## Where it comes from

Āmatl is the Nahuatl word for the bark paper that Mexica scribes folded
into books. The name sets the brief: a working document that people
read closely, made by hand with care, not an advertisement.

The look borrows from scientific printing more than from software. Rules
instead of shadows. Tables in the booktabs style, with three horizontal
lines and no vertical ones. Figures that are numbered, captioned and
referred to by number. Square corners. Color only where it carries
meaning.

## Type

| Role | Face | Why |
|---|---|---|
| Body text in papers, notes, books | XCharter | Michael Sharpe's extension of Bitstream Charter, which Matthew Carter drew for the coarse laser printers of the late 1980s. Plain, open shapes that survive a projector and a phone. It has a matching math font, XCharter Math, so formulas sit in the same type as the text. |
| Headings, reports, slides, captions | Archivo | A grotesque from Omnibus-Type made for both print and screen. It comes in several widths, so headings use the SemiExpanded SemiBold cut, which reads as a display face without a second family. |
| Code | Chivo Mono | From the same foundry as Archivo, so the two share proportions. |

All fonts ship inside the binary under open licenses (the SIL Open Font
License for Archivo, Chivo Mono and XCharter Math, the Bitstream license
for XCharter).
`amatl fonts DIR` copies them out with their licenses.

Numbers in tables use tabular lining figures, so columns line up. Body
text in the serif themes is justified with hyphenation; the sans themes
are set ragged right.

## Color

Everything sits on a pale, slightly cool paper (`#FAFCFA`) in near-black
ink (`#10171A`). A light wash (`#E7F3F4`) sits behind code and
callouts. Each theme adds one second ink, named with a
Nahuatl color word:

| Ink | Text | Fill | Dark theme |
|---|---|---|---|
| texotli (blue) | `#025B77` | `#54D0EC` | `#59D8EF` |
| nocheztli (cochineal) | `#9B1248` | `#F06A96` | `#F989AA` |
| xiuquilitl (indigo) | `#184687` | `#7FAEE9` | `#8CBAF7` |
| tlilli (black) | `#10171A` | `#C3CFD2` | `#E9F0F0` |

Text and fill are separate tokens on purpose. A color bright enough to
fill a title slide is too light to set type in, and a color dark enough
for type is too heavy for a field. Text on a fill is always the near-black
ink, never white.

A custom ink (`ink: "#365E7D"`) is accepted only if it reaches 4.5:1 on the
paper and the wash. Amatl derives the fill and dark-theme versions by
lightening it until each pairing passes.

### Contrast

Computed with the WCAG 2 formula. Text needs 4.5:1.

| Pair | Light | Dark (midnight) |
|---|---|---|
| Ink on paper | 17.6 | 15.0 |
| Ink on wash | 16.0 | 12.9 |
| Muted text on paper | 6.9 | 7.6 |
| Muted text on wash | 6.3 | 6.5 |
| Warning text on paper | 7.4 | 10.2 |
| Warning text on wash | 6.7 | 8.8 |

| Ink | Text on paper | Text on wash | Ink on fill | Dark text on dark wash |
|---|---|---|---|---|
| texotli | 7.4 | 6.7 | 10.0 | 8.9 |
| nocheztli | 7.9 | 7.2 | 6.2 | 6.5 |
| xiuquilitl | 9.0 | 8.2 | 7.9 | 7.5 |
| tlilli | 17.6 | 16.0 | 11.4 | 12.9 |

The test `every_text_pair_meets_aa` in `crates/amatl-core/src/theme.rs`
fails the build if any of these pairs drops below 4.5:1, for every ink and
for a few custom inks.

### Status and data

Warning text is amber (`#784900` light, `#EBC166` dark), a hue no ink uses,
so a warning is never mistaken for the brand. It always comes with an icon
and the word "Warning".

Charts take up to five series colors. Each reaches at least 3:1 against
the paper (light: 4.6, 4.6, 3.3, 6.9 and 4.4; dark: 5.0 to 5.4). Charts
with more series must name the ones that matter with `highlight=`, and the
rest turn gray. Lines are labeled at their ends where there is room, so
the legend is not the only way to tell them apart.

## Themes

| Theme | For | Body | Notes |
|---|---|---|---|
| monograph | papers, notes, books | XCharter, justified | default for papers |
| journal | papers | XCharter, two columns, smaller | sans headings |
| executive | reports | Archivo, ragged right | default for reports |
| lecture | slides, teaching | Archivo | default for decks |
| midnight | slides in dark rooms | Archivo on `#101C23` | the only dark theme |

## Layout

Slides are 960 by 540 units (720 by 540 at 4:3) with fixed margins, body
text at 26 units and titles at 40. One slide plan, shared by the PDF, web
and PowerPoint outputs, measures the text on each slide and gives charts
the room that is left. The PDF and the PowerPoint file each check the
result and warn when a slide runs over (N401, N402). The web deck does not
check; it uses the same plan, so a slide that fits in the PDF fits there
too in our examples, but nothing tests that for every slide.

## What it avoids

No gradients, glows or glass. No rounded cards with drop shadows. No
emoji or decorative icons; the only icons mark callouts. Motion appears
only in animations the author asked for, and readers who ask their system
for reduced motion get cuts.
