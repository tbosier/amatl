//! Paged output through an embedded Typst compiler.
//!
//! The document is written out as Typst source in which every piece of author
//! text is escaped, then compiled in a closed world: bundled fonts only, no
//! packages, no file system, no clock. The same input gives the same PDF.

use amatl_core::diag::Diagnostic;
use amatl_core::fonts::FONTS;
use amatl_core::ir::*;
use amatl_core::math::typst as tmath;
use amatl_core::meta::{Kind, Page};
use amatl_core::theme::{self, Face, Palette, Rgb, Theme};
use std::collections::HashMap;
use std::fmt::Write as _;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Label, Smart};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::introspection::Introspector;
use typst::{Library, LibraryExt, World, WorldExt};
use typst_layout::PagedDocument;

/// A compiled document with its pages, for PDF export and previews.
pub struct Paged {
    pub doc: PagedDocument,
    pub warnings: Vec<Diagnostic>,
}

/// Compile to pages. Errors here are bugs in Amatl, not in the author's
/// document, and carry the generated source position for reporting.
pub fn paged(doc: &Document) -> Result<Paged, String> {
    let (src, files, slides, drawn) = source(doc);
    if std::env::var_os("AMATL_DEBUG_TYPST").is_some() {
        let _ = std::fs::write("amatl-debug.typ", &src);
    }
    let world = Closed::new(src, files);
    let out = typst::compile::<PagedDocument>(&world);
    let typst_warnings: Vec<String> = out.warnings.iter().map(|w| w.message.to_string()).collect();
    let pd = out.output.map_err(|errs| {
        let mut m = String::from("the PDF writer failed (this is a bug in Amatl, please report it):");
        for e in errs.iter().take(5) {
            let at = world.range(e.span).map(|r| {
                let line = world.text[..r.start].matches('\n').count() + 1;
                format!(" at generated line {line}")
            });
            let _ = write!(m, "\n  {}{}", e.message, at.unwrap_or_default());
        }
        m
    })?;
    let mut warnings = drawn;
    // The PDF engine's own warnings (a missing glyph, say) are passed on.
    for m in typst_warnings.into_iter().collect::<std::collections::BTreeSet<_>>() {
        warnings.push(Diagnostic::warning("N405", format!("the PDF writer warns: {m}")));
    }
    // A slide whose content runs onto a second page has overflowed.
    if slides > 0 {
        let intro = pd.introspector();
        let mut starts = vec![];
        for k in 1..=slides {
            let page = intro
                .query_label(Label::new(typst::utils::PicoStr::intern(&format!("amatl-s{k}"))).unwrap())
                .ok()
                .and_then(|c| c.location())
                .and_then(|loc| intro.position(loc))
                .map(|p| p.page.get());
            starts.push(page);
        }
        starts.push(Some(pd.pages().len() + 1));
        for k in 0..slides {
            if let (Some(a), Some(b)) = (starts[k], starts[k + 1]) {
                if b > a + 1 {
                    warnings.push(
                        Diagnostic::warning("N401", format!("slide {} does not fit on one slide in the PDF", k + doc.meta.first_slide_number()))
                            .help("split it at a --- line, or move detail into the notes"),
                    );
                }
            }
        }
    }
    Ok(Paged { doc: pd, warnings })
}

pub fn pdf(doc: &Document) -> Result<(Vec<u8>, Vec<Diagnostic>), String> {
    let p = paged(doc)?;
    let opts = typst_pdf::PdfOptions {
        ident: Smart::Custom(format!("amatl:{}", doc.meta.title)),
        creator: Smart::Custom(Some(format!("Amatl {}", env!("CARGO_PKG_VERSION")))),
        timestamp: None,
        ..Default::default()
    };
    let bytes = typst_pdf::pdf(&p.doc, &opts).map_err(|e| format!("PDF export failed: {}", e.first().map(|x| x.message.as_str()).unwrap_or("")))?;
    Ok((bytes, p.warnings))
}

/// PNG of one page, for previews and visual tests.
pub fn png(p: &Paged, page: usize, scale: f32) -> Option<Vec<u8>> {
    let pg = p.doc.pages().get(page)?;
    let px = typst_render::render(pg, &typst_render::RenderOptions { pixel_per_pt: typst::utils::Scalar::new(scale as f64), ..Default::default() });
    px.encode_png().ok()
}

/// Compile a small piece of Typst on a page that fits it, and return a PNG
/// with the page size in points. PowerPoint uses these as picture fallbacks
/// for equations and SVG images, and the size drives slide layout.
pub(crate) fn snippet(body: &str, files: Vec<(String, Vec<u8>)>, scale: f32) -> Result<(Vec<u8>, f64, f64), String> {
    let src = format!("#set page(width: auto, height: auto, margin: 0pt, fill: none)\n{body}");
    let world = Closed::new(src, files);
    let pd = typst::compile::<PagedDocument>(&world)
        .output
        .map_err(|e| format!("could not draw a picture fallback: {}", e.first().map(|x| x.message.as_str()).unwrap_or("")))?;
    let pg = pd.pages().first().ok_or("could not draw a picture fallback: empty page")?;
    let size = pg.frame.size();
    let px = typst_render::render(pg, &typst_render::RenderOptions { pixel_per_pt: typst::utils::Scalar::new(scale as f64), ..Default::default() });
    let png = px.encode_png().map_err(|e| format!("could not encode a picture fallback: {e}"))?;
    Ok((png, size.x.to_pt(), size.y.to_pt()))
}

/// Sizes of formulas in em, as the bundled math font sets them. Each one is
/// set twice on pages that fit it: alone, for its size, and after a period,
/// whose position gives the baseline.
pub(crate) fn measure(formulas: &[&str]) -> Vec<amatl_core::math::cdraw::Size> {
    use amatl_core::math::cdraw::Size;
    const EM: f64 = 100.0;
    let mut src = format!("#set page(width: auto, height: auto, margin: 0pt, fill: none)\n#set text(font: (\"XCharter\", \"XCharter Math\"), size: {EM}pt)\n#show math.equation: set text(font: \"XCharter Math\")\n");
    for (i, f) in formulas.iter().enumerate() {
        let brk = if i > 0 { "#pagebreak()\n" } else { "" };
        let _ = writeln!(src, "{brk}{f}\n#pagebreak()\n$ \".\" {}", f.trim_start_matches("$ "));
    }
    let world = Closed::new(src, vec![]);
    let pages = typst::compile::<PagedDocument>(&world).output.ok().filter(|d| d.pages().len() == formulas.len() * 2);
    let Some(pages) = pages else {
        // Not expected. A guess keeps the diagram readable.
        return formulas.iter().map(|f| Size { w: f.len() as f64 * 0.2, up: 0.7, down: 0.2 }).collect();
    };
    pages
        .pages()
        .chunks(2)
        .map(|p| {
            let (a, b) = (p[0].frame.size(), p[1].frame.size());
            let base = first_baseline(&p[1].frame, 0.0).unwrap_or(b.y.to_pt());
            let down = b.y.to_pt() - base;
            // As in a TeX box, ink that floats above the baseline still
            // counts down to it.
            Size { w: a.x.to_pt() / EM, up: (a.y.to_pt() - down).max(0.0) / EM, down: down.max(0.0) / EM }
        })
        .collect()
}

