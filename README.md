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

Amatl is one program with its fonts and its PDF engine inside. It needs
nothing else.

On macOS or Linux, run:

```sh
curl -fsSL https://github.com/tbosier/amatl/releases/latest/download/install.sh | sh
```

The script downloads the build for your computer from the
[latest release](https://github.com/tbosier/amatl/releases/latest) over
HTTPS, checks it against the release's SHA-256 checksums, and puts `amatl`
in `~/.local/bin`. The checksum catches a broken or cut-off download; it
comes from the same release, so it cannot vouch for the release itself. It does not use
`sudo` and does not edit your shell profile. If `~/.local/bin` is not on
your `PATH`, it prints the line to add. To install somewhere else, set
`AMATL_INSTALL_DIR`; to pick a release, set `AMATL_VERSION=v0.2.0`.
The script needs `curl`. It will not download from GitHub with `wget`,
which cannot refuse a redirect to plain HTTP.

To install by hand, download the archive for your system from the
[releases page](https://github.com/tbosier/amatl/releases), with
`SHA256SUMS`:

| System | Archive |
|---|---|
| macOS, Apple silicon | `amatl-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `amatl-x86_64-apple-darwin.tar.gz` |
| Linux, x86-64 | `amatl-x86_64-unknown-linux-musl.tar.gz` |
| Linux, ARM64 | `amatl-aarch64-unknown-linux-musl.tar.gz` |
| Windows, x86-64 | `amatl-x86_64-pc-windows-msvc.zip` |

The Linux builds are static: they do not use the system's C library, so
they do not depend on which distribution you run. On macOS, with the Apple
silicon archive (on Linux, use `sha256sum -c` in place of
`shasum -a 256 -c`, and the archive name for your system):

```sh
f=amatl-aarch64-apple-darwin
grep " $f.tar.gz\$" SHA256SUMS | shasum -a 256 -c &&
  tar -xzf $f.tar.gz &&
  mkdir -p ~/.local/bin &&
  mv $f/amatl ~/.local/bin/
```

The `&&` stops the install if the checksum does not match.

On macOS, a file downloaded in a web browser is quarantined, and the system
refuses to run a program that is not from the App Store or an identified
developer. `curl -LO` does not set the flag, so download with it, or
clear the flag once with `xattr -d com.apple.quarantine ~/.local/bin/amatl`.

On Windows, in PowerShell:

```powershell
$v = "v0.2.0"
$base = "https://github.com/tbosier/amatl/releases/download/$v"
Invoke-WebRequest "$base/amatl-x86_64-pc-windows-msvc.zip" -OutFile amatl.zip
Invoke-WebRequest "$base/SHA256SUMS" -OutFile SHA256SUMS
(Get-FileHash amatl.zip -Algorithm SHA256).Hash.ToLower()
Select-String "amatl-x86_64-pc-windows-msvc.zip" SHA256SUMS
```

The two hashes must match. Then unzip it into a folder of your choice and
add that folder to your `PATH`:

```powershell
$dir = "$env:LOCALAPPDATA\Programs\amatl"
Expand-Archive amatl.zip -DestinationPath $env:TEMP\amatl -Force
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item $env:TEMP\amatl\amatl-x86_64-pc-windows-msvc\amatl.exe $dir
[Environment]::SetEnvironmentVariable("Path", "$([Environment]::GetEnvironmentVariable('Path', 'User'));$dir", "User")
```

Open a new terminal for the `PATH` change to apply.

With a recent stable Rust, you can build it yourself instead:

```sh
cargo install --locked --git https://github.com/tbosier/amatl --tag v0.2.0 amatl
```

`amatl --version` prints the version you have.

## Start

```sh
amatl init --kind explainer my-first   # a short web page with two animations
amatl build my-first/explainer.md --open
```

`--open` builds the PDF and the web page, then hands the page to your
system's opener (`open` on macOS, `xdg-open` on Linux, Explorer on
Windows), which shows it in your default browser. The chart and the
equation play through their frames when they come into view. Edit
the numbers in the tables in `explainer.md` and build again.

The other starters are `paper`, `report`, `notes` and `deck`:

```sh
amatl init --kind paper my-paper     # or report, notes, deck, explainer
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

Version 0.2. The PDF and web outputs have been checked page by page on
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
