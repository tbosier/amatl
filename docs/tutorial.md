# Tutorial

This takes about fifteen minutes. You will write a short paper, check it,
watch it update as you type, and turn the same ideas into slides.

## 0. Install

On macOS or Linux:

```sh
curl -fsSL https://github.com/tbosier/amatl/releases/latest/download/install.sh | sh
```

This puts `amatl` in `~/.local/bin` after checking the download's
checksum. If that folder is not on your `PATH`, the script prints the line
to add. For Windows, for a manual download, or to build with
`cargo install`, see [Install](../README.md#install) in the README.
Check that it worked:

```sh
amatl --version
```

To see what Amatl makes before you write anything, try the explainer
starter. It is one file with an animated chart and an animated equation:

```sh
amatl init --kind explainer my-first
amatl build my-first/explainer.md --open
```

## 1. Start a paper

```sh
amatl init --kind paper my-paper
cd my-paper
```

This makes three files: `paper.md`, `refs.bib` (a BibTeX file with one
entry) and `data.csv`. Open `paper.md`. It is ordinary Markdown with a
header:

```markdown
---
title: A short paper
author: Your Name
date: 2026
bibliography: refs.bib
---
```

Change the title and author.

## 2. Preview while you write

```sh
amatl preview paper.md
```

Open the address it prints (`http://127.0.0.1:4317/`). Each time you save
the document, or a data, image or bibliography file next to it (`.md`,
`.bib`, `.csv`, `.tsv`, `.json`, `.yaml`, `.png`, `.jpg`, `.svg` and the
like), the page rebuilds and keeps your scroll position. Preview watches the document's folder and three levels of
folders below it, up to 5,000 entries, and skips hidden folders, `out`,
`target` and `node_modules`. If you make a mistake,
the page shows the problem and where it is instead of the document.
Nothing is served beyond your own computer.

## 3. Math, labels and references

`paper.md` already has a display equation with a label:

```markdown
$$
p(\theta \mid y) = \frac{p(y \mid \theta)\, p(\theta)}{p(y)}
$$ {#eq:bayes}

Equation [@eq:bayes] is Bayes' rule. Section [@sec:results] shows the data.
```

`[@eq:bayes]` prints as "Equation (1)" and links to it. When you type the
word yourself, as here, Amatl prints only the number, so you never get
"Equation Equation (1)". The same works for
sections (`{#sec:...}`), figures (`{#fig:...}`), tables (`{#tbl:...}`) and
theorems (`{#thm:...}`). Renumbering is automatic.

## 4. A chart from a CSV

`data.csv` came with the template, and `paper.md` already plots it:

```markdown
::: chart {#fig:trend type=line data=data.csv x=year y=sales,costs y-label="Millions of dollars"}
Sales grew faster than costs after 2021.
:::
```

The text inside the block is the caption. The chart is drawn by Amatl, so
it matches the type and colors of the page, and the web version has the
numbers in a "Data" disclosure under it.

## 5. Cite a source

Cite by the key in `refs.bib`:

```markdown
The idea goes back to Bayes [@bayes1763].
```

The reference list appears at the end. A key that is not in the file is an
error, so a typo cannot slip into print.

## 6. Check and build

```sh
amatl check paper.md
amatl build paper.md --out out
```

`check` reports every problem a build would, with a suggested fix and
usually the line, and writes nothing. `build` writes `out/paper.pdf` and `out/paper.html`. The
HTML file is self-contained: email it, put it on a USB stick, open it on a
plane.

## 7. Slides

```sh
amatl init --kind deck my-talk
cd my-talk
```

In a deck, `---` starts a new slide and the first `#` heading is its
title:

```markdown
# What we found

- Sales grew faster than costs
- The gap opened in 2022

::: reveal
- And it is still widening
:::

::: notes
Pause here. Ask who expected this.
:::

---

# Keep the gap open {layout=statement}

One change, measured every month.
```

`amatl build talk.md --out out` now also writes `out/talk.pptx`, with real
text, tables and shapes that anyone can edit. In the web version, press
the arrow keys to move, `N` for speaker notes and `Escape` to see every
slide at once.

The speaker notes are inside `talk.html` and `talk.pptx`, where anyone you
send them to can read them. To share a deck without them, add
`notes: false` to the front matter and build again.

## 8. An animation

An animation is a figure with frames. Copy `posterior_day3.csv`,
`posterior_day7.csv` and `posterior_day14.csv` from `examples/talk` in
this repository into your folder. Then the same chart moves through three
days of data:

```markdown
::::: animation {#fig:belief transition=morph}
:::: frame {title="Day 3"}
::: chart {type=line data="posterior_day3.csv" x=rate y=A,B}
:::
::::
:::: frame {title="Day 7"}
::: chart {type=line data="posterior_day7.csv" x=rate y=A,B}
:::
::::
:::: frame {title="Day 14"}
::: chart {type=line data="posterior_day14.csv" x=rate y=A,B}
:::
::::
:::::
```

Each block needs more colons than the one inside it. On the web, with
`transition=morph`, each line moves and stretches from where it was to
where it is now. In the PDF every frame prints small and labeled. In
PowerPoint each frame is a slide.

If the frames differ only in their data, one CSV file and one chart are
enough. See
[An animated chart from one table](language.md#an-animated-chart-from-one-table).

`examples/talk` in this repository is a full deck built this way.

## Where next

- [Language reference](language.md): every block and option.
- [Outputs](outputs.md): what each format supports and how it was checked.
- [Design](design.md): the type, colors and contrast numbers.
