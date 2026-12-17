# Language reference

An Amatl document is a Markdown file with a front matter header and a few
fenced blocks. This page lists everything the compiler accepts. If something
is not here, the compiler does not know it, and `amatl check` will say so.

## Front matter

The file starts with YAML between two `---` lines.

```yaml
---
title: Did the new checkout help?
subtitle: Reading a two-week A/B test
author: Ada Lovelace
date: December 2026
kind: deck
theme: lecture
bibliography: refs.bib
---
```

| Key | Values | Default |
|---|---|---|
| `title`, `subtitle`, `date` | text | none |
| `author` | a name, or a list of names | none |
| `kind` | `paper`, `report`, `book`, `notes`, `deck` | `paper` |
| `theme` | `monograph`, `journal`, `executive`, `lecture`, `midnight` | by kind (below) |
| `ink` | `texotli`, `nocheztli`, `xiuquilitl`, `tlilli`, or a hex color in quotes | by theme |
| `page` | `a4`, `letter` | `a4` |
| `numbering` | `none`, `global`, `section` | `global` |
| `toc` | `true`, `false` | `true` for reports and books, else `false` |
| `cover` | `true`, `false` | `true` for reports and books, else `false` |
| `bibliography` | path to a BibTeX file | none |
| `citation-style` | `author-date` (the same as `chicago-author-date`), `apa`, `numeric` (the same as `ieee`), `nature`, `mla`, `american-physics-society` | `author-date` |
| `language` | a language tag such as `en` or `fr` | `en` |
| `keywords` | a list, or text separated by commas | none |
| `aspect` (decks) | `"16:9"` or `"4:3"`, with the quotes | `"16:9"` |
| `title-slide` (decks) | `true`, `false` | `true` |
| `pptx-fonts` (decks) | `theme` (the bundled fonts) or `safe` (Arial, Georgia, Courier New) | `theme` |
| `notes` (decks) | `true`, `false`: whether speaker notes go into the files | `true` |

Papers, books and notes default to `monograph`, reports to `executive`, and
decks to `lecture`. A custom `ink` must reach 4.5:1 contrast on the page, or
the build stops and prints the number it got.

An unknown key is a warning with a suggestion, so `bibliograpy:` tells you
about `bibliography:`.

## Text

Ordinary CommonMark: paragraphs, `*emphasis*`, `**strong**`, `` `code` ``,
links, lists, block quotes, tables, `~~strikethrough~~` and fenced code
blocks with a language name. Straight quotes become curly quotes.

Raw HTML is not rendered. It shows as text, with a warning, so a document
cannot inject markup into the web page.

Footnotes use the usual syntax:

```markdown
Visitors were split at random by session.[^split]

[^split]: Simulated data. See make_data.py.
```

## Headings, labels and references

Give anything a label with `{#prefix:name}` and refer to it with
`[@prefix:name]`. The reference prints as the right word and number, such as
"Figure 2" or "Equation (1)", and links to the target.

```markdown
# Results {#sec:results}

As [@fig:trend] shows, the effect held ([@sec:results]).
```

The prefixes are `sec`, `app`, `fig`, `tbl`, `eq`, `thm`, `lem`, `prop`,
`cor`, `def`, `ex`, `rem` and `slide`. A label that does not exist is an
error that points at the reference.

To point at a part of something, put it after a comma. The words print
after the number, as you typed them:

| You write | You get |
|---|---|
| `[@thm:key, (2)]` | Theorem 1 (2) |
| `[@thm:key, part (b)]` | Theorem 1 part (b) |
| `[@fig:trend, left; @tbl:costs]` | Figure 2 left and Table 1 |

They are plain text: math, emphasis, semicolons and square brackets there
are errors.

Write references inside brackets of their own. A bare `@fig:trend`, or one
with words in front of it as in `[see @fig:trend]`, prints as typed, and
`amatl check` warns about it.

Headings are numbered by default. Put `{-}` or `{.unnumbered}` after a
heading to leave it out of the numbering, as for a summary or a preface:

```markdown
# Summary {-}
```

A reference to a section without a number prints its title in quotes.

## Math

Inline math goes between single dollar signs, display math between double
ones. Label a display equation by putting the label right after the closing
`$$`:

```markdown
The rate is $\theta$, and

$$
\theta \mid k, n \sim \mathrm{Beta}(1 + k,\ 1 + n - k)
$$ {#eq:posterior}
```

Display math can sit inside a list item. Indent it like the rest of the
item's text. It stays in the item, and it can have a label:

```markdown
1. The weights sum to one:
   $$
   \sum_i w_i = 1
   $$ {#eq:weights}
2. By [@eq:weights], the mean is defined.
```