/// Baseline of the first text in a frame, from its top, in points.
fn first_baseline(f: &typst::layout::Frame, y: f64) -> Option<f64> {
    f.items().find_map(|(p, it)| match it {
        typst::layout::FrameItem::Text(_) => Some(y + p.y.to_pt()),
        typst::layout::FrameItem::Group(g) => first_baseline(&g.frame, y + p.y.to_pt()),
        _ => None,
    })
}

/// Display math as a transparent PNG, with its size in points.
pub(crate) fn math_png(m: &amatl_core::math::Math, size: f64, color: Rgb) -> Result<(Vec<u8>, f64, f64), String> {
    let body = format!(
        "#set text(font: (\"XCharter\", \"XCharter Math\"), size: {size:.2}pt, fill: {})\n#show math.equation: set text(font: \"XCharter Math\")\n$ {} $",
        col(color),
        tmath::write(m).trim()
    );
    snippet(&body, vec![], 4.0)
}

/// An SVG drawn to PNG at a width in points.
pub(crate) fn svg_png(svg: &[u8], width: f64) -> Result<(Vec<u8>, f64, f64), String> {
    snippet(&format!("#image(\"/a.svg\", width: {width:.2}pt)"), vec![("/a.svg".into(), svg.to_vec())], 2.0)
}

// --------------------------------------------------------------------- world

struct Closed {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: FileId,
    text: String,
    source: Source,
    files: HashMap<FileId, Bytes>,
}

fn file_id(path: &str) -> FileId {
    RootedPath::new(VirtualRoot::Project, VirtualPath::new(path).expect("valid virtual path")).intern()
}

impl Closed {
    fn new(text: String, files: Vec<(String, Vec<u8>)>) -> Self {
        let fonts: Vec<Font> = FONTS.iter().flat_map(|f| Font::iter(Bytes::new(f.data))).collect();
        let book = FontBook::from_fonts(&fonts);
        let main = file_id("/main.typ");
        let source = Source::new(main, text.clone());
        Closed {
            library: LazyHash::new(Library::builder().build()),
            book: LazyHash::new(book),
            fonts,
            main,
            text,
            source,
            files: files.into_iter().map(|(p, b)| (file_id(&p), Bytes::new(b))).collect(),
        }
    }
}

impl World for Closed {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }
    fn main(&self) -> FileId {
        self.main
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main {
            Ok(self.source.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main {
            return Ok(Bytes::from_string(self.text.clone()));
        }
        self.files.get(&id).cloned().ok_or(FileError::AccessDenied)
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }
    fn today(&self, _: Option<typst::foundations::Duration>) -> Option<Datetime> {
        None
    }
}

// -------------------------------------------------------------------- source

/// Escape author text for Typst markup: every ASCII punctuation character is
/// escaped, so nothing the author writes can become code, a link or markup.
fn esc_text(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        if c.is_ascii_punctuation() {
            o.push('\\');
            o.push(c);
        } else if c == '\n' || c == '\r' || c == '\t' {
            o.push(' ');
        } else if c.is_control() {
        } else {
            o.push(c);
        }
    }
    o
}

/// A Typst string literal that keeps newlines, for code blocks.
fn raw_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o += "\\\"",
            '\\' => o += "\\\\",
            '\n' => o += "\\n",
            '\t' => o += "    ",
            c if c.is_control() => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn col(c: Rgb) -> String {
    format!("rgb(\"{}\")", c.css())
}

fn pt(v: f64) -> String {
    format!("{:.2}pt", v)
}

struct Geo {
    page_w: f64,
    page_h: f64,
    margin: [f64; 4], // left, right, top, bottom
    columns: usize,
    gutter: f64,
}

impl Geo {
    fn text_w(&self) -> f64 {
        self.page_w - self.margin[0] - self.margin[1]
    }
    fn col_w(&self) -> f64 {
        (self.text_w() - self.gutter * (self.columns as f64 - 1.0)) / self.columns as f64
    }
}

struct T<'a> {
    doc: &'a Document,
    pal: Palette,
    theme: Theme,
    deck: bool,
    caps: HashMap<usize, f64>,
    /// Width available to the block being written, in points.
    width: f64,
    /// Body size in points, for chart labels.
    size: f64,
    labels: HashMap<String, usize>,
    files: Vec<(String, Vec<u8>)>,
    warnings: Vec<Diagnostic>,
    fn_done: std::cell::RefCell<std::collections::HashSet<usize>>,
}

/// Returns the source, its files, the number of slides, and warnings.
pub(crate) fn source(doc: &Document) -> (String, Vec<(String, Vec<u8>)>, usize, Vec<Diagnostic>) {
    let theme = theme::get(&doc.meta.theme);
    let pal = theme.palette(&doc.meta.ink);
    let deck = doc.meta.kind == Kind::Deck;
    let caps = if deck { crate::plan::chart_caps(doc, if doc.meta.four_by_three { 720.0 } else { 960.0 }) } else { HashMap::new() };
    let mut t = T { doc, pal, theme, deck, caps, width: 0.0, size: 0.0, labels: HashMap::new(), files: vec![], warnings: vec![], fn_done: Default::default() };
    // Every id gets a short, safe Typst label.
    let mut n = 0;
    let mut add = |id: &str, m: &mut HashMap<String, usize>| {
        if !m.contains_key(id) {
            n += 1;
            m.insert(id.to_string(), n);
        }
    };
    let mut ids = vec![];
    walk(&doc.blocks, &mut |b| ids.extend(b.id.clone()));
    for s in &doc.slides {
        ids.extend(s.id.clone());
        walk(&s.blocks, &mut |b| ids.extend(b.id.clone()));
    }
    for i in ids {
        add(&i, &mut t.labels);
    }
    for b in &doc.bibliography {
        add(&format!("ref-{}", b.key), &mut t.labels);
    }
    // A label in a frame that `print=final` leaves out has no place on paper:
    // links to it go to the animation, which prints its last frame.
    let mut hidden = vec![];
    let mut find = |b: &Block| {
        if let BlockKind::Animation { frames, print: PrintPolicy::Final, .. } = &b.kind {
            for f in &frames[..frames.len().saturating_sub(1)] {
                walk(&f.blocks, &mut |x| hidden.extend(x.id.clone().map(|i| (i, anim_key(b)))));
            }
        }
    };
    walk(&doc.blocks, &mut find);
    for s in &doc.slides {
        walk(&s.blocks, &mut find);
    }
    for (id, key) in hidden {
        let Some(&n) = t.labels.get(&id) else { continue };
        match t.labels.get(&key) {
            Some(&k) => {
                t.labels.insert(id, k);
            }
            None => {
                t.labels.insert(key, n);
            }
        }
    }
    t.icons();
    let (src, slides) = if deck { (t.deck_src(), doc.slides.len()) } else { (t.article_src(), 0) };
    (src, t.files, slides, t.warnings)
}

