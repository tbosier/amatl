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
| `macros` | your own math commands (see [Your own notation](#your-own-notation)) | none |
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

Links keep `http`, `https`, `mailto`, `doi` and relative targets. Any other
target is removed with warning N164, and its text stays. So is a target
with a backslash or one that starts with `//`, which a page opened as a file
would follow to another machine.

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
`\mathcal` and `\mathrm`. An unknown command is an error that names it. A `%`
starts a comment that runs to the end of the line, as in TeX, except inside
`\text{...}`, where it is a percent sign.

The symbols are the ones in the standard LaTeX and amssymb tables: order and
set relations with their negated forms, turnstiles from `\vdash` to
`\nVDash`, arrows, `\Box` and `\Diamond`, `\ltimes` and `\rtimes`, corners
such as `\ulcorner`, and so on. `\not` before a relation gives its
crossed-out form when Unicode has one. `\mathrel{...}` and `\mathbin{...}`
space a sign of your own as a relation or an operator, and `\mathop{...}`
sets limits under a word, as in lim.

- Names that differ from another sign only in size or weight, such as
  `\shortmid` and `\thicksim`, print that other sign.
- Some amssymb signs have no Unicode character or no glyph in the math font,
  such as `\nleqslant` and `\varsubsetneq`. Each is an error that says what to
  write instead.

`\xrightarrow[under]{over}` draws an arrow as long as its labels. So do
`\xleftarrow`, `\xleftrightarrow`, `\xRightarrow`, `\xLeftarrow`,
`\xLeftrightarrow`, `\xhookrightarrow`, `\xhookleftarrow` and `\xmapsto`.

`\key{name}{...}` gives part of a formula an identity that animation frames
share, so the part moves instead of fading (see Animation).

### Commutative diagrams

A `tikzcd` environment draws a commutative diagram. It takes a subset of the
LaTeX package tikz-cd, and it must be the whole display formula:

```markdown
$$
\begin{tikzcd}
A \arrow[r, "f"] \arrow[d, "g"'] & B \arrow[d, "h"] \\
C \arrow[r, "k"', dashed]        & D
\end{tikzcd}
$$ {#eq:square}
```

Cells are separated by `&` and rows by `\\`. A cell holds any math listed
above, or nothing. `\\[1em]` adds space below a row. Your own commands from
`macros:` work in cells, labels and options.

Write arrows in the cell where they start. The letters `r`, `l`, `u` and `d`
say where the arrow goes: `\arrow[drr]` ends one row down and two columns to
the right. `\ar[...]` is the same command, and `\rar`, `\dar`, `\drar` and
so on carry the direction in their name, with options if you need them:
`\rar["f"]`. You can also give the ends as `from=1-1, to=2-3`, a row and a
column counted from 1.

| Arrow option | Meaning |
|---|---|
| `"f"` | a label on the left of the arrow as it travels. Put braces around a label with quotes in it. An arrow can have several labels |
| `"f"'`, `swap` | the label goes on the other side |
| `"f" description` | the label sits on the arrow, which opens to make room |
| `"f" near start`, `near end`, `very near start`, `very near end`, `at start`, `at end`, `midway`, `pos=0.3` | where the label goes along the arrow. After a label these apply to that label, and on their own they apply to all labels of the arrow |
| `dashed`, `dotted` | line style |
| `hook`, `hook'`, `tail`, `mapsto` | how the arrow starts |
| `two heads`, `no head` | how it ends |
| `dash` | a line with no tips |
| `equal`, `Rightarrow`, `Leftarrow`, `Leftrightarrow` | a double line, with no tip or with tips |
| `leftarrow`, `leftrightarrow` | a single line with the tip at the start or at both ends |
| `bend left`, `bend right`, `bend left=45` | a curve, in degrees up to 90 (30 if you give no number) |
| `shift left`, `shift right`, `shift left=2` | move the arrow sideways, for parallel pairs |
| `loop above`, `loop below`, `loop left`, `loop right` | an arrow from an object to itself. `loop` means `loop above` |
| `crossing over` | open a gap in arrows written earlier where this one crosses them |
| `phantom` | draw no arrow, only its labels, centered on the path and at the size of the objects |
| `draw=none` | draw no arrow, and leave its labels beside the path |

The tikz-cd names `hookrightarrow`, `twoheadrightarrow`, `rightarrowtail`,
`maps to` and `equals` work too. Any other option is an error
that names it. The old form with braces, `\arrow{r}{f}`, is also an error.

For a pullback corner, write
`\arrow[dr, phantom, "\lrcorner", very near start]`. The corners `\ulcorner`,
`\urcorner` and `\llcorner` work the same way.

After `\begin{tikzcd}`, `[column sep=large, row sep=small]` sets the
distances, and `sep` sets both. The names are `tiny`, `small`, `scriptsize`,
`normal`, `large` and `huge`, or give a length such as `3em`. Where a label
would hit another arrow or another arrow's label, the gap grows to fit it.
Two labels of the same arrow can still overlap if you put them in the same
place. Where no gap can help, as with a label between two parallel arrows,
the label stays where you put it and the PDF build warns with N303. Put the
label on the outer side of its arrow with a `'`, as in `"g"'`. Only the PDF
writer looks for this, so `amatl check` and a build that makes the PDF
report it, and a build with `--to html` or `--to pptx` does not. A diagram
the PDF leaves out, such as one in a frame that `print=final` skips, is not
checked, though the web page and PowerPoint still draw it.

Objects and arrows that appear in two frames of an animation move between
them with `transition=morph`. An arrow that changes direction turns as it
moves. An arrow that changes kind, such as a straight one that becomes
curved, fades in instead. An object written twice, such as two cells
holding $A$, is matched in reading order. A diagram has at most 30 rows, 30 columns and
200 arrows.

The compiler writes a description for screen readers, such as "f from A to B;
k (dashed) from C to D".

### Inference rules

`\inferrule[label]{premises}{conclusion}` draws a rule, with the command
name from the mathpartir package. Put `\\` between premises. A premise can be
another rule, which makes a proof tree:

```markdown
$$
\inferrule[\to I]{
  \inferrule[\land I]{
    \inferrule[\land E]{p \land q}{q} \\ r
  }{q \land r}
}{p \land q \to q \land r}
$$
```

The label is optional and goes to the right of the line. A plain word is set
as text, and a label with a command in it is read as math. For a label on
the left, write `\inferrule*[left=Cut]{...}{...}`. Leave the premises empty
for an axiom: `\inferrule[Ax]{ }{A \vdash A}`.

### Your own notation

Define math commands under `macros:` in the front matter, one to a line:

```yaml
macros:
  \N: \mathbb{N}
  \cl: \operatorname{cl}
  \set: '\{ #1 \}'
  \pair: '\langle #1, #2 \rangle'
```

Then `$\cl U \subseteq \set{x \mid x \in \N}$` works wherever math does:
text, equations, headings, captions, theorem titles and tables.

`#1` to `#9` stand for arguments, and the highest one says how many the
command takes. A lower one may go unused, so `\second: '#2'` takes two and
keeps the second. Put any definition with an argument in single quotes, because
YAML reads a space and then `#` as a comment. A definition that starts with
`{`, `[` or `|` needs them too. Inside single quotes everything is literal,
except that a quote mark is written twice: `'#1'''` is f prime. Avoid double
quotes, where `"\theta"` means a tab and then "heta". Amatl reports an error
when YAML would change a definition.

You can also paste definitions from a LaTeX preamble, after a `|`:

```yaml
macros: |
  % notation
  \newcommand{\N}{\mathbb{N}}
  \newcommand{\norm}[2][2]{\| #2 \|_{#1}}
  \DeclareMathOperator{\cl}{cl}
  \renewcommand{\phi}{\varphi}
```

This form takes `\newcommand`, `\renewcommand`, `\providecommand`,
`\DeclareMathOperator`, and `\def` with plain arguments. Anything else there
is an error.

- Names are letters only, as in TeX, and a space after a command is dropped,
  so `\cl U` and `x_\N` work.
- Where TeX wants one symbol, a macro counts as one. If `\kk` is `k+1`, then
  `2^\kk` raises all of it.
- Defining a name that Amatl already knows is an error. To replace a command
  on purpose, use `\renewcommand`.
- Inside a diagram, `\arrow`, `\ar` and the short forms such as `\rar`
  always draw arrows, as in LaTeX. A macro with one of those names applies
  outside diagrams and in quoted arrow labels.
- A macro that uses itself is an error. So is a formula that expands past
  16 KB, or a document whose macros put more than 4 MB through expansion.
- An error inside a macro points at the place where you used it and names
  the macro.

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

Blocks, lists, quotes, emphasis and links together nest at most 24 deep.
`columns` with its `column` counts as one level, and so does `animation`
with its `frame`. Anything deeper is an error (N113) and is left out.

Options go in braces after the name. Values with spaces need quotes. Inside
them write `\"` for a quote mark. Every other backslash stays as written,
so TeX reads the same as anywhere else: `title="The set $\N$"` works, and
`\\` is a row break, as in `$\inferrule{A \\ B}{C}$`. An option a block
does not take is an error that lists the ones it does.

Older documents doubled every backslash in quotes, as in `$\\alpha$`. In a
title or caption that is now a row break followed by the word, so
`amatl check` warns (N127) when `\\` comes right before a letter, `%`, a
spacing command such as `\\!` or `\\,`, or one of `{`, `}` and `|`, outside a
code span. Write
`\!`, `\,` and `\{` with one backslash.

The `title` of a theorem or a callout and every `caption` may hold math and
emphasis. Other text options, such as a chart's `title`, `frame-title` and `y-label`, are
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
are removed. An SVG that draws more than 200,000 shapes, counting each
copy a `<use>` makes, or whose `<use>` refers to itself, is refused (N130). PNG and JPEG files lose the text, dates, comments and camera
and place data (EXIF, XMP, IPTC) they carry, in every output; the color
profile and the way a photo is turned stay. Paths follow the rules in
[Files](#files).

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
`y`, it takes the columns after x, never one before it. With `series` or
`low` and `high` it takes only the first of them. Before 0.2.0 a column
before x could be plotted, so when one is left out this way `amatl check`
warns with N167 and names it. Name both axes when a file holds something
private.

| Option | Meaning |
|---|---|
| `type` | `line` (default), `scatter`, `bar`, `dot`, `histogram`, `heatmap` |
| `x`, `y` | the column for the x axis, and one or more columns to plot |
| `series` | a column whose values split long-format data into series |
| `low`, `high` | columns for an interval around each point (always set both) |
| `title`, `x-label`, `y-label`, `unit` | labels |
| `y-min`, `y-max` | fix the axis, or the color range of a heatmap; a y axis that does not start at zero says so |
| `x-min`, `x-max` | fix the x axis of a line or scatter chart of numbers. Give every frame of an animation the same range and the scale holds still |
| `highlight` | series or categories to draw in color while the rest go gray. With a category named, every series keeps its own color, the one in the legend. Categories work in bar and dot charts; naming one in another chart is warning N147 |
| `horizontal`, `stack` | `true` or `false`: bars sideways, or stacked (vertical bars only) |
| `values` | `true` or `false`: label bars with their values. A label is left off where it does not fit, and stacked bars and bars with intervals are never labeled. Unset, bars are labeled when there are few of them |
| `hline`, `vline` | reference lines, as `"value: label"`, several separated by `;` |
| `height` | `short`, `tall` or `square` |
| `alt` | a text description; one is written for you if you leave it out |
| `frame`, `id`, `frame-title` | turn one table into an animated chart (see [An animated chart from one table](#an-animated-chart-from-one-table)) |

A line joins the rows that have values, in the order they appear in the
file, and an empty or `NA` cell breaks it. A category that has no row for a
series, or no row in one frame of an animation, does not break it. On an
axis of categories, an empty cell breaks the line between the two values it
lies between, on the axis or in the file. A series
with no empty cells is sorted by x first. A series with empty cells is
drawn in file order, and its values must already run in x order, since
sorting would move the gaps. A point with no neighbor on its line gets a
dot, and its interval a band as wide as the dot.

Values, and the numbers in `y-min`, `y-max`, `x-min`, `x-max` and `hline`,
must lie between -1e300 and 1e300. This holds for the columns the chart
plots, including an x or y it picked for you, and not for the others. A larger one is error N146, since the
axis could not measure the distance between two values. Divide the column
by a power of ten and name the scale with `unit=`. Tick labels on an axis
whose steps are 1e15 or more, or below 1e-12, are written as powers of ten,
such as 2.5×10^299.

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
A column takes no options and no label (N116).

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
| `autoplay` | `true` or `false`; any other value is an error (N155) |
| `print` | `all` (default) or `final`, which prints only the last frame |
| `title`, `caption` | text |

With `morph`, chart marks, diagram nodes and edges, and keyed math terms
move to their new places. A chart line changes shape point by point, and
marks that appear or disappear fade. Readers who ask their system for
reduced motion get cuts instead of motion. An animation holds at most 60
frames.

A link to a label inside a frame opens the web page at that frame. With
`print=final`, the earlier frames are not in the PDF, so a link to a label
in one of them goes to the animation, which shows its last frame. `amatl
check` warns about such a link with N157; move the label to the last frame
or use `print=all`.

#### An animated chart from one table

When every frame is the same chart with different rows, you need only one
chart and one table. Add `frame=` with the name of the column that says
which frame each row belongs to. This example is complete:

```markdown
::: chart {#fig:shops type=scatter x=visits y=sales series=city frame=year id=shop transition=morph duration=1s}
| year | shop | city   | visits | sales |
|------|------|--------|--------|-------|
| 2024 | s1   | Boston | 120    | 14    |
| 2024 | s2   | Boston | 200    | 30    |
| 2024 | s3   | Denver | 90     | 22    |
| 2025 | s1   | Boston | 180    | 25    |
| 2025 | s2   | Boston | 210    | 41    |
| 2025 | s3   | Denver | 160    | 28    |
| 2026 | s1   | Boston | 260    | 38    |
| 2026 | s3   | Denver | 240    | 35    |
| 2026 | s4   | Denver | 110    | 12    |

Shop s2 closed in 2026 and s4 opened.
:::
```

A CSV file works the same way, with `data="shops.csv"`. The result is an
ordinary animation with one figure number, one caption and one label. It
prints, plays and turns into slides like any other, and it takes the same
`transition`, `duration`, `hold`, `autoplay` and `print` options.

| Option | Meaning |
|---|---|
| `frame` | the column that splits the rows into frames. Every row needs a value |
| `id` | the column that says which point is which, for line and scatter charts |
| `frame-title` | a column of titles, or a pattern such as `"Day {}"`. Unset, the title is the value in the `frame` column |

Frames with numbers or dates (`2026-03` or `2026-03-31`) play from lowest to
highest. Any other values play in the order they first appear in the table.
To play numbers in another order, write them as text, such as `T = 10`.

All frames share their scales, categories, colors and legend, computed from
the whole table, so nothing but the data moves. A series that is missing
from a frame keeps its color and its place in the legend. `y-min`, `y-max`,
`x-min` and `x-max` set the shared range (for a heatmap, `y-min` and `y-max`
set the range of its colors). If you want frames with different
scales, write an `animation` block with one chart per frame.

With `transition=morph`, points with the same `id` move from frame to frame,
whatever order the rows are in. Between frames, a line is matched point by
point only while its points keep their order along the x axis. An id may appear once per series in a frame.
In a scatter plot where each id appears once per frame, a point can also
change series, and it moves and changes color. Without `id`, a line matches
its points by their x values, and a scatter plot matches them by their order
within the series. If a series has more rows in one frame than in another,
that order cannot say which point is which, and you get a warning. Bars, dots, histograms and
heatmaps match their marks by category and series and do not take an `id`.

On the web page, the Data table under each frame lists that frame's rows,
with the plotted columns only. The values in the `id` column are not written
to any output, unless you also plot that column or use it for the frames or
their titles.

### Reveal and notes (decks)

`::: reveal` content appears on the next step: an arrow key, space or a
swipe in the web deck, a click in PowerPoint. In the web deck the arrow
keys also step the animations on a slide, in reading order: the
animations in view step together, frame by frame, before the next reveal
appears, and an animation inside a reveal plays after the reveal appears.
A shorter animation stays on its last frame while a longer one goes on,
as in PowerPoint. An animation inside a frame of another plays when that
frame shows, before the outer one moves on. A link to a label opens its
slide at the step where the label appears, with the frames and reveals
after it still to come. `::: notes` holds speaker
notes, which show in the web deck's notes panel and in PowerPoint's notes.

**Speaker notes travel inside the file.** Anyone you send the web page or
the PowerPoint file to can read them. Before you share a deck, put
`notes: false` in its front matter and build again. The notes stay in your
source and are left out of every output, along with any source that only
the notes cite. The PDF never holds notes. With notes on, a source that only
the notes cite is still left off the References slide: the notes show the
citation as plain text, without a link, and numbered citations in the notes come after the ones on the
slides.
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

In a deck, a line of `---` starts a new slide, even right after a line of
text (where Markdown would make that text a heading). At the margin and
outside a block, it is never a rule or a heading underline. Right after a
line of text it warns with N168, since before 0.2.0 it made a heading. The first `#` heading on a slide is
its title. Choose a layout on that heading:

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

## Files

A document reads files through `src=`, `data=`, image links and
`bibliography:`. Every path is relative to the document and stays inside
its folder, which is the project folder. These are refused, and nothing is
read:

- a URL, an absolute path, a drive letter, a backslash or `..` (N130);
- any part of the path that starts with a dot, such as `.env`,
  `.ssh/id_ed25519` or `data/.cache/a.csv`, and a link that leads to one
  (N165). Hidden files often hold keys and settings;
- every file, when the document sits in your home folder, in `/`, or in a
  folder above your home folder, such as `/Users` (N166). Such a project
  would hold your whole home folder. Move the document and its files into a
  folder of their own.

When a document has no errors, `amatl check` and `amatl build` print a
line that lists the files it read, so you can see what went into the
outputs.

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

These codes are refusals and warnings that are easy to meet when you move
an older document over. Each one is described with the feature it belongs
to.

| Code | Means |
|---|---|
| N113 | blocks, lists, quotes, emphasis and links nest more than 24 deep |
| N116 | an option a block does not take, a column's options included |
| N127 | a doubled backslash in quotes, such as `\\alpha` or `\\!` |
| N146 | a number too large for an axis |
| N147 | `highlight` names a category on a chart that cannot show it |
| N155 | a bad `duration`, `hold`, `print` or `autoplay` |
| N157 | a link to a label in a frame that `print=final` leaves out |
| N164 | a link target that is removed, such as `javascript:` or `\\host` |
| N165 | a path that names a hidden file or folder |
| N166 | a document in your home folder or above it, which reads no files |
| N167 | a chart without `y` that leaves out a column before x |
| N168 | a `---` right after text in a deck, which starts a slide |
| N303 | a diagram label that stays on another arrow |