The math language is the LaTeX subset that people use in papers: scripts,
`\frac`, `\sqrt`, Greek letters, `\sum` and `\int` with limits, operators
such as `\Pr` and `\log`, accents, `\left( ... \right)`, `matrix`,
`pmatrix`, `cases`, `aligned` and `gathered`, `\text{...}`, `\mathbb`,
`\mathcal` and `\mathrm`. An unknown command is an error that names it.

`\key{name}{...}` gives part of a formula an identity that animation frames
share, so the part moves instead of fading (see Animation).

## Citations

Set `bibliography:` to a BibTeX file and cite by key:

| You write | You get (author-date) |
|---|---|
| `[@gelman2013]` | (Gelman et al. 2013) |
| `[@gelman2013, p. 4]` | (Gelman et al. 2013, 4) |
| `[@gelman2013; @kohavi2020]` | both, in one parenthesis |
| `[-@gelman2013]` | 2013, for when the name is already in the sentence |
| `[-@gelman2013, p. 4]` | 2013, 4 |

The bibliography goes at the end, or wherever you put a
`::: bibliography` block. Citing a key that is not in the file is an error,
and a key written without brackets (`@gelman2013`) prints as typed and gets
a warning.

## Blocks

Blocks open with three or more colons and a name, and close with a line of
the same number of colons. A block inside another needs fewer colons than
the one around it:

```markdown
:::: columns
::: column
Left.
:::
::: column
Right.
:::
::::
```

Options go in braces after the name. Values with spaces need quotes. An
option a block does not take is an error that lists the ones it does.

Inside quotes, write `\"` for a quote and `\\` for a backslash. Any other
backslash is an ordinary character, so TeX needs no extra ones:
`title="On $\alpha$"` works as typed, and so does `$\\alpha$`. A TeX row
break takes four: `$\begin{matrix} a \\\\ b \end{matrix}$`.

The `title` of a theorem or a callout and every `caption` may hold math and
emphasis. Other text options, such as a chart's `title` and `y-label`, are
plain text, and so are diagram labels and the `title` in the front matter.
Math in one of those prints as typed. `amatl check` warns when it is
plainly a formula, as in `$x^2$` or `$\alpha$`.

### Abstract

`::: abstract` holds the abstract of a paper or report.

### Theorems and friends

`theorem`, `lemma`, `proposition`, `corollary`, `definition`, `example`,
`remark` and `proof`. Each takes an optional `title`. All but `proof` are
numbered.

```markdown
::: theorem {#thm:hoeffding title="Hoeffding"}
If $X_i \in [0, 1]$ are independent, then ...
:::

::: proof
...
:::
```

### Callouts

`note`, `warning` and `insight`, each with an optional `title`. Each prints
with an icon and its name, so the meaning does not depend on color.

### Figures and images

```markdown
::: figure {#fig:map src="map.png" alt="Stores by region" width=80%}
Stores by region, 2026.
:::
```

The text inside is the caption. `src` may be PNG, JPEG or SVG.
SVG files are cleaned before use: scripts, event handlers and outside links
are removed. Paths stay inside the document's folder.

### Tables

A Markdown table can stand alone, or sit inside `::: table` to get a label
and a caption. `::: table {src="results.csv"}` reads the table from a CSV
file instead. Columns of numbers are right-aligned.

### Charts

```markdown
::: chart {#fig:trend type=line data="sales.csv" x=year y=sales,costs y-label="Millions of dollars"}
Sales grew faster than costs.
:::
```

The data come from `data=` (a CSV file) or from one Markdown table inside
the block. The other text inside is the caption.

The web page prints the plotted numbers in a "Data" table under the chart.
Only the columns the chart plots go into it, or into any other output. If
you leave out `x`, the chart takes the first column, and if you leave out
`y`, it takes the columns after that. Name them when a file holds something
private.

| Option | Meaning |
|---|---|
| `type` | `line` (default), `scatter`, `bar`, `dot`, `histogram`, `heatmap` |
| `x`, `y` | the column for the x axis, and one or more columns to plot |
| `series` | a column whose values split long-format data into series |
| `low`, `high` | columns for an interval around each point (always set both) |
| `title`, `x-label`, `y-label`, `unit` | labels |
| `y-min`, `y-max` | fix the axis; a y axis that does not start at zero says so |
| `x-min`, `x-max` | fix the x axis of a line or scatter chart of numbers. Give every frame of an animation the same range and the scale holds still |
| `highlight` | series or categories to draw in color while the rest go gray |
| `horizontal`, `stack` | `true` or `false`: bars sideways, or stacked (vertical bars only) |
| `values` | `true` or `false`: label bars with their values. A label is left off where it does not fit, and stacked bars and bars with intervals are never labeled. Unset, bars are labeled when there are few of them |
| `hline`, `vline` | reference lines, as `"value: label"`, several separated by `;` |
| `height` | `short`, `tall` or `square` |
| `alt` | a text description; one is written for you if you leave it out |