/// The label that stands for the frames an animation does not print.
fn anim_key(b: &Block) -> String {
    format!("\u{0}anim{}", b.span.start)
}

impl T<'_> {
    fn label(&self, id: &str) -> Option<String> {
        self.labels.get(id).map(|n| format!("<l{n}>"))
    }

    fn icons(&mut self) {
        let p = &self.pal;
        let marks = [
            ("note", p.ink, "<circle cx=\"8\" cy=\"8\" r=\"6.6\" fill=\"none\" stroke=\"C\" stroke-width=\"1.6\"/><rect x=\"7.2\" y=\"7\" width=\"1.6\" height=\"4.6\" fill=\"C\"/><rect x=\"7.2\" y=\"4.2\" width=\"1.6\" height=\"1.7\" fill=\"C\"/>"),
            ("warning", p.warn, "<path d=\"M8 1.6 15 14.2H1Z\" fill=\"none\" stroke=\"C\" stroke-width=\"1.6\" stroke-linejoin=\"round\"/><rect x=\"7.2\" y=\"6\" width=\"1.6\" height=\"4.4\" fill=\"C\"/><rect x=\"7.2\" y=\"11.3\" width=\"1.6\" height=\"1.6\" fill=\"C\"/>"),
            ("insight", p.ink, "<path d=\"M8 1 15 8 8 15 1 8Z\" fill=\"none\" stroke=\"C\" stroke-width=\"1.6\" stroke-linejoin=\"round\"/><path d=\"M8 5 11 8 8 11 5 8Z\" fill=\"C\"/>"),
        ];
        for (name, c, body) in marks {
            let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 16 16\" width=\"16\" height=\"16\">{}</svg>", body.replace("\"C\"", &format!("\"{}\"", c.css())));
            self.files.push((format!("/icons/{name}.svg"), svg.into_bytes()));
        }
    }

    fn fonts(&self) -> (String, String, String, &'static str, &'static str) {
        let serif = "(\"XCharter\", \"XCharter Math\")".to_string();
        let sans = "(\"Archivo\", \"XCharter\", \"XCharter Math\")".to_string();
        let body = if self.theme.body == Face::Serif { serif.clone() } else { sans.clone() };
        let heading = if self.theme.heading == Face::Serif { serif.clone() } else { sans.clone() };
        let (display, dw) = if self.theme.heading == Face::Serif && !self.deck {
            (serif, "\"bold\"")
        } else {
("(\"Archivo\", \"XCharter\", \"XCharter Math\")".to_string(), "\"semibold\"")
        };
        let hw = if self.theme.heading == Face::Serif { "\"bold\"" } else { "\"semibold\"" };
        (body, heading, display, hw, dw)
    }

    fn preamble(&self, o: &mut String) {
        let p = &self.pal;
        let (body, heading, display, hw, dw) = self.fonts();
        let ds = if dw == "\"semibold\"" { "112.5%" } else { "100%" };
        let _ = writeln!(
            o,
            "#let INK = {}\n#let MUTED = {}\n#let LINE = {}\n#let WASH = {}\n#let ACCENT = {}\n#let FILL = {}\n#let ONFILL = {}\n#let WARN = {}\n#let PAPER = {}\n#let BODY = {body}\n#let HEAD = {heading}\n#let DISPLAY = {display}\n#let SANS = (\"Archivo\", \"XCharter\", \"XCharter Math\")\n#let MONO = (\"Chivo Mono\", \"XCharter\")\n#let HW = {hw}\n#let DW = {dw}\n#let DS = {ds}",
            col(p.ink),
            col(p.muted),
            col(p.line),
            col(p.wash),
            col(p.accent),
            col(p.fill),
            col(p.on_fill),
            col(p.warn),
            col(p.paper)
        );
        let m = &self.doc.meta;
        let authors: Vec<String> = m.authors.iter().map(|a| tmath::string(&a.name)).collect();
        let kw: Vec<String> = m.keywords.iter().map(|k| tmath::string(k)).collect();
        let _ = writeln!(
            o,
            "#set document(title: {}, author: ({}), keywords: ({}), date: none)",
            tmath::string(if m.title.is_empty() { "Untitled" } else { &m.title }),
            authors.iter().map(|a| format!("{a},")).collect::<String>(),
            kw.iter().map(|a| format!("{a},")).collect::<String>(),
        );
        let lang: String = m.language.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_lowercase();
        let lang = if lang.len() == 2 || lang.len() == 3 { lang } else { "en".into() };
        let _ = writeln!(o, "#set text(font: BODY, fill: INK, lang: \"{lang}\", hyphenate: auto, number-type: \"lining\")");
        o.push_str(
            "#show math.equation: set text(font: \"XCharter Math\")\n\
             #show raw: set text(font: MONO, size: 0.86em)\n\
             #show link: it => it\n\
             #show list: set par(first-line-indent: 0pt, justify: false)\n\
             #show enum: set par(first-line-indent: 0pt, justify: false)\n\
             #show footnote.entry: set text(size: 0.84em)\n\
             #show footnote.entry: set par(first-line-indent: 0pt, hanging-indent: 0pt)\n\
             #show table: set par(justify: false, first-line-indent: 0pt)\n\
             #show table: set text(font: SANS, size: 0.84em, number-width: \"tabular\")\n",
        );
    }

    // ------------------------------------------------------------ article

    fn geo(&self) -> Geo {
        let (pw, ph) = match self.doc.meta.page {
            Page::A4 => (595.28, 841.89),
            Page::Letter => (612.0, 792.0),
        };
        match self.theme.name {
            "journal" => Geo { page_w: pw, page_h: ph, margin: [50.0, 50.0, 58.0, 62.0], columns: 2, gutter: 17.0 },
            "monograph" => Geo { page_w: pw, page_h: ph, margin: [104.0, 104.0, 82.0, 88.0], columns: 1, gutter: 0.0 },
            _ => Geo { page_w: pw, page_h: ph, margin: [84.0, 84.0, 76.0, 82.0], columns: 1, gutter: 0.0 },
        }
    }

    fn article_src(&mut self) -> String {
        let g = self.geo();
        self.size = self.theme.size;
        self.width = g.col_w();
        let mut o = String::new();
        self.preamble(&mut o);
        let th = &self.theme;
        let indent = th.body == Face::Serif;
        let leading = (th.leading - 0.7).max(0.4);
        let title_short = esc_text(&truncate(&self.doc.meta.title, 70));
        let _ = writeln!(
            o,
            "#set page(width: {}, height: {}, margin: (left: {}, right: {}, top: {}, bottom: {}), fill: {}, numbering: \"1\", footer: context {{ let n = counter(page).get().first(); if n > 1 {{ set text(font: SANS, size: 7.4pt, fill: MUTED, number-width: \"tabular\"); [{title_short}]; h(1fr); str(n) }} }})",
            pt(g.page_w),
            pt(g.page_h),
            pt(g.margin[0]),
            pt(g.margin[1]),
            pt(g.margin[2]),
            pt(g.margin[3]),
            if self.pal.dark { "PAPER" } else { "none" },
        );
        let _ = writeln!(o, "#set text(size: {})", pt(th.size));
        if indent {
            let _ = writeln!(o, "#set par(justify: {}, leading: {leading:.2}em, spacing: {leading:.2}em, first-line-indent: (amount: 1.3em, all: false))", th.justify);
        } else {
            let _ = writeln!(o, "#set par(justify: {}, leading: {leading:.2}em, spacing: 0.95em)", th.justify);
        }
        let hang = th.hang_numbers;
        let _ = writeln!(
            o,
            "#show heading: it => {{\n  let num = if it.numbering != none {{ counter(heading).display(it.numbering) }} else {{ none }}\n  let sz = if it.level == 1 {{ 1.32em }} else if it.level == 2 {{ 1.1em }} else {{ 1em }}\n  let st = if it.level >= 3 and HW == \"bold\" {{ \"italic\" }} else {{ \"normal\" }}\n  block(above: if it.level == 1 {{ 2.1em }} else {{ 1.7em }}, below: 0.9em, sticky: true, {{\n    set text(font: HEAD, weight: if it.level >= 3 and HW == \"bold\" {{ \"regular\" }} else {{ HW }}, size: sz, style: st)\n    set par(justify: false, first-line-indent: 0pt)\n    if num != none {{ {} }}\n    it.body\n  }})\n}}",
            if hang {
                "box(width: 0pt, place(right + bottom, dx: -0.85em, text(fill: MUTED, style: \"normal\", num)))"
            } else {
                "text(fill: MUTED, num); h(0.6em)"
            }
        );
        o.push_str("#show outline.entry: set text(font: SANS, size: 0.92em)\n");
        let m = &self.doc.meta;
        // Title, on a cover page for reports and books.
        if !m.title.is_empty() {
            if m.cover {
                o.push_str("#page(numbering: none, footer: none)[#v(1fr)\n");
                o.push_str(&self.title_block(true, g.margin[1]));
                o.push_str("#v(1.4fr)]\n");
            } else {
                o.push_str(&self.title_block(false, g.margin[1]));
            }
        }
        if m.toc {
            o.push_str("#block(below: 2em)[#text(font: SANS, weight: \"semibold\", size: 0.95em)[Contents]\n#outline(title: none, depth: 2, indent: 1.4em)]\n");
            if m.cover {
                o.push_str("#pagebreak(weak: true)\n");
            }
        }
        if g.columns > 1 {
            let _ = writeln!(o, "#show: rest => columns({}, gutter: {}, rest)", g.columns, pt(g.gutter));
        }
        let blocks = &self.doc.blocks;
        self.blocks(blocks, &mut o);
        o
    }

    fn title_block(&self, cover: bool, right_margin: f64) -> String {
        let m = &self.doc.meta;
        let big = if cover { 30.0 } else if self.theme.columns > 1 { 21.0 } else { 24.0 };
        let mut o = String::from("#block(width: 100%, below: 2.2em)[\n#set par(justify: false, first-line-indent: 0pt, leading: 0.32em)\n");
        let _ = writeln!(o, "#text(font: DISPLAY, weight: DW, stretch: DS, size: {}, tracking: -0.012em, hyphenate: false)[{}]", pt(big), esc_text(&m.title));
        if !m.subtitle.is_empty() {
            let _ = writeln!(o, "#v(0.55em)\n#block(text(font: HEAD, size: {}, fill: MUTED, hyphenate: false)[{}])", pt(big * 0.5), esc_text(&m.subtitle));
        }
        let _ = writeln!(o, "#v(0.9em)\n#block(width: 100% + {}, height: 2.2pt, fill: ACCENT)\n#v(0.55em)", pt(right_margin));
        o.push_str("#set par(leading: 0.5em)\n#text(font: SANS, size: 9.2pt)[");
        for (i, a) in m.authors.iter().enumerate() {
            if i > 0 {
                o.push_str(if i + 1 == m.authors.len() { " and " } else { ", " });
            }
            o.push_str(&esc_text(&a.name));
            if !a.affiliation.is_empty() {
                let _ = write!(o, " #text(fill: MUTED)[\\({}\\)]", esc_text(&a.affiliation));
            }
        }
        o.push_str("]\n");
        if !m.date.is_empty() {
            let _ = writeln!(o, "\\\n#text(font: SANS, size: 9.2pt, fill: MUTED)[{}]", esc_text(&m.date));
        }
        o.push_str("]\n");
        o
    }

    // ------------------------------------------------------------- blocks

    fn blocks(&mut self, bs: &[Block], o: &mut String) {
        for b in bs {
            self.block(b, o);
        }
    }

    fn commutative(&mut self, c: &amatl_core::math::cd::Cd, number: &Option<String>, span: &amatl_core::diag::Span, o: &mut String) {
        let d = crate::cd::drawing(c);
        let scale = if self.deck { crate::cd::slide_scale(&d) } else { 1.0 };
        let room = self.width / self.size;
        let side = if number.is_some() && room > 4.0 * crate::cd::NUMBER { crate::cd::NUMBER } else { 0.0 };
        let k = scale.min((room - side) / d.w.max(0.01));
        if k < 0.5 {
            self.warnings.push(
                Diagnostic::warning("N406", format!("this diagram is too large for its place in the PDF and shrinks to {:.0}% of its size", (k * 100.0).max(1.0)))
                    .at(span.clone())
                    .help("use fewer columns, shorter labels or a smaller column sep, or give it more width"),
            );
        }
        if !d.crossed.is_empty() {
            let name = |&(i, j): &(usize, usize)| match &c.arrows[i].labels[j].body {
                amatl_core::math::cd::LabelBody::Math(m) => format!("`{}`", m.plain()),
                amatl_core::math::cd::LabelBody::Corner(..) => "a corner mark".into(),
            };
            let mut names: Vec<String> = d.crossed.iter().take(3).map(name).collect();
            if d.crossed.len() > 3 {
                names.push(format!("{} more", d.crossed.len() - 3));
            }
            let (what, verb) = if d.crossed.len() == 1 { ("the label", "lies") } else { ("the labels", "lie") };
            self.warnings.push(
                Diagnostic::warning("N303", format!("{what} {} {verb} on another arrow or label, and no gap can grow to clear it", names.join(", ")))
                    .at(span.clone())
                    .help("put the label on the other side of its arrow with a ' after it, as in \"f\"', or move it with near start or near end"),
            );
        }
        let num = number.as_ref().map(|n| esc_text(n));
        o.push_str(&crate::cd::typst(c, &d, scale, num.as_deref()));
    }

    fn anchor(&self, b: &Block, o: &mut String) {
        if let Some(l) = b.id.as_deref().and_then(|i| self.label(i)) {
            let _ = writeln!(o, "#metadata(none) {l}");
        }
    }

    fn caption(&self, word: &str, number: &Option<String>, cap: &[Inline]) -> String {
        if number.is_none() && cap.is_empty() {
            return String::new();
        }
        let mut s = String::from("#block(above: 0.7em, below: 0pt, breakable: false)[#set par(justify: false, first-line-indent: 0pt, leading: 0.5em)\n#text(font: SANS, size: 0.8em, fill: MUTED)[");
        if let Some(n) = number {
            let _ = write!(s, "#text(fill: INK, weight: \"semibold\")[{word} {}.] ", esc_text(n));
        }
        s += &self.inl(cap);
        s += "]]\n";
        s
    }

    fn block(&mut self, b: &Block, o: &mut String) {
        match &b.kind {
            BlockKind::Heading { level, text, number, .. } => {
                self.anchor(b, o);
                let num = match number {
                    Some(n) => format!(", numbering: (..) => {}", tmath::string(n)),
                    None => String::new(),
                };
                let _ = writeln!(o, "#heading(level: {}{num})[{}]", (*level).min(4), self.inl(text));
            }
            BlockKind::Para(v) => {
                let _ = writeln!(o, "{}\n", self.inl(v));
            }
            BlockKind::List { start, items } => {
                let head = match start {
                    Some(s) => format!("#enum(start: {s}, tight: {}", tight(items)),
                    None => format!("#list(tight: {}", tight(items)),
                };
                o.push_str(&head);
                for it in items {
                    let mut inner = String::new();
                    match it.blocks.as_slice() {
                        [Block { kind: BlockKind::Para(v), .. }] => inner = self.inl(v),
                        bs => self.blocks(bs, &mut inner),
                    }
                    let _ = write!(o, ", [{inner}]");
                }
                o.push_str(")\n");
            }
            BlockKind::Quote(v) => {
                o.push_str("#block(inset: (left: 1.2em, y: 0.2em), stroke: (left: 0.6pt + INK), above: 1.2em, below: 1.2em)[#set text(style: \"italic\")\n#set par(first-line-indent: 0pt)\n");
                self.blocks(v, o);
                o.push_str("]\n");
            }
            BlockKind::Code { text, .. } => {
                self.anchor(b, o);
                let _ = writeln!(o, "#block(fill: WASH, inset: (x: 9pt, y: 8pt), radius: 1.5pt, width: 100%, above: 1.1em, below: 1.1em)[#set par(justify: false, first-line-indent: 0pt)\n#raw(block: true, {})]", raw_str(text));
            }
            BlockKind::Math { math, number } => {
                self.anchor(b, o);
                if let Some(c) = math.diagram() {
                    self.commutative(c, number, &b.span, o);
                    return;
                }
                let eq = format!("$ {} $", tmath::write(math));
                match number {
                    Some(n) => {
                        let _ = writeln!(o, "#block(width: 100%, above: 0.9em, below: 0.9em, breakable: false)[#place(right + horizon)[#text(style: \"normal\", weight: \"regular\")[\\({}\\)]]\n#align(center)[{eq}]]", esc_text(n));
                    }
                    None => {
                        let _ = writeln!(o, "{eq}\n");
                    }
                }
            }
            BlockKind::Image { asset, alt, caption, number, width } => {
                self.anchor(b, o);
                let path = self.asset(asset);
                let natural = asset.width * 0.75;
                let w = match width {
                    Some(f) => pt(self.width * f),
                    None => pt(natural.min(self.width)),
                };
                let _ = writeln!(o, "#block(width: 100%, above: 1.4em, below: 1.4em, breakable: false)[#align(center, image({}, width: {w}, alt: {}))\n{}]", tmath::string(&path), tmath::string(alt), self.caption("Figure", number, caption));
            }
            BlockKind::Figure { body, caption, number, .. } => {
                self.anchor(b, o);
                o.push_str("#block(width: 100%, above: 1.4em, below: 1.4em)[");
                self.blocks(body, o);
                o.push_str(&self.caption("Figure", number, caption));
                o.push_str("]\n");
            }
            BlockKind::Table { table, caption, number } => {
                self.anchor(b, o);
                o.push_str("#block(width: 100%, above: 1.4em, below: 1.4em, breakable: true)[");
                if !caption.is_empty() || number.is_some() {
                    // A caption above its table must not be left at the foot of a page.
                    o.push_str(&self.caption("Table", number, caption).replace("above: 0.7em, below: 0pt", "above: 0pt, below: 0.6em, sticky: true"));
                }
                o.push_str(&self.table(table));
                o.push_str("]\n");
            }
            BlockKind::Visual { visual, caption, number } => {
                self.anchor(b, o);
                let w = self.width;
                let (scene, shown) = match (&visual.chart, &visual.diagram) {
                    (Some(c), _) => {
                        // Slide units are 0.75pt in both slide sizes.
                        let h = if self.deck { Some((w * c.spec.aspect).min(self.caps.get(&visual.uid).copied().unwrap_or(330.0) * 0.75)) } else { None };
                        (c.draw(w, h, self.chart_size()), w)
                    }
                    (None, Some(d)) => {
                        let s = d.draw(w, self.chart_size() * 1.08);
                        let sw = s.w.min(w);
                        (s, sw)
                    }
                    _ => return,
                };
                let path = format!("/v/{}.svg", visual.uid);
                let desc = scene.desc.clone();
                self.files.push((path.clone(), scene.svg(&self.pal, false, "").into_bytes()));
                let _ = writeln!(o, "#block(width: 100%, above: 1.4em, below: 1.4em, breakable: false)[#align(center, image({}, width: {}, alt: {}))\n{}]", tmath::string(&path), pt(shown), tmath::string(&desc), self.caption("Figure", number, caption));
            }
            BlockKind::Theorem { kind, title, body, number } => {
                self.anchor(b, o);
                let mut lab = format!("#text(weight: \"bold\", style: \"normal\")[{}", kind.word());
                if let Some(n) = number {
                    let _ = write!(lab, " {}", esc_text(n));
                }
                lab.push(']');
                if *kind == TheoremKind::Proof {
                    lab = "#text(style: \"italic\", weight: \"regular\")[Proof]".into();
                }
                if !title.is_empty() {
                    let _ = write!(lab, " #text(style: \"normal\")[\\({}\\)]", self.inl(title));
                }
                lab += "#text(style: \"normal\")[\\.]";
                let style = if kind.italic_body() { "#set text(style: \"italic\")\n" } else { "" };
                let _ = write!(o, "#block(above: 1.2em, below: 1.2em, width: 100%)[#set par(first-line-indent: (amount: 1.3em, all: false))\n{style}");
                let mut inner = String::new();
                match body.split_first() {
                    Some((Block { kind: BlockKind::Para(v), .. }, rest)) => {
                        let _ = writeln!(inner, "{lab} {}\n", self.inl(v));
                        self.blocks(rest, &mut inner);
                    }
                    _ => {
                        let _ = writeln!(inner, "{lab}\n");
                        self.blocks(body, &mut inner);
                    }
                }
                if *kind == TheoremKind::Proof {
                    let t = inner.trim_end().to_string();
                    inner = format!("{t} #h(1fr)#text(font: \"XCharter Math\", style: \"normal\")[∎]\n");
                }
                o.push_str(&inner);
                o.push_str("]\n");
            }
            BlockKind::Callout { kind, title, body } => {
                self.anchor(b, o);
                let (icon, color) = match kind {
                    CalloutKind::Note => ("note", "INK"),
                    CalloutKind::Warning => ("warning", "WARN"),
                    CalloutKind::Insight => ("insight", "INK"),
                };
                let t = if title.is_empty() { String::new() } else { format!("\\: {}", self.inl(title)) };
                let _ = write!(
                    o,
                    "#block(fill: WASH, inset: (x: 10pt, top: 8pt, bottom: 9pt), radius: 1.5pt, width: 100%, above: 1.3em, below: 1.3em)[#set par(first-line-indent: 0pt, justify: false)\n#block(below: 0.55em, text(font: SANS, weight: \"semibold\", size: 0.86em, fill: {color})[#box(baseline: 14%, image(\"/icons/{icon}.svg\", height: 0.95em)) #h(0.25em) {}{t}])\n",
                    kind.word()
                );
                self.blocks(body, o);
                o.push_str("]\n");
            }
            BlockKind::Abstract(v) => {
                o.push_str("#block(inset: (x: 1.4em), above: 0.4em, below: 2em)[#set text(size: 0.94em)\n#set par(first-line-indent: 0pt)\n#block(below: 0.5em, text(font: SANS, weight: \"semibold\", size: 0.92em)[Abstract])\n");
                self.blocks(v, o);
                o.push_str("]\n");
            }
            BlockKind::Animation { frames, caption, number, print, .. } => {
                self.anchor(b, o);
                if let Some(l) = self.label(&anim_key(b)) {
                    let _ = writeln!(o, "#metadata(none) {l}");
                }
                let n = frames.len();
                let shown: Vec<(usize, &Frame)> = match print {
                    PrintPolicy::Final => vec![(n - 1, &frames[n - 1])],
                    PrintPolicy::All => frames.iter().enumerate().collect(),
                };
                let per = if shown.len() == 1 { 1 } else if self.width < 300.0 { 2 } else { 3.min(shown.len()) };
                let saved = self.width;
                self.width = (saved - 14.0 * (per as f64 - 1.0)) / per as f64 - 2.0;
                let _ = write!(
                    o,
                    "#block(width: 100%, above: 1.4em, below: 1.4em)[#grid(columns: (1fr,) * {per}, column-gutter: 0pt, row-gutter: 12pt, inset: (x, y) => (left: if x > 0 {{ 7pt }} else {{ 0pt }}, right: if x < {} {{ 7pt }} else {{ 0pt }}), stroke: (x, y) => if x > 0 {{ (left: (paint: LINE, thickness: 0.6pt, dash: \"dashed\")) }},",
                    per - 1
                );
                for (k, f) in shown {
                    let ft = if f.title.is_empty() { String::new() } else { format!(" {}", esc_text(&f.title)) };
                    let _ = write!(o, " [#set par(first-line-indent: 0pt, justify: false)\n#block(below: 0.5em, text(font: SANS, size: 0.8em, fill: MUTED)[#text(fill: INK, weight: \"semibold\")[{}\\/{n}]{ft}])\n", k + 1);
                    self.blocks(&f.blocks, o);
                    o.push_str("],");
                }
                o.push_str(")\n");
                self.width = saved;
                let mut cap = caption.clone();
                if *print == PrintPolicy::Final {
                    cap.push(Inline::Text(format!(" (Final step of {n}.)")));
                }
                o.push_str(&self.caption("Figure", number, &cap));
                o.push_str("]\n");
            }
            BlockKind::Reveal(v) => self.blocks(v, o),
            BlockKind::Columns { ratio, cols } => {
                let fr: Vec<String> = ratio.iter().map(|r| format!("{r}fr")).collect();
                let total: f64 = ratio.iter().sum();
                let gap = 16.0;
                let saved = self.width;
                let _ = write!(o, "#grid(columns: ({},), column-gutter: {}", fr.join(", "), pt(gap));
                for (k, c) in cols.iter().enumerate() {
                    self.width = (saved - gap * (cols.len() as f64 - 1.0)) * ratio[k] / total;
                    o.push_str(", [");
                    self.blocks(c, o);
                    o.push(']');
                }
                self.width = saved;
                o.push_str(")\n");
            }
            BlockKind::Notes(_) => {}
            BlockKind::Bibliography => self.bibliography(o),
            BlockKind::AppendixStart => o.push_str("#pagebreak(weak: true)\n"),
            BlockKind::PageBreak => o.push_str("#pagebreak(weak: true)\n"),
            BlockKind::Rule => o.push_str("#line(length: 100%, stroke: 0.5pt + LINE)\n"),
        }
    }

    fn chart_size(&self) -> f64 {
        if self.deck {
            12.75
        } else {
            (self.size * 0.74).max(6.8)
        }
    }

    fn asset(&mut self, a: &Asset) -> String {
        let path = format!("/assets/{}.{}", self.files.len(), a.format.ext());
        self.files.push((path.clone(), a.bytes.to_vec()));
        path
    }

    fn table(&self, t: &amatl_core::data::Table) -> String {
        use amatl_core::data::Align;
        let n = t.head.len().max(t.rows.iter().map(Vec::len).max().unwrap_or(0)).max(1);
        let al: Vec<&str> = (0..n)
            .map(|i| match t.align.get(i) {
                Some(Align::Right) => "right",
                Some(Align::Center) => "center",
                _ => "left",
            })
            .collect();
        let pad = if self.deck { "7 * U" } else { "3.6pt" };
        let mut s = format!(
            "#table(columns: {n}, align: ({},), stroke: none, inset: (x: 0pt, y: {pad}), column-gutter: 1.1em, table.hline(stroke: 0.8pt + INK),",
            al.join(", ")
        );
        if !t.head.is_empty() {
            s += " table.header(";
            for c in &t.head {
                let _ = write!(s, "[#text(weight: \"semibold\")[{}]], ", self.inl(c));
            }
            for _ in t.head.len()..n {
                s += "[], ";
            }
            s += "), table.hline(stroke: 0.5pt + INK),";
        }
        for r in &t.rows {
            for k in 0..n {
                let c = r.get(k).map(|c| self.inl(c)).unwrap_or_default();
                let _ = write!(s, " [{c}],");
            }
        }
        s += " table.hline(stroke: 0.8pt + INK))\n";
        s
    }

    fn bibliography(&self, o: &mut String) {
        let d = self.doc;
        if d.bibliography.is_empty() {
            return;
        }
        if self.deck {
            o.push_str("#set text(size: 0.72em)\n");
        } else {
            o.push_str("#heading(level: 1, outlined: true)[References]\n");
        }
        o.push_str("#block[#set text(size: 0.9em)\n#set par(justify: false, first-line-indent: 0pt)\n");
        if d.numeric_citations {
            o.push_str("#grid(columns: (2.4em, 1fr), row-gutter: 0.75em,");
            for it in &d.bibliography {
                let l = self.label(&format!("ref-{}", it.key)).unwrap_or_default();
                let _ = write!(o, " [#metadata(none) {l}{}], [{}],", self.inl(&it.first_field), self.inl(&it.content));
            }
            o.push_str(")\n");
        } else {
            for it in &d.bibliography {
                let l = self.label(&format!("ref-{}", it.key)).unwrap_or_default();
                let _ = writeln!(o, "#block(below: 0.7em)[#metadata(none) {l}#par(hanging-indent: 1.4em)[{}]]", self.inl(&it.content));
            }
        }
        o.push_str("]\n");
    }

    // ------------------------------------------------------------ inlines

    fn inl(&self, v: &[Inline]) -> String {
        let mut s = String::new();
        for i in v {
            self.inline(i, &mut s);
        }
        s
    }

    fn inline(&self, i: &Inline, s: &mut String) {
        match i {
            Inline::Text(t) => s.push_str(&esc_text(t)),
            Inline::Emph(v) => {
                let _ = write!(s, "#emph[{}]", self.inl(v));
            }
            Inline::Strong(v) => {
                let _ = write!(s, "#strong[{}]", self.inl(v));
            }
            Inline::Strike(v) => {
                let _ = write!(s, "#strike[{}]", self.inl(v));
            }
            Inline::Sup(v) => {
                let _ = write!(s, "#super[{}]", self.inl(v));
            }
            Inline::SmallCaps(v) => {
                let _ = write!(s, "#smallcaps[{}]", self.inl(v));
            }
            Inline::Span(v) => s.push_str(&self.inl(v)),
            Inline::Code(t) => {
                let _ = write!(s, "#raw({})", tmath::string(t));
            }
            Inline::Math(m) => {
                let _ = write!(s, "${}$", tmath::write(m).trim());
            }
            Inline::Link { href, body } => {
                let h = match href.strip_prefix("doi:") {
                    Some(d) => format!("https://doi.org/{d}"),
                    None => href.clone(),
                };
                if h.starts_with('#') {
                    match self.label(&h[1..]) {
                        Some(l) => {
                            let _ = write!(s, "#link({l})[{}]", self.inl(body));
                        }
                        None => s.push_str(&self.inl(body)),
                    }
                } else if h.contains(':') {
                    let _ = write!(s, "#link({})[#text(fill: ACCENT)[{}]]", tmath::string(&h), self.inl(body));
                } else {
                    // Relative links mean nothing on paper.
                    s.push_str(&self.inl(body));
                }
            }
            Inline::Ref { target, text } => match self.label(target) {
                Some(l) => {
                    let _ = write!(s, "#link({l})[{}]", esc_text(text));
                }
                None => s.push_str(&esc_text(text)),
            },
            Inline::Pending { raw, .. } => {
                let _ = write!(s, "{}", esc_text(&format!("[{raw}]")));
            }
            Inline::Cite { keys, body } => match keys.first().and_then(|k| self.label(&format!("ref-{k}"))) {
                Some(l) => {
                    let _ = write!(s, "#link({l})[{}]", self.inl(body));
                }
                None => s.push_str(&self.inl(body)),
            },
            Inline::Footnote { label, number } => {
                if *number == 0 {
                    return;
                }
                let first = !self.fn_seen(*number);
                if first {
                    let mut body = String::new();
                    if let Some(f) = self.doc.footnotes.get(label) {
                        // Footnote bodies cannot contain block-level layout that
                        // needs mutable state, so render paragraphs inline.
                        for (k, b) in f.body.iter().enumerate() {
                            if k > 0 {
                                body += "\n\n";
                            }
                            match &b.kind {
                                BlockKind::Para(v) => body += &self.inl(v),
                                BlockKind::Math { math, .. } => {
                                    let _ = write!(body, "$ {} $", tmath::write(math));
                                }
                                _ => body += &esc_text(&block_text(b)),
                            }
                        }
                    }
                    let _ = write!(s, "#footnote[{body}] <fn{number}>");
                } else {
                    let _ = write!(s, "#footnote(<fn{number}>)");
                }
            }
            Inline::Image { asset, alt } => {
                // Inline images are rare; show the alt text on paper.
                let _ = (asset, alt);
                s.push_str(&esc_text(alt));
            }
            Inline::SoftBreak => s.push(' '),
            Inline::HardBreak => s.push_str("\\\n"),
        }
    }

    fn fn_seen(&self, n: usize) -> bool {
        !self.fn_done.borrow_mut().insert(n)
    }

    // --------------------------------------------------------------- deck

    fn deck_src(&mut self) -> String {
        let (gw, pw) = if self.doc.meta.four_by_three { (720.0, 540.0) } else { (960.0, 720.0) };
        let u = pw / gw; // points per slide unit
        let ph = 540.0 * u;
        self.size = 26.0 * u;
        self.width = (gw - 128.0) * u;
        let mut o = String::new();
        self.preamble(&mut o);
        let m = &self.doc.meta;
        let foot = esc_text(&truncate(&m.title, 80));
        let _ = writeln!(
            o,
            "#let U = {u:.4}pt\n#set page(width: {}, height: {}, margin: (left: 64 * U, right: 64 * U, top: 52 * U, bottom: 58 * U), fill: PAPER)\n#set text(size: 26 * U)\n#set par(justify: false, leading: 0.6em, spacing: 0.75em, first-line-indent: 0pt)\n#show heading: it => block(below: 24 * U, sticky: true, text(font: DISPLAY, weight: DW, stretch: DS, size: 40 * U, tracking: -0.01em, hyphenate: false, it.body))\n#set list(spacing: 0.55em)\n#set enum(spacing: 0.55em)",
            pt(pw),
            pt(ph)
        );
        let footer = |n: usize, on_fill: bool| {
            let c = if on_fill { "ONFILL" } else { "MUTED" };
            format!("footer: [#set text(font: SANS, size: 13 * U, fill: {c}, number-width: \"tabular\"); {foot}#h(1fr){n}], footer-descent: 20 * U")
        };
        let mut n = 0;
        if m.title_slide && !m.title.is_empty() {
            n += 1;
            let _ = write!(o, "#page(fill: FILL, footer: none)[#set text(fill: ONFILL)\n#metadata(none) <amatl-title>\n#v(1fr)\n#block(width: 100%)[#set par(leading: 0.3em)\n#text(font: DISPLAY, weight: DW, stretch: DS, size: 58 * U, tracking: -0.016em, hyphenate: false)[{}]]\n", esc_text(&m.title));
            if !m.subtitle.is_empty() {
                let _ = writeln!(o, "#v(14 * U)\n#block(text(size: 25 * U)[{}])", esc_text(&m.subtitle));
            }
            o.push_str("#v(30 * U)\n#block(width: 100% + 64 * U, height: 4 * U, fill: ONFILL)\n#v(22 * U)\n#text(font: SANS, size: 19 * U)[");
            let names: Vec<String> = m
                .authors
                .iter()
                .map(|a| if a.affiliation.is_empty() { esc_text(&a.name) } else { format!("{} \\({}\\)", esc_text(&a.name), esc_text(&a.affiliation)) })
                .collect();
            o.push_str(&names.join(", "));
            if !m.date.is_empty() {
                let _ = write!(o, "\\\n{}", esc_text(&m.date));
            }
            o.push_str("]\n#v(20 * U)]\n");
        }
        // Slide markers count only author slides, for overflow checks.
        let slides = &self.doc.slides;
        for (k, s) in slides.iter().enumerate() {
            n += 1;
            let fill = matches!(s.layout, SlideLayout::Title | SlideLayout::Section);
            let _ = write!(o, "#page(fill: {}, {})[", if fill { "FILL" } else { "PAPER" }, footer(n, fill));
            let _ = writeln!(o, "#metadata(none) <amatl-s{}>", k + 1);
            if let Some(l) = s.id.as_deref().and_then(|i| self.label(i)) {
                let _ = writeln!(o, "#metadata(none) {l}");
            }
            let title = self.inl(&s.title);
            match s.layout {
                SlideLayout::Title | SlideLayout::Section => {
                    let size = if s.layout == SlideLayout::Title { 58 } else { 54 };
                    let _ = write!(o, "#set text(fill: ONFILL)\n#v(1fr)\n#block(width: 88%)[#set par(leading: 0.3em)\n#text(font: DISPLAY, weight: DW, stretch: DS, size: {size} * U, tracking: -0.014em, hyphenate: false)[{title}]]\n#v(24 * U)\n");
                    self.blocks(&s.blocks, &mut o);
                }
                SlideLayout::Statement => {
                    let _ = write!(o, "#v(1fr)\n#block(width: 82%)[#set par(leading: 0.34em)\n#text(font: DISPLAY, weight: DW, stretch: DS, size: 44 * U, hyphenate: false)[{title}]]\n#v(22 * U)\n#block(text(fill: MUTED, size: 24 * U)[");
                    self.blocks(&s.blocks, &mut o);
                    o.push_str("])\n#v(1fr)\n");
                }
                SlideLayout::Content | SlideLayout::Figure => {
                    if !s.title.is_empty() {
                        let size = if s.layout == SlideLayout::Figure { 28 } else { 40 };
                        let _ = writeln!(o, "#block(below: {} * U, sticky: true, text(font: DISPLAY, weight: DW, stretch: DS, size: {size} * U, tracking: -0.01em, hyphenate: false)[{title}])", if size == 28 { 14 } else { 28 });
                    }
                    let lone = s.blocks.len() == 1 && matches!(s.blocks[0].kind, BlockKind::Visual { .. } | BlockKind::Image { .. } | BlockKind::Math { .. });
                    if lone {
                        o.push_str("#v(1fr)\n");
                    }
                    self.blocks(&s.blocks, &mut o);
                    if lone {
                        o.push_str("#v(1fr)\n");
                    }
                }
            }
            o.push_str("]\n");
        }
        o
    }
}

fn tight(items: &[ListItem]) -> bool {
    items.iter().all(|i| i.blocks.len() <= 1)
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let t: String = s.chars().take(n - 1).collect();
        format!("{}…", t.trim_end())
    }
}

fn block_text(b: &Block) -> String {
    let mut s = String::new();
    walk(std::slice::from_ref(b), &mut |x| {
        if let BlockKind::Para(v) = &x.kind {
            s += &plain(v);
            s.push(' ');
        }
    });
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_families_are_visible_to_typst() {
        let fonts: Vec<Font> = FONTS.iter().flat_map(|f| Font::iter(Bytes::new(f.data))).collect();
        let fams: Vec<String> = fonts.iter().map(|f| format!("{} {:?} {:?}", f.info().family, f.info().variant.weight, f.info().variant.stretch)).collect();
        eprintln!("{fams:#?}");
        for want in ["XCharter", "XCharter Math", "Archivo", "Chivo Mono"] {
            assert!(fonts.iter().any(|f| f.info().family == want), "{want}: {fams:?}");
        }
    }
}
