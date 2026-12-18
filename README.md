# Amatl

Amatl turns one plain-text file into a typeset PDF, a self-contained web
page and, for talks, an editable PowerPoint deck. It is for people who
write with numbers: researchers, analysts and data scientists who want a
paper or a deck to look finished without spending an afternoon on layout.

```markdown
---
title: Did the new checkout help?
kind: deck
---

# The model

With a flat prior, $k$ orders in $n$ visits give

$$
\theta \mid k, n \sim \mathrm{Beta}(1 + k,\ 1 + n - k)
$$ {#eq:post}

---

# What the data says

::: chart {#fig:rate type=dot x=checkout y=rate low=low high=high}
| checkout | rate | low | high |
|----------|------|-----|------|
| old      | 3.1  | 2.8 | 3.4  |
| new      | 3.9  | 3.6 | 4.3  |

Orders per 100 visits, with 95% intervals from [@eq:post].
:::
```

Save it as `talk.md` and run:

```sh
amatl build talk.md
```

That writes `out/talk.pdf`, `out/talk.html` and `out/talk.pptx`. The equation is
numbered, the chart is drawn in the document's own type and colors, and
in PowerPoint the title, text, equation and chart are all objects you
can edit.

![Pages from the example paper, report, lecture notes and explainer](docs/img/pages.png)

![Six slides from the example talk](docs/img/talk.png)

Pages and slides from the [examples](#examples), as Amatl prints them.

## What it does

- Markdown with math, numbered figures, tables, equations and theorems,
  cross-references (`[@fig:rate]` prints "Figure 1"), footnotes, and
  citations from a BibTeX file in six styles.
- Charts (line, scatter, bar, dot with intervals, histogram, heatmap) and
  box-and-arrow diagrams, written in the document and drawn the same way
  in every output.
- Commutative diagrams in a subset of tikz-cd.
- Animations: a figure with frames that readers step through on the web,
  that prints frame by frame in the PDF, and that becomes a sequence of
  slides joined by Morph in PowerPoint.
- Decks with slide layouts, click-to-reveal, speaker notes and a web
  presenter that needs nothing but a browser.
- Five themes (monograph, journal, executive, lecture, midnight), with
  every text color checked to at least 4.5:1 contrast by a test.
- Error messages that point at the line and say how to fix it.

It does not run code. Analysis happens in your own scripts, which hand
Amatl CSV files. That keeps builds safe and the same every time, and it
keeps the numbers in the text traceable to the scripts that made them.

## Install

Amatl is one binary with its fonts and its PDF engine inside. Until there
are prebuilt releases, build it with a recent stable Rust:

```sh
cargo install --locked --git https://github.com/tbosier/amatl amatl
```

## Start

```sh
amatl init --kind paper my-paper     # or report, notes, deck
cd my-paper
amatl preview paper.md               # live preview at http://127.0.0.1:4317/
amatl check paper.md                 # report problems, write nothing
amatl build paper.md --out out       # PDF and HTML (and PPTX for decks)
amatl doctor                         # version, fonts and features
```

The [tutorial](docs/tutorial.md) takes about fifteen minutes.

## Examples

Each folder in [`examples/`](examples) has the source, its data, and the
script that made the data. The data are simulated, or computed from
formulas in the paper, the notes and the explainer, and each script
prints the numbers its document quotes. The scripts use only the Python standard library, except
the paper's, which needs NumPy and SciPy.

| Example | Kind and theme | Shows |
|---|---|---|
| [paper](examples/paper) | paper, journal | a 3-page two-column paper on Monte Carlo sample sizes: theorems with proofs, numbered equations, charts and tables from CSV, citations |
| [report](examples/report) | report, executive | a 10-page report on how much safety stock to hold: cover, contents, callouts, dot charts with intervals, a diagram, an appendix |
| [explainer](examples/explainer) | paper, lecture | a short web article on gradient descent with five animations that readers step through |
| [notes](examples/notes) | notes, monograph | 21 pages of lecture notes on probability for decisions, with 40 numbered theorems, examples and exercises |
| [diagrams](examples/diagrams) | notes, monograph | commutative diagrams: squares, a pullback, an adjunction, exact sequences, a cube. It has no data |
| [talk](examples/talk) | deck, lecture | a 14-slide deck on an A/B test, with an animated chart, in PDF, web and PowerPoint |

Build one with `amatl build examples/paper/paper.md`.

## Documentation

- [Tutorial](docs/tutorial.md)
- [Language reference](docs/language.md)
- [Outputs](docs/outputs.md): what each format supports, and how it was checked
- [Design](docs/design.md): typefaces, colors and contrast numbers
- [Decision records](docs/adr)

## Status

Version 0.1. The PDF and web outputs have been checked page by page on
the examples here. The PowerPoint files validate against the Office Open
XML schemas and open correctly in Keynote and macOS Quick Look, but they
have not yet been opened in Microsoft PowerPoint, and the Morph transition
has not been seen playing. Reports from PowerPoint users are welcome.

## The name

Āmatl is the Nahuatl word for the bark paper that Mexica scribes painted
their books on. A book itself was an āmoxtli.

## License

MIT or Apache 2.0, at your choice. The bundled fonts keep their own
licenses: Archivo, Chivo Mono and XCharter Math under the SIL Open Font
License, XCharter under the Bitstream Charter license. See [`fonts/licenses`](fonts/licenses).