A line joins the rows that have values, in the order they appear in the
file, and an empty or `NA` cell breaks it. A series with no empty cells is
sorted by x first. A series with empty cells is drawn in file order, and
its values must already run in x order, since sorting would move the gaps.

Use `dot` with `low` and `high` for estimates with intervals. A bar implies
a precise quantity, so do not use bars for estimates.

### Diagrams

A diagram is a list of arrows between quoted labels:

```markdown
::: diagram {#fig:flow direction=right highlight="Posterior"}
"Sessions" -> "Random split"
"Random split" -> "Checkout A"
"Random split" -> "Checkout B"
"Checkout A" -> "Posterior"
"Checkout B" -> "Posterior"
"Posterior" -> "Ship or wait": "P(B > A), lift"
:::
```

| Edge | Drawn as |
|---|---|
| `a -> b` or `a --> b` | arrow |
| `a -.-> b` | dashed arrow |
| `a <-> b` | arrow at both ends |
| `a -- b` | plain line |
| `a <- b` | arrow from b to a |

`: "text"` at the end of a line labels the edge. Give a node a short name
with `p = "Prior"` and use the name afterward. `direction` is `right` or
`down`. `highlight` takes node labels separated by commas.

### Columns

`:::: columns` holds `::: column` blocks. `ratio="2:1"` sets their widths.

### Animation

An animation is a figure with frames. Readers step through it or play it
on the web; the PDF prints every frame, small and labeled; PowerPoint gets
one slide per frame.

```markdown
::::: animation {#fig:belief transition=morph caption="Belief moves as data arrive."}
:::: frame {title="Day 3"}
::: chart {type=line data="day3.csv" x=rate y=A,B}
:::
::::
:::: frame {title="Day 14"}
::: chart {type=line data="day14.csv" x=rate y=A,B}
:::
::::
:::::
```

| Option | Values |
|---|---|
| `transition` | `fade` (default), `none`, `slide`, `highlight`, `morph` |
| `duration` | time of one transition, such as `400ms` or `1s` |
| `hold` | time each frame stays when playing, such as `2s` |
| `autoplay` | `true` or `false` |
| `print` | `all` (default) or `final`, which prints only the last frame |
| `title`, `caption` | text |

With `morph`, chart series, diagram nodes and edges, and keyed math terms
move to their new places. Readers who ask their system for reduced motion
get cuts instead of motion. An animation holds at most 60 frames.

### Reveal and notes (decks)

`::: reveal` content appears on the next step: an arrow key, space or a
swipe in the web deck, a click in PowerPoint. `::: notes` holds speaker
notes, which show in the web deck's notes panel and in PowerPoint's notes.

**Speaker notes travel inside the file.** Anyone you send the web page or
the PowerPoint file to can read them. Before you share a deck, put
`notes: false` in its front matter and build again. The notes stay in your
source and are left out of every output, along with any source that only
the notes cite. The PDF never holds notes.
A `::: notes` line in a quote, or indented by four spaces or more, is read
as slide text, and `amatl check` warns about it.

### Appendix

Put appendices inside an `appendix` block at the top level, at the end of
the document: anything after the block is numbered as appendix too. Its
top-level headings are lettered A, B and so on. With `numbering: section`,
figures, tables and equations inside take the letter (Figure A.1);
otherwise they continue the document's count. Refer to an appendix heading
with an `app:` label.

```markdown
:::: appendix
# Methods {#app:methods}

## Simulated demand
::::
```

### Bibliography and page break

`::: bibliography` places the reference list. `::: break` starts a new page
in the PDF and does nothing elsewhere.

## Decks

In a deck, a line of `---` starts a new slide. The first `#` heading on a
slide is its title. Choose a layout on that heading:

```markdown
# Next steps {layout=section}
```

| Layout | Use |
|---|---|
| `content` | the default: title and body |
| `statement` | one large sentence |
| `section` | a divider in the ink color |
| `figure` | a small title and a large chart or diagram |
| `title` | a title slide made by hand |

A slide whose content does not fit gets a warning that names the slide. The
compiler shrinks charts to make room for text before it gives up.

## Diagnostics

Every problem has a code, a place and usually a fix:

```text
error[N112]: block `warning` is never closed
  --> paper.md:12:1
   |
12 | ::: warning
   | ^^^^^^^^^^^
   |
   = end it with a line of exactly 3 colons.
```

`amatl check` makes every default output in memory and writes none of them,
so it reports the same problems a build would, including slides that
overflow and things PowerPoint cannot hold. It exits with 1 when there are
errors. With `--strict`, `check` and `build` both treat warnings as errors,
and a document that passes one passes the other. A build with `--to` makes
only the formats you name, so it can report less.
