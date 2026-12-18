//! Native PowerPoint output.
//!
//! Every slide is laid out here in slide units (one unit is one point, the
//! slide 960 by 540, or 720 by 540 at 4:3), with the same grid, sizes and
//! layouts as the slide PDF and the web deck. What PowerPoint can edit stays
//! editable: titles are title placeholders, text is real paragraphs and
//! bullets, tables are tables, equations are Office Math, and charts and
//! diagrams are ordinary shapes (lines, boxes, text) behind a named, described
//! box. They are not grouped: Quick Look drops custom shapes inside groups. Reveals become click animations,
//! animation frames become a run of slides joined by a fade or Morph
//! transition, and notes become speaker notes.
//!
//! Viewers that do not read Office Math (Keynote, LibreOffice, Google Slides)
//! get a picture of each display equation and linear text for inline math.

mod commutative;
mod parts;
mod shapes;

use amatl_core::diag::Diagnostic;
use amatl_core::ir::*;
use amatl_core::math::Math;
use amatl_core::meta::Kind;
use amatl_core::scene::{Paint, Scene, Seg, Shape};
use amatl_core::theme::{self, Face, Palette, Rgb};
use parts::*;
use sha2::Digest;
use shapes::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write as _;

const MX: f64 = 64.0;
const TOP: f64 = 52.0;
const BOTTOM: f64 = 58.0;
const BODY: f64 = 26.0;
const GAP: f64 = 18.0;
const CAP: f64 = 17.0;
const LABEL: f64 = 17.0;

pub fn pptx(doc: &Document) -> Result<(Vec<u8>, Vec<Diagnostic>), String> {
    if doc.meta.kind != Kind::Deck {
        return Err("PowerPoint output is for slides. Add `kind: deck` to the front matter, or build this document with --to html,pdf".into());
    }
    let mut d = Deck::new(doc);
    d.slides()?;
    d.package()
}

enum Body {
    Text { paras: Vec<Para>, fill: Option<Rgb>, inset: (f64, f64, f64, f64), icon: Option<(Scene, f64, f64, f64)> },
    Eq { para: Para, png: Vec<u8>, pw: f64, ph: f64, number: Option<String>, key: String },
    Table { cols: Vec<f64>, rows: Vec<(f64, Vec<Cell>)>, header: bool },
    Scene { sc: Scene, k: f64, name: String, descr: String },
    Pic { bytes: Vec<u8>, ext: &'static str, svg: Option<Vec<u8>>, alt: String },
}

struct Item {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    body: Body,
    step: usize,
}

/// Layout state for one slide.
struct Lay {
    y: f64,
    pend: Vec<Para>,
    pend_x: f64,
    pend_w: f64,
    step: usize,
    next_step: usize,
    frame: usize,
    color: Rgb,
    muted: Rgb,
    size: f64,
    bottom: f64,
    items: Vec<Item>,
}

struct Out {
    xml: String,
    rels: Vec<(String, String, String, bool)>,
    notes: Option<Vec<String>>,
}

struct Deck<'a> {
    doc: &'a Document,
    pal: Palette,
    faces: Faces,
    body: Fam,
    sw: f64,
    sh: f64,
    out: Vec<Out>,
    media: Vec<(String, Vec<u8>)>,
    media_ix: HashMap<Vec<u8>, String>,
    warnings: Vec<Diagnostic>,
    /// Blocks inside callouts and theorems that a text box cannot hold,
    /// by slide, so the build can say what PowerPoint leaves out.
    lost: RefCell<Vec<(&'static str, usize, String)>>,
    slide_ix: std::cell::Cell<usize>,
    first_slide: usize,
    fns: RefCell<Vec<usize>>,
    math_cache: RefCell<HashMap<String, (Vec<u8>, f64, f64)>>,
    caps: HashMap<usize, f64>,
}

/// Per-slide writing state.
struct S {
    ids: u32,
    rels: Vec<(String, String, String, bool)>,
    xml: String,
    steps: Vec<Vec<u32>>,
}

impl S {
    fn new(layout: usize) -> S {
        S { ids: 2, rels: vec![("rId1".into(), "slideLayout".into(), format!("../slideLayouts/slideLayout{layout}.xml"), false)], xml: String::new(), steps: vec![] }
    }
    fn id(&mut self) -> u32 {
        let i = self.ids;
        self.ids += 1;
        i
    }
    fn rel(&mut self, kind: &str, target: &str, external: bool) -> String {
        if let Some(r) = self.rels.iter().find(|r| r.1 == kind && r.2 == target) {
            return r.0.clone();
        }
        let id = format!("rId{}", self.rels.len() + 1);
        self.rels.push((id.clone(), kind.into(), target.into(), external));
        id
    }
    fn step(&mut self, step: usize, id: u32) {
        if step == 0 {
            return;
        }
        while self.steps.len() < step {
            self.steps.push(vec![]);
        }
        self.steps[step - 1].push(id);
    }
}

fn link_target(href: &str) -> Option<String> {
    let h = href.trim();
    let lower = h.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:") {
        Some(h.to_string())
    } else {
        lower.strip_prefix("doi:").map(|_| format!("https://doi.org/{}", h[4..].trim_start()))
    }
}

impl<'a> Deck<'a> {
    fn new(doc: &'a Document) -> Self {
        let th = theme::get(&doc.meta.theme);
        let pal = th.palette(&doc.meta.ink);
        let (sw, sh) = if doc.meta.four_by_three { (720.0, 540.0) } else { (960.0, 540.0) };
        Deck {
            doc,
            pal,
            faces: if doc.meta.pptx_safe_fonts { SAFE_FACES } else { THEME_FACES },
            body: if th.body == Face::Serif { Fam::Serif } else { Fam::Sans },
            sw,
            sh,
            out: vec![],
            media: vec![],
            media_ix: HashMap::new(),
            warnings: vec![],
            lost: RefCell::new(vec![]),
            slide_ix: std::cell::Cell::new(0),
            first_slide: doc.meta.first_slide_number(),
            fns: RefCell::new(vec![]),
            math_cache: RefCell::new(HashMap::new()),
            caps: crate::plan::chart_caps(doc, sw),
        }
    }

    fn ctx(&self) -> Ctx<'_> {
        Ctx { faces: &self.faces, pal: &self.pal }
    }

    fn cw(&self) -> f64 {
        self.sw - 2.0 * MX
    }

    // ------------------------------------------------------------- inlines

    fn runs(&self, v: &[Inline], base: &Run, out: &mut Vec<Run>) {
        for i in v {
            match i {
                Inline::Text(t) => out.push(Run { text: t.clone(), ..base.clone() }),
                Inline::Emph(c) => self.runs(c, &Run { italic: !base.italic, ..base.clone() }, out),
                Inline::Strong(c) => self.runs(c, &Run { bold: true, ..base.clone() }, out),
                Inline::Strike(c) => self.runs(c, &Run { strike: true, ..base.clone() }, out),
                Inline::Sup(c) => self.runs(c, &Run { sup: true, ..base.clone() }, out),
                Inline::SmallCaps(c) => self.runs(c, &Run { caps: true, ..base.clone() }, out),
                Inline::Span(c) => self.runs(c, base, out),
                Inline::Code(t) => out.push(Run { text: t.clone(), fam: Fam::Mono, bold: false, italic: false, scale: base.scale * 0.9, ..base.clone() }),
                Inline::Math(m) => out.push(Run { text: String::new(), math: Some(m.clone()), ..base.clone() }),
                Inline::Link { href, body } => {
                    let link = link_target(href);
                    self.runs(body, &Run { link: link.or(base.link.clone()), ..base.clone() }, out)
                }
                Inline::Ref { text, .. } => out.push(Run { text: text.clone(), ..base.clone() }),
                Inline::Pending { raw, .. } => out.push(Run { text: raw.clone(), ..base.clone() }),
                Inline::Cite { body, .. } => self.runs(body, base, out),
                Inline::Footnote { number, .. } => {
                    let mut f = self.fns.borrow_mut();
                    if !f.contains(number) {
                        f.push(*number);
                    }
                    out.push(Run { text: number.to_string(), sup: true, ..base.clone() })
                }
                Inline::Image { alt, .. } => out.push(Run { text: alt.clone(), ..base.clone() }),
                Inline::SoftBreak => out.push(Run { text: " ".into(), ..base.clone() }),
                Inline::HardBreak => out.push(Run { text: "\n".into(), ..base.clone() }),
            }
        }
    }

    fn base(&self) -> Run {
        Run::new("", self.body)
    }

    fn para(&self, v: &[Inline], base: &Run, size: f64, color: Rgb) -> Para {
        let mut r = vec![];
        self.runs(v, base, &mut r);
        Para::new(r, size, color)
    }

    fn math_png(&self, m: &Math, size: f64, color: Rgb) -> (Vec<u8>, f64, f64) {
        let key = format!("{}|{size:.2}|{}", amatl_core::math::typst::write(m), hex(color));
        if let Some(v) = self.math_cache.borrow().get(&key) {
            return v.clone();
        }
        let v = crate::pdf::math_png(m, size, color).unwrap_or_else(|_| (vec![], amatl_core::fonts::width(&m.plain(), amatl_core::fonts::Font::Math, size), size * 1.3));
        self.math_cache.borrow_mut().insert(key, v.clone());
        v
    }

    fn math_h(&self, m: &Math, size: f64, color: Rgb) -> f64 {
        self.math_png(m, size, color).2 + size * 0.3
    }

    // ------------------------------------------------------- text blocks

    /// Text-like blocks as paragraphs. A block that is not text (a chart in
    /// a callout, say) keeps only the text inside it, and the build warns.
    fn text_paras(&self, blocks: &[Block], l: &Lay, mar: f64, out: &mut Vec<Para>) {
        let (size, color) = (l.size, l.color);
        for b in blocks {
            let before = size * 0.45;
            match &b.kind {
                BlockKind::Para(v) => {
                    let mut p = self.para(v, &self.base(), size, color);
                    p.before = before;
                    p.mar_l = mar;
                    out.push(p);
                }
                BlockKind::Heading { text, .. } => {
                    let mut p = self.para(text, &Run::new("", Fam::Sans).bold(), size, color);
                    p.before = size * 0.7;
                    p.mar_l = mar;
                    out.push(p);
                }
                BlockKind::List { start, items } => self.list(items, *start, mar, l, out),
                BlockKind::Quote(v) => {
                    let mut q = vec![];
                    self.text_paras(v, l, mar + size, &mut q);
                    for p in &mut q {
                        for r in &mut p.runs {
                            r.color = Some(l.muted);
                        }
                    }
                    out.extend(q);
                }
                BlockKind::Theorem { kind, title, body, number } => {
                    let mut lab = kind.word().to_string();
                    if let Some(n) = number {
                        lab += &format!(" {n}");
                    }
                    let mut head = vec![Run { text: lab, ..self.base().bold() }];
                    if !title.is_empty() {
                        head.push(Run { text: " (".into(), ..self.base() });
                        self.runs(title, &self.base(), &mut head);
                        head.push(Run { text: ")".into(), ..self.base() });
                    }
                    head.push(Run { text: ". ".into(), ..self.base().bold() });
                    let mut q = vec![];
                    self.text_paras(body, l, mar, &mut q);
                    if kind.italic_body() {
                        for p in &mut q {
                            for r in &mut p.runs {
                                r.italic = true;
                            }
                        }
                    }
                    if q.is_empty() || q[0].math.is_some() || !matches!(q[0].bullet, Bullet::None) {
                        q.insert(0, Para::new(vec![], size, color));
                    }
                    q[0].runs.splice(0..0, head);
                    q[0].before = before;
                    if *kind == TheoremKind::Proof {
                        let last = q.last_mut().unwrap();
                        last.runs.push(Run { text: "  ∎".into(), ..Run::new("", Fam::Math) });
                    }
                    out.extend(q);
                }
                BlockKind::Abstract(v) => {
                    let mut p = Para::new(vec![Run::new("Abstract", Fam::Sans).bold()], size * 0.85, color);
                    p.before = before;
                    out.push(p);
                    self.text_paras(v, l, mar, out);
                }
                BlockKind::Math { math, number } if math.diagram().is_none() => {
                    let mut p = Para::new(vec![], size, color);
                    p.math = Some(math.clone());
                    p.align = Al::C;
                    p.before = before;
                    out.push(p);
                    if let Some(n) = number {
                        let mut q = Para::new(vec![Run::new(format!("({n})"), self.body)], size * 0.8, l.muted);
                        q.align = Al::R;
                        out.push(q);
                    }
                }
                BlockKind::Bibliography => {
                    let s = size * 0.72;
                    for it in &self.doc.bibliography {
                        let mut r = vec![];
                        if self.doc.numeric_citations {
                            self.runs(&it.first_field, &self.base(), &mut r);
                            r.push(Run { text: "  ".into(), ..self.base() });
                        }
                        self.runs(&it.content, &self.base(), &mut r);
                        let mut p = Para::new(r, s, color);
                        p.mar_l = mar + s * 1.6;
                        p.indent = -s * 1.6;
                        p.before = s * 0.55;
                        out.push(p);
                    }
                }
                BlockKind::Notes(_) | BlockKind::AppendixStart | BlockKind::PageBreak | BlockKind::Rule => {}
                _ => {
                    // Only the text inside survives; name everything else,
                    // however deep it sits.
                    let mut what = vec![];
                    walk(std::slice::from_ref(b), &mut |x| {
                        let w = match &x.kind {
                            BlockKind::Visual { .. } => "a chart or diagram",
                            BlockKind::Math { math, .. } if math.diagram().is_some() => "a commutative diagram",
                            BlockKind::Animation { .. } => "an animation",
                            BlockKind::Table { .. } => "a table",
                            BlockKind::Image { .. } | BlockKind::Figure { .. } => "an image",
                            _ => return,
                        };
                        if !what.contains(&w) {
                            what.push(w);
                        }
                    });
                    for w in what {
                        self.lost.borrow_mut().push(("N403", self.slide_ix.get(), format!("{w} inside a callout, theorem, quote or list is left out of the PowerPoint file")));
                    }
                    let t = plain_block(b);
                    if !t.trim().is_empty() {
                        let mut p = Para::new(vec![Run::new(t, self.body)], size, color);
                        p.before = before;
                        p.mar_l = mar;
                        out.push(p);
                    }
                }
            }
        }
    }

    fn list(&self, items: &[ListItem], start: Option<u64>, mar: f64, l: &Lay, out: &mut Vec<Para>) {
        let size = l.size;
        let step = size * 1.1;
        for (k, it) in items.iter().enumerate() {
            let mut first = true;
            for b in &it.blocks {
                if let BlockKind::List { start: s2, items: inner } = &b.kind {
                    self.list(inner, *s2, mar + step, l, out);
                    continue;
                }
                let mut q = vec![];
                self.text_paras(std::slice::from_ref(b), l, mar + step, &mut q);
                for mut p in q {
                    if first {
                        p.bullet = match start {
                            Some(n) => Bullet::Num(n + k as u64),
                            None => Bullet::Char,
                        };
                        p.indent = -step;
                        // Centered, an equation would carry its item's
                        // number along to the middle of the slide.
                        if p.math.is_some() {
                            p.align = Al::L;
                        }
                        p.before = if k == 0 { size * 0.45 } else { size * 0.3 };
                        first = false;
                    } else {
                        p.before = size * 0.2;
                    }
                    out.push(p);
                }
            }
        }
    }

    // ------------------------------------------------------------ layout

    fn flush(&self, l: &mut Lay) {
        if l.pend.is_empty() {
            return;
        }
        let paras = std::mem::take(&mut l.pend);
        let h = height(&paras, l.pend_w, &|m, s| self.math_h(m, s, l.color));
        l.items.push(Item { x: l.pend_x, y: l.y, w: l.pend_w, h, body: Body::Text { paras, fill: None, inset: (0.0, 0.0, 0.0, 0.0), icon: None }, step: l.step });
        l.y += h + GAP;
    }

    fn caption(&self, word: &str, number: &Option<String>, cap: &[Inline], l: &Lay) -> Option<Para> {
        if cap.is_empty() && number.is_none() {
            return None;
        }
        let mut runs = vec![];
        if let Some(n) = number {
            runs.push(Run { text: format!("{word} {n}.  "), ..Run::new("", Fam::Sans).bold() });
        }
        self.runs(cap, &Run::new("", Fam::Sans), &mut runs);
        for r in &mut runs {
            r.color = Some(l.muted);
        }
        Some(Para::new(runs, CAP, l.muted))
    }

    fn push_caption(&self, p: Option<Para>, x: f64, w: f64, l: &mut Lay) {
        if let Some(p) = p {
            let ps = vec![p];
            let h = height(&ps, w, &|_, s| s);
            l.items.push(Item { x, y: l.y, w, h, body: Body::Text { paras: ps, fill: None, inset: (0.0, 0.0, 0.0, 0.0), icon: None }, step: l.step });
            l.y += h + GAP;
        }
    }

    fn cap_h(&self, p: &Option<Para>, w: f64) -> f64 {
        p.as_ref().map(|p| height(std::slice::from_ref(p), w, &|_, s| s) + 8.0).unwrap_or(0.0)
    }

    fn blocks(&self, blocks: &[Block], x: f64, w: f64, l: &mut Lay, lone: bool) {
        for b in blocks {
            self.block(b, x, w, l, lone);
        }
    }

    fn block(&self, b: &Block, x: f64, w: f64, l: &mut Lay, lone: bool) {
        let text_like = matches!(
            b.kind,
            BlockKind::Para(_) | BlockKind::Heading { .. } | BlockKind::List { .. } | BlockKind::Quote(_) | BlockKind::Theorem { .. } | BlockKind::Abstract(_) | BlockKind::Bibliography
        );
        if text_like {
            if !l.pend.is_empty() && (l.pend_x != x || l.pend_w != w) {
                self.flush(l);
            }
            l.pend_x = x;
            l.pend_w = w;
            let mut ps = vec![];
            self.text_paras(std::slice::from_ref(b), l, 0.0, &mut ps);
            l.pend.extend(ps);
            return;
        }
        self.flush(l);
        let room = (l.bottom - l.y).max(40.0);
        match &b.kind {
            BlockKind::Code { text, .. } => {
                let s = l.size * 0.72;
                let paras: Vec<Para> = text
                    .trim_end_matches('\n')
                    .split('\n')
                    .map(|line| {
                        let mut p = Para::new(vec![Run::new(line, Fam::Mono)], s, l.color);
                        p.lh = 1.35;
                        p
                    })
                    .collect();
                let h = height(&paras, w - 28.0, &|_, s| s) + 24.0;
                l.items.push(Item { x, y: l.y, w, h, body: Body::Text { paras, fill: Some(self.pal.wash), inset: (14.0, 12.0, 14.0, 12.0), icon: None }, step: l.step });
                l.y += h + GAP;
            }
            BlockKind::Math { math, number } if math.diagram().is_some() => {
                if let Some(cd) = math.diagram() {
                    self.commutative(cd, number, x, w, l);
                }
            }
            BlockKind::Math { math, number } => {
                let size = l.size * 1.05;
                let (png, pw, ph) = self.math_png(math, size, l.color);
                let mut para = Para::new(vec![], size, l.color);
                para.math = Some(math.clone());
                para.align = Al::C;
                para.lh = 1.0;
                let h = ph + 12.0;
                l.items.push(Item { x, y: l.y, w, h, body: Body::Eq { para, png, pw, ph, number: number.clone(), key: String::new() }, step: l.step });
                l.y += h + GAP;
            }
            BlockKind::Table { table, caption, number } => {
                let cap = self.caption("Table", number, caption, l);
                self.push_caption(cap, x, w, l);
                self.table(table, x, w, l);
            }
            BlockKind::Visual { visual, caption, number } => {
                let cap = self.caption("Figure", number, caption, l);
                let room = room - self.cap_h(&cap, w);
                let (sc, k, kind) = if let Some(c) = &visual.chart {
                    let cap_h = self.caps.get(&visual.uid).copied().unwrap_or(330.0);
                    let h = (w * c.spec.aspect).min(cap_h).min(if lone { room } else { f64::INFINITY }).max(80.0);
                    (c.draw(w, Some(h), LABEL), 1.0, "Chart")
                } else if let Some(d) = &visual.diagram {
                    let sc = d.draw(w, LABEL);
                    let k = (w / sc.w.max(1.0)).min(room / sc.h.max(1.0)).min(1.0);
                    (sc, k, "Diagram")
                } else {
                    return;
                };
                let (vw, vh) = (sc.w * k, sc.h * k);
                let vx = x + (w - vw) / 2.0;
                let name = if sc.title.is_empty() { kind.to_string() } else { format!("{kind}: {}", sc.title) };
                l.items.push(Item { x: vx, y: l.y, w: vw, h: vh, body: Body::Scene { descr: visual.describe(), name, sc, k }, step: l.step });
                l.y += vh + 8.0;
                self.push_caption(cap, x, w, l);
            }
            BlockKind::Image { asset, alt, caption, number, width } => {
                let cap = self.caption("Figure", number, caption, l);
                let room = room - self.cap_h(&cap, w);
                let natural = asset.width.max(1.0) * 0.75;
                let mut iw = (w * width.unwrap_or(1.0)).min(natural.max(w * 0.3)).min(w);
                let ratio = asset.height.max(1.0) / asset.width.max(1.0);
                let mut ih = iw * ratio;
                if ih > room {
                    ih = room.max(40.0);
                    iw = ih / ratio;
                }
                let (bytes, ext, svg) = match asset.format {
                    AssetFormat::Png => (asset.bytes.to_vec(), "png", None),
                    AssetFormat::Jpeg => (asset.bytes.to_vec(), "jpeg", None),
                    AssetFormat::Svg => match crate::pdf::svg_png(&asset.bytes, iw) {
                        Ok((png, _, _)) => (png, "png", Some(asset.bytes.to_vec())),
                        Err(e) => {
                            self.lost.borrow_mut().push(("N404", self.slide_ix.get(), format!("an SVG image could not be drawn and is left out of the PowerPoint file ({e})")));
                            (vec![], "png", Some(asset.bytes.to_vec()))
                        }
                    },
                };
                l.items.push(Item { x: x + (w - iw) / 2.0, y: l.y, w: iw, h: ih, body: Body::Pic { bytes, ext, svg, alt: alt.clone() }, step: l.step });
                l.y += ih + 8.0;
                self.push_caption(cap, x, w, l);
            }
            BlockKind::Figure { body, caption, number, .. } => {
                let cap = self.caption("Figure", number, caption, l);
                let saved = l.bottom;
                l.bottom -= self.cap_h(&cap, w);
                self.blocks(body, x, w, l, lone);
                self.flush(l);
                l.bottom = saved;
                l.y -= GAP - 8.0;
                self.push_caption(cap, x, w, l);
            }
            BlockKind::Callout { kind, title, body } => self.callout(*kind, title, body, x, w, l),
            BlockKind::Animation { title, caption, frames, number, .. } => {
                let n = frames.len().max(1);
                let k = l.frame.min(n - 1);
                let label = |k: usize| {
                    let mut runs = vec![Run { text: format!("{}/{n}", k + 1), color: Some(l.color), ..Run::new("", Fam::Sans).bold() }];
                    let ft = if frames[k].title.is_empty() { title.clone() } else { frames[k].title.clone() };
                    if !ft.is_empty() {
                        runs.push(Run { text: format!("  {ft}"), color: Some(l.muted), ..Run::new("", Fam::Sans) });
                    }
                    vec![Para::new(runs, 15.0, l.muted)]
                };
                // Room for the longest title on every slide, so the frames
                // below all start at one height and have one size.
                let h = (0..frames.len()).map(|k| height(&label(k), w, &|_, s| s)).fold(0.0, f64::max);
                let lab = label(k);
                l.items.push(Item { x, y: l.y, w, h, body: Body::Text { paras: lab, fill: None, inset: (0.0, 0.0, 0.0, 0.0), icon: None }, step: l.step });
                l.y += h + 10.0;
                let cap = self.caption("Figure", number, caption, l);
                let saved = l.bottom;
                l.bottom -= self.cap_h(&cap, w);
                self.blocks(&frames[k].blocks, x, w, l, lone);
                self.flush(l);
                l.bottom = saved;
                self.push_caption(cap, x, w, l);
            }
            BlockKind::Reveal(v) => {
                l.next_step += 1;
                let saved = l.step;
                l.step = l.next_step;
                self.blocks(v, x, w, l, false);
                self.flush(l);
                l.step = saved;
            }
            BlockKind::Columns { ratio, cols } => {
                let gap = 32.0;
                let total: f64 = ratio.iter().sum::<f64>().max(0.001);
                let avail = w - gap * (cols.len() as f64 - 1.0).max(0.0);
                let y0 = l.y;
                let mut end = y0;
                let mut cx = x;
                for (k, c) in cols.iter().enumerate() {
                    let cw = avail * ratio.get(k).copied().unwrap_or(1.0) / total;
                    l.y = y0;
                    self.blocks(c, cx, cw, l, false);
                    self.flush(l);
                    end = end.max(l.y);
                    cx += cw + gap;
                }
                l.y = end;
            }
            _ => {}
        }
    }

    fn table(&self, t: &amatl_core::data::Table, x: f64, w: f64, l: &mut Lay) {
        use amatl_core::data::Align;
        let size = (l.size * 0.77).round();
        let n = t.head.len().max(t.rows.iter().map(Vec::len).max().unwrap_or(0)).max(1);
        let cell = |v: &[Inline], bold: bool, k: usize| {
            let base = if bold { Run::new("", Fam::Sans).bold() } else { self.base() };
            let mut r = vec![];
            self.runs(v, &base, &mut r);
            let mut p = Para::new(r, size, l.color);
            p.lh = 1.22;
            p.align = match t.align.get(k) {
                Some(Align::Right) => Al::R,
                Some(Align::Center) => Al::C,
                _ => Al::L,
            };
            p
        };
        let mut grid: Vec<(bool, Vec<Para>)> = vec![];
        if !t.head.is_empty() {
            grid.push((true, (0..n).map(|k| cell(t.head.get(k).map(Vec::as_slice).unwrap_or(&[]), true, k)).collect()));
        }
        for r in &t.rows {
            grid.push((false, (0..n).map(|k| cell(r.get(k).map(Vec::as_slice).unwrap_or(&[]), false, k)).collect()));
        }
        let pad = |k: usize| (if k == 0 { 0.0 } else { 8.0 }) + (if k + 1 == n { 0.0 } else { 8.0 });
        let mut cols = vec![0.0f64; n];
        for (_, row) in &grid {
            for (k, p) in row.iter().enumerate() {
                let one: f64 = p.runs.iter().map(|r| amatl_core::fonts::width(&r.text, r.font(), size * r.scale)).sum();
                // Slack for a stand-in face: Keynote draws Archivo as
                // Helvetica when it is not installed, which runs wider.
                cols[k] = cols[k].max(one * 1.15 + pad(k) + 6.0);
            }
        }
        let total: f64 = cols.iter().sum();
        if total > w {
            let k = w / total;
            for c in &mut cols {
                *c *= k;
            }
        }
        let mut rows = vec![];
        for (_, row) in grid {
            let mut rh: f64 = 0.0;
            let cells: Vec<Cell> = row
                .into_iter()
                .enumerate()
                .map(|(k, p)| {
                    let ps = vec![p];
                    rh = rh.max(height(&ps, cols[k] - pad(k), &|_, s| s));
                    Cell { paras: ps }
                })
                .collect();
            rows.push((rh + 14.0, cells));
        }
        let h: f64 = rows.iter().map(|r| r.0).sum();
        let tw: f64 = cols.iter().sum();
        l.items.push(Item { x, y: l.y, w: tw, h, body: Body::Table { cols, rows, header: !t.head.is_empty() }, step: l.step });
        l.y += h + GAP;
    }

    fn callout(&self, kind: CalloutKind, title: &[Inline], body: &[Block], x: f64, w: f64, l: &mut Lay) {
        let ls = l.size * 0.8;
        let icon = ls * 0.95;
        let color = if kind == CalloutKind::Warning { self.pal.warn } else { self.pal.ink };
        let mut runs = vec![Run { text: kind.word().into(), color: Some(color), ..Run::new("", Fam::Sans).bold() }];
        if !title.is_empty() {
            runs.push(Run { text: ": ".into(), color: Some(color), ..Run::new("", Fam::Sans).bold() });
            self.runs(title, &Run { color: Some(color), ..Run::new("", Fam::Sans).bold() }, &mut runs);
        }
        let mut lab = Para::new(runs, ls, color);
        lab.mar_l = icon + 7.0;
        let lab_lh = line_h(&lab);
        let mut paras = vec![lab];
        let inner = Lay { y: 0.0, pend: vec![], pend_x: 0.0, pend_w: 0.0, step: 0, next_step: 0, frame: 0, color: self.pal.ink, muted: self.pal.muted, size: l.size * 0.92, bottom: 0.0, items: vec![] };
        let mut body_ps = vec![];
        self.text_paras(body, &inner, 0.0, &mut body_ps);
        if let Some(first) = body_ps.first_mut() {
            first.before = ls * 0.45;
        }
        paras.extend(body_ps);
        let inset = (18.0, 13.0, 18.0, 15.0);
        let h = height(&paras, w - inset.0 - inset.2, &|m, s| self.math_h(m, s, self.pal.ink)) + inset.1 + inset.3;
        let sc = mark(kind, if kind == CalloutKind::Warning { Paint::Warn } else { Paint::Ink });
        let k = icon / 16.0;
        let ix = x + inset.0;
        let iy = l.y + inset.1 + (lab_lh - icon) / 2.0 + ls * 0.04;
        l.items.push(Item { x, y: l.y, w, h, body: Body::Text { paras, fill: Some(self.pal.wash), inset, icon: Some((sc, ix, iy, k)) }, step: l.step });
        l.y += h + GAP;
    }

    // ------------------------------------------------------------ slides

    fn new_lay(&self, on_fill: bool, y: f64, frame: usize) -> Lay {
        let (color, muted) = if on_fill { (self.pal.on_fill, self.pal.on_fill) } else { (self.pal.ink, self.pal.muted) };
        Lay { y, pend: vec![], pend_x: MX, pend_w: self.cw(), step: 0, next_step: 0, frame, color, muted, size: BODY, bottom: self.sh - BOTTOM, items: vec![] }
    }

    fn slides(&mut self) -> Result<(), String> {
        let doc = self.doc;
        let mut n = 0;
        if doc.meta.title_slide && !doc.meta.title.is_empty() {
            n += 1;
            self.title_slide();
        }
        for (si, s) in doc.slides.iter().enumerate() {
            self.slide_ix.set(si);
            n += 1;
            let frames = s.blocks.iter().map(frames_in).max().unwrap_or(1).max(1);
            let notes = if s.notes.is_empty() { None } else { Some(notes_text(&s.notes)) };
            let mut over = false;
            for f in 0..frames {
                let transition = if f == 0 { None } else { Some(anim_transition(&s.blocks)) };
                let (xml, rels, overflow) = self.slide(s, n, f, transition);
                over |= overflow;
                self.out.push(Out { xml, rels, notes: notes.clone() });
            }
            if over {
                self.warnings.push(
                    Diagnostic::warning("N402", format!("slide {} does not fit on one slide in PowerPoint", si + doc.meta.first_slide_number()))
                        .help("split it at a --- line, or move detail into the notes")
                        .at(s.span.clone()),
                );
            }
        }
        Ok(())
    }

    fn title_slide(&mut self) {
        let m = &self.doc.meta;
        let c = self.ctx();
        let w = self.cw();
        let mut s = S::new(L_TITLE);
        let on = self.pal.on_fill;
        let mut title = Para::new(vec![Run::new(&m.title, Fam::Display)], 58.0, on);
        title.lh = 1.04;
        let th = height(std::slice::from_ref(&title), w, &|_, s| s);
        let sub = (!m.subtitle.is_empty()).then(|| Para::new(vec![Run::new(&m.subtitle, Fam::Sans)], 25.0, on));
        let sh_ = sub.as_ref().map(|p| height(std::slice::from_ref(p), w, &|_, s| s)).unwrap_or(0.0);
        let names: Vec<String> = m.authors.iter().map(|a| if a.affiliation.is_empty() { a.name.clone() } else { format!("{} ({})", a.name, a.affiliation) }).collect();
        let mut by = vec![];
        if !names.is_empty() {
            by.push(Para::new(vec![Run::new(names.join(", "), Fam::Sans)], 19.0, on));
        }
        if !m.date.is_empty() {
            by.push(Para::new(vec![Run::new(&m.date, Fam::Sans)], 19.0, on));
        }
        let bh = height(&by, w, &|_, s| s);
        let total = th + if sub.is_some() { 14.0 + sh_ } else { 0.0 } + 30.0 + 4.0 + 22.0 + bh;
        let mut y = self.sh - BOTTOM - 20.0 - total;
        let ttl = vec![title];
        let id = s.id();
        s.xml += &c.text_box(&TextBox { id, name: "Title".into(), descr: String::new(), x: MX, y, w, h: th, paras: &ttl, fill: None, inset: (0.0, 0.0, 0.0, 0.0), anchor: "b", wrap: true, ph: Some("ctrTitle") });
        y += th;
        if let Some(p) = sub {
            y += 14.0;
            let id = s.id();
            let ps = vec![p];
            s.xml += &c.text_box(&TextBox { id, name: "Subtitle".into(), descr: String::new(), x: MX, y, w, h: sh_, paras: &ps, fill: None, inset: (0.0, 0.0, 0.0, 0.0), anchor: "t", wrap: true, ph: Some("subTitle") });
            y += sh_;
        }
        y += 30.0;
        let mut rule = Scene { w: self.sw - MX, h: 4.0, ..Default::default() };
        rule.push(Shape::Rect { x: 0.0, y: 0.0, w: self.sw - MX, h: 4.0, r: 0.0 }).fill(Paint::OnFill);
        s.xml += &scene(&c, &mut s.ids, "Rule", "", &rule, MX, y, 1.0);
        y += 4.0 + 22.0;
        if !by.is_empty() {
            let id = s.id();
            s.xml += &c.text_box(&TextBox { id, name: "Byline".into(), descr: String::new(), x: MX, y, w, h: bh, paras: &by, fill: None, inset: (0.0, 0.0, 0.0, 0.0), anchor: "t", wrap: true, ph: None });
        }
        let xml = self.wrap(&s, Some(self.pal.fill), None);
        self.out.push(Out { xml, rels: s.rels, notes: None });
    }

    /// One slide (or one frame of an animated slide). Returns the XML, the
    /// relationships and whether the content ran past the bottom margin.
    fn slide(&mut self, sl: &Slide, n: usize, frame: usize, transition: Option<Transition>) -> (String, Vec<(String, String, String, bool)>, bool) {
        self.fns.borrow_mut().clear();
        let w = self.cw();
        let filled = matches!(sl.layout, SlideLayout::Title | SlideLayout::Section);
        let layout = match sl.layout {
            SlideLayout::Title => L_TITLE,
            SlideLayout::Section => L_SECTION,
            _ => L_TITLE_ONLY,
        };
        let mut s = S::new(layout);
        let mut l = self.new_lay(filled, TOP, frame);
        let lone = sl.blocks.len() == 1
            && matches!(sl.blocks[0].kind, BlockKind::Visual { .. } | BlockKind::Image { .. } | BlockKind::Math { .. } | BlockKind::Animation { .. } | BlockKind::Figure { .. });
        let mut title_box: Option<(Vec<Para>, f64, f64, f64, f64, &'static str)> = None;
        match sl.layout {
            SlideLayout::Content | SlideLayout::Figure => {
                if !sl.title.is_empty() {
                    let size = if sl.layout == SlideLayout::Figure { 28.0 } else { 40.0 };
                    let mut p = self.para(&sl.title, &Run::new("", Fam::Display), size, l.color);
                    p.lh = 1.1;
                    let ps = vec![p];
                    let h = height(&ps, w, &|m, s| self.math_h(m, s, self.pal.ink));
                    title_box = Some((ps, MX, TOP, w, h, "title"));
                    l.y = TOP + h + if size == 28.0 { 14.0 } else { 28.0 };
                }
                let y0 = l.y;
                self.blocks(&sl.blocks, MX, w, &mut l, lone);
                self.flush(&mut l);
                if lone {
                    let used = l.items.iter().map(|i| i.y + i.h).fold(y0, f64::max) - y0;
                    let off = ((l.bottom - y0 - used) / 2.0).max(0.0);
                    shift(&mut l.items, off);
                }
            }
            SlideLayout::Statement => {
                let mut p = self.para(&sl.title, &Run::new("", Fam::Display), 44.0, l.color);
                p.lh = 1.12;
                let ps = vec![p];
                let tw = w * 0.82;
                let th = height(&ps, tw, &|m, s| self.math_h(m, s, self.pal.ink));
                l.size = 24.0;
                l.color = l.muted;
                l.y = TOP + th + 22.0;
                self.blocks(&sl.blocks, MX, tw, &mut l, false);
                self.flush(&mut l);
                let used = (l.y - GAP).max(TOP + th) - TOP;
                let off = ((self.sh - BOTTOM - TOP - used) / 2.0).max(0.0);
                shift(&mut l.items, off);
                title_box = Some((ps, MX, TOP + off, tw, th, "title"));
            }
            SlideLayout::Title | SlideLayout::Section => {
                let size = if sl.layout == SlideLayout::Title { 58.0 } else { 54.0 };
                let mut p = self.para(&sl.title, &Run::new("", Fam::Display), size, l.color);
                p.lh = 1.04;
                let ps = vec![p];
                let tw = w * 0.88;
                let th = height(&ps, tw, &|m, s| self.math_h(m, s, self.pal.on_fill));
                l.y = TOP + th + 24.0;
                self.blocks(&sl.blocks, MX, w, &mut l, false);
                self.flush(&mut l);
                let end = if l.items.is_empty() { TOP + th } else { l.y - GAP };
                let off = (self.sh - BOTTOM - end).max(0.0);
                shift(&mut l.items, off);
                title_box = Some((ps, MX, TOP + off, tw, th, if sl.layout == SlideLayout::Title { "ctrTitle" } else { "title" }));
            }
        }
        let c = self.ctx();
        let title_bottom = title_box.as_ref().map_or(0.0, |t| t.2 + t.4);
        if let Some((mut ps, x, y, tw, th, ph)) = title_box {
            self.links(&mut s, &mut ps);
            let id = s.id();
            s.xml += &c.text_box(&TextBox { id, name: "Title".into(), descr: String::new(), x, y, w: tw, h: th, paras: &ps, fill: None, inset: (0.0, 0.0, 0.0, 0.0), anchor: "t", wrap: true, ph: Some(ph) });
        }
        // Footnotes sit above the footer.
        let mut limit = self.sh - BOTTOM;
        let fns: Vec<usize> = self.fns.borrow().clone();
        if !fns.is_empty() {
            let mut ps = vec![];
            for num in fns {
                let Some(label) = self.doc.footnote_order.get(num - 1) else { continue };
                let Some(f) = self.doc.footnotes.get(label) else { continue };
                let mut r = vec![Run { text: format!("{num}  "), ..Run::new("", Fam::Sans).bold() }];
                for (k, b) in f.body.iter().enumerate() {
                    if k > 0 {
                        r.push(Run::new(" ", Fam::Sans));
                    }
                    match &b.kind {
                        BlockKind::Para(v) => self.runs(v, &Run::new("", Fam::Sans), &mut r),
                        _ => r.push(Run::new(plain_block(b), Fam::Sans)),
                    }
                }
                let mut p = Para::new(r, 13.0, l.muted);
                p.before = 3.0;
                ps.push(p);
            }
            let h = height(&ps, w, &|_, s| s);
            limit -= h + 8.0;
            self.links(&mut s, &mut ps);
            let id = s.id();
            s.xml += &c.text_box(&TextBox { id, name: "Footnotes".into(), descr: String::new(), x: MX, y: self.sh - BOTTOM - h, w, h, paras: &ps, fill: None, inset: (0.0, 0.0, 0.0, 0.0), anchor: "b", wrap: true, ph: None });
        }
        // The title counts too: a long one can run past the bottom alone.
        let bottom = l.items.iter().map(|i| i.y + i.h).fold(title_bottom, f64::max);
        let overflow = bottom > limit + 2.0;
        let items = std::mem::take(&mut l.items);
        for it in items {
            self.item(&mut s, it);
        }
        if sl.layout != SlideLayout::Title {
            self.footer(&mut s, n, filled);
        }
        let bg = if filled { Some(self.pal.fill) } else { None };
        let xml = self.wrap(&s, bg, transition);
        (xml, s.rels, overflow)
    }

    fn footer(&self, s: &mut S, n: usize, filled: bool) {
        let c = self.ctx();
        let color = if filled { self.pal.on_fill } else { self.pal.muted };
        let title: String = self.doc.meta.title.chars().take(80).collect();
        let y = self.sh - 40.0;
        let left = vec![Para::new(vec![Run::new(title, Fam::Sans)], 13.0, color)];
        let id = s.id();
        s.xml += &c.text_box(&TextBox { id, name: "Footer".into(), descr: String::new(), x: MX, y, w: self.cw() - 60.0, h: 18.0, paras: &left, fill: None, inset: (0.0, 0.0, 0.0, 0.0), anchor: "b", wrap: false, ph: None });
        let mut num = Para::new(vec![Run::new(n.to_string(), Fam::Sans)], 13.0, color);
        num.align = Al::R;
        let id = s.id();
        let ps = vec![num];
        s.xml += &c.text_box(&TextBox { id, name: "Slide Number".into(), descr: String::new(), x: self.sw - MX - 60.0, y, w: 60.0, h: 18.0, paras: &ps, fill: None, inset: (0.0, 0.0, 0.0, 0.0), anchor: "b", wrap: false, ph: None });
    }

    fn links(&self, s: &mut S, ps: &mut [Para]) {
        for p in ps {
            for r in &mut p.runs {
                if let Some(h) = r.link.take() {
                    r.link = Some(s.rel("hyperlink", &h, true));
                }
            }
        }
    }

    fn add_media(&mut self, s: &mut S, bytes: &[u8], ext: &str) -> String {
        let key = sha2::Sha256::digest(bytes).to_vec();
        let name = match self.media_ix.get(&key) {
            Some(n) => n.clone(),
            None => {
                let n = format!("image{}.{ext}", self.media.len() + 1);
                self.media.push((n.clone(), bytes.to_vec()));
                self.media_ix.insert(key, n.clone());
                n
            }
        };
        s.rel("image", &format!("../media/{name}"), false)
    }

    fn item(&mut self, s: &mut S, it: Item) {
        let Item { x, y, w, h, body, step } = it;
        match body {
            Body::Text { mut paras, fill, inset, icon } => {
                self.links(s, &mut paras);
                let id = s.id();
                let c = self.ctx();
                s.xml += &c.text_box(&TextBox { id, name: format!("Text {id}"), descr: String::new(), x, y, w, h, paras: &paras, fill, inset, anchor: "t", wrap: true, ph: None });
                s.step(step, id);
                if let Some((sc, ix, iy, k)) = icon {
                    let first = s.ids;
                    s.xml += &scene(&c, &mut s.ids, "", "", &sc, ix, iy, k);
                    for id in first..s.ids {
                        s.step(step, id);
                    }
                }
            }
            Body::Eq { para, png, pw, ph, number, key } => {
                let rid = if png.is_empty() { None } else { Some(self.add_media(s, &png, "png")) };
                let id = s.id();
                let c = self.ctx();
                let descr = para.math.as_ref().map(|m| m.plain()).unwrap_or_default();
                let ps = vec![para];
                let b = TextBox { id, name: if key.is_empty() { format!("Equation {id}") } else { format!("!!{key}") }, descr, x, y, w, h, paras: &ps, fill: None, inset: (0.0, 6.0, 0.0, 6.0), anchor: "ctr", wrap: true, ph: None };
                s.xml += &match rid {
                    Some(r) => c.equation(&b, &r, (x + (w - pw) / 2.0, y + (h - ph) / 2.0, pw, ph)),
                    None => c.text_box(&b),
                };
                s.step(step, id);
                if let Some(nm) = number {
                    let id = s.id();
                    let mut p = Para::new(vec![Run::new(format!("({nm})"), self.body)], BODY * 0.85, self.pal.ink);
                    p.align = Al::R;
                    let ps = vec![p];
                    s.xml += &c.text_box(&TextBox { id, name: format!("Equation number {nm}"), descr: String::new(), x: x + w - 90.0, y, w: 90.0, h, paras: &ps, fill: None, inset: (0.0, 0.0, 0.0, 0.0), anchor: "ctr", wrap: false, ph: None });
                    s.step(step, id);
                }
            }
            Body::Table { cols, mut rows, header } => {
                for (_, cells) in &mut rows {
                    for cell in cells {
                        self.links(s, &mut cell.paras);
                    }
                }
                let id = s.id();
                let c = self.ctx();
                s.xml += &table(&c, id, &format!("Table {id}"), x, y, &cols, &rows, header);
                s.step(step, id);
            }
            Body::Scene { sc, k, name, descr } => {
                let c = self.ctx();
                let first = s.ids;
                s.xml += &scene(&c, &mut s.ids, &name, &descr, &sc, x, y, k);
                for id in first..s.ids {
                    s.step(step, id);
                }
            }
            Body::Pic { bytes, ext, svg, alt } => {
                if bytes.is_empty() {
                    return;
                }
                let rid = self.add_media(s, &bytes, ext);
                let srid = svg.map(|b| self.add_media(s, &b, "svg"));
                let id = s.id();
                s.xml += &picture(id, &format!("Picture {id}"), &alt, x, y, w, h, &rid, srid.as_deref());
                s.step(step, id);
            }
        }
    }

    fn wrap(&self, s: &S, bg_fill: Option<Rgb>, transition: Option<Transition>) -> String {
        let bg = bg_fill.map(bg).unwrap_or_default();
        let tr = match transition {
            None => String::new(),
            Some(Transition::Morph) => "<mc:AlternateContent xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"><mc:Choice xmlns:p159=\"http://schemas.microsoft.com/office/powerpoint/2015/09/main\" Requires=\"p159\"><p:transition spd=\"slow\"><p159:morph option=\"byObject\"/></p:transition></mc:Choice><mc:Fallback><p:transition spd=\"slow\"><p:fade/></p:transition></mc:Fallback></mc:AlternateContent>".into(),
            Some(Transition::None) => String::new(),
            Some(_) => "<p:transition spd=\"med\"><p:fade/></p:transition>".into(),
        };
        format!(
            "{HEAD}<p:sld {NS}><p:cSld>{bg}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{tr}{}</p:sld>",
            s.xml,
            timing(&s.steps)
        )
    }

    fn package(mut self) -> Result<(Vec<u8>, Vec<Diagnostic>), String> {
        let doc = self.doc;
        let n = self.out.len();
        let body_serif = self.body == Fam::Serif;
        let mut files: Vec<(String, Vec<u8>)> = vec![];
        let mut put = |name: &str, s: String| files.push((name.to_string(), s.into_bytes()));
        let notes: Vec<usize> = self.out.iter().enumerate().filter(|(_, o)| o.notes.is_some()).map(|(k, _)| k + 1).collect();
        put("[Content_Types].xml", content_types(n, &notes, LAYOUTS.len()));
        put("_rels/.rels", ROOT_RELS.into());
        let creator: Vec<&str> = doc.meta.authors.iter().map(|a| a.name.as_str()).collect();
        put("docProps/core.xml", core(&doc.meta.title, &creator.join("; "), &doc.meta.keywords.join(", ")));
        put("docProps/app.xml", app(n, notes.len()));
        let (pres, prels) = presentation(n, !notes.is_empty(), LAYOUTS.len(), self.sw, self.sh);
        put("ppt/presentation.xml", pres);
        put("ppt/_rels/presentation.xml.rels", rels(&prels));
        put("ppt/presProps.xml", PRES_PROPS.into());
        put("ppt/viewProps.xml", VIEW_PROPS.into());
        put("ppt/tableStyles.xml", TABLE_STYLES.into());
        put("ppt/theme/theme1.xml", theme(&self.pal, &self.faces, body_serif));
        put("ppt/slideMasters/slideMaster1.xml", master(&self.pal, &self.faces, body_serif, self.sw, LAYOUTS.len()));
        let mrels: Vec<(String, String, String, bool)> = (0..LAYOUTS.len())
            .map(|k| (format!("rId{}", k + 1), "slideLayout".into(), format!("../slideLayouts/{}", LAYOUTS[k].0), false))
            .chain(std::iter::once((format!("rId{}", LAYOUTS.len() + 1), "theme".into(), "../theme/theme1.xml".into(), false)))
            .collect();
        put("ppt/slideMasters/_rels/slideMaster1.xml.rels", rels(&mrels));
        for k in 0..LAYOUTS.len() {
            put(&format!("ppt/slideLayouts/{}", LAYOUTS[k].0), layout(k, &self.pal, &self.faces, self.sw, self.sh));
            put(&format!("ppt/slideLayouts/_rels/{}.rels", LAYOUTS[k].0), rels(&[("rId1".into(), "slideMaster".into(), "../slideMasters/slideMaster1.xml".into(), false)]));
        }
        if !notes.is_empty() {
            put("ppt/notesMasters/notesMaster1.xml", notes_master(&self.pal, &self.faces));
            put("ppt/notesMasters/_rels/notesMaster1.xml.rels", rels(&[("rId1".into(), "theme".into(), "../theme/theme2.xml".into(), false)]));
            put("ppt/theme/theme2.xml", theme(&self.pal, &self.faces, body_serif));
        }
        let out = std::mem::take(&mut self.out);
        for (k, o) in out.into_iter().enumerate() {
            let i = k + 1;
            let mut r = o.rels;
            if let Some(ns) = &o.notes {
                let id = format!("rId{}", r.len() + 1);
                r.push((id, "notesSlide".into(), format!("../notesSlides/notesSlide{i}.xml"), false));
                put(&format!("ppt/notesSlides/notesSlide{i}.xml"), notes_slide(ns));
                put(
                    &format!("ppt/notesSlides/_rels/notesSlide{i}.xml.rels"),
                    rels(&[("rId1".into(), "notesMaster".into(), "../notesMasters/notesMaster1.xml".into(), false), ("rId2".into(), "slide".into(), format!("../slides/slide{i}.xml"), false)]),
                );
            }
            put(&format!("ppt/slides/slide{i}.xml"), o.xml);
            put(&format!("ppt/slides/_rels/slide{i}.xml.rels"), rels(&r));
        }
        for (name, bytes) in std::mem::take(&mut self.media) {
            files.push((format!("ppt/media/{name}"), bytes));
        }
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).last_modified_time(zip::DateTime::default());
        for (name, bytes) in files {
            z.start_file(name, opts).map_err(|e| format!("could not write the PowerPoint file: {e}"))?;
            z.write_all(&bytes).map_err(|e| format!("could not write the PowerPoint file: {e}"))?;
        }
        let bytes = z.finish().map_err(|e| format!("could not write the PowerPoint file: {e}"))?.into_inner();
        let first = self.first_slide;
        let mut lost = self.lost.take();
        lost.dedup();
        for (code, si, m) in lost {
            let d = Diagnostic::warning(code, format!("slide {}: {m}", si + first));
            self.warnings.push(if code == "N403" { d.help("put it at the top level of the slide to keep it") } else { d });
        }
        Ok((bytes, self.warnings))
    }
}

fn shift(items: &mut [Item], dy: f64) {
    for i in items {
        i.y += dy;
    }
}

/// Frames in the longest animation in a slide (1 if none).
fn frames_in(b: &Block) -> usize {
    let mut n = 1;
    walk(std::slice::from_ref(b), &mut |x| {
        if let BlockKind::Animation { frames, .. } = &x.kind {
            n = n.max(frames.len());
        }
    });
    n
}

fn anim_transition(blocks: &[Block]) -> Transition {
    let mut t = Transition::Fade;
    walk(blocks, &mut |x| {
        if let BlockKind::Animation { transition, .. } = &x.kind {
            t = *transition;
        }
    });
    t
}

fn plain_block(b: &Block) -> String {
    let mut s = String::new();
    walk(std::slice::from_ref(b), &mut |x| match &x.kind {
        BlockKind::Para(v) => {
            s += &plain(v);
            s.push(' ');
        }
        BlockKind::Code { text, .. } => s += text,
        BlockKind::Math { math, number } => {
            s += &math.plain();
            // A diagram in words keeps its number, for references to it.
            if let (Some(n), Some(_)) = (number, math.diagram()) {
                s += &format!(" ({n})");
            }
            s.push(' ');
        }
        _ => {}
    });
    s.trim().to_string()
}

fn notes_text(blocks: &[Block]) -> Vec<String> {
    let mut out = vec![];
    for b in blocks {
        match &b.kind {
            BlockKind::List { items, .. } => {
                for it in items {
                    let t: Vec<String> = it.blocks.iter().map(plain_block).collect();
                    out.push(format!("• {}", t.join(" ")));
                }
            }
            _ => {
                let t = plain_block(b);
                if !t.is_empty() {
                    out.push(t);
                }
            }
        }
    }
    out
}

/// The note, warning and insight marks, the same drawings as on paper.
fn mark(kind: CalloutKind, c: Paint) -> Scene {
    let mut s = Scene { w: 16.0, h: 16.0, ..Default::default() };
    match kind {
        CalloutKind::Note => {
            s.push(Shape::Circle { cx: 8.0, cy: 8.0, r: 6.6 }).stroke(c, 1.6);
            s.push(Shape::Rect { x: 7.2, y: 7.0, w: 1.6, h: 4.6, r: 0.0 }).fill(c);
            s.push(Shape::Rect { x: 7.2, y: 4.2, w: 1.6, h: 1.7, r: 0.0 }).fill(c);
        }
        CalloutKind::Warning => {
            s.push(Shape::Path(vec![Seg::M(8.0, 1.6), Seg::L(15.0, 14.2), Seg::L(1.0, 14.2), Seg::Z])).stroke(c, 1.6);
            s.push(Shape::Rect { x: 7.2, y: 6.0, w: 1.6, h: 4.4, r: 0.0 }).fill(c);
            s.push(Shape::Rect { x: 7.2, y: 11.3, w: 1.6, h: 1.6, r: 0.0 }).fill(c);
        }
        CalloutKind::Insight => {
            s.push(Shape::Path(vec![Seg::M(8.0, 1.0), Seg::L(15.0, 8.0), Seg::L(8.0, 15.0), Seg::L(1.0, 8.0), Seg::Z])).stroke(c, 1.6);
            s.push(Shape::Path(vec![Seg::M(8.0, 5.0), Seg::L(11.0, 8.0), Seg::L(8.0, 11.0), Seg::L(5.0, 8.0), Seg::Z])).fill(c);
        }
    }
    s
}

/// Click-to-reveal: each step fades in on the next click.
fn timing(steps: &[Vec<u32>]) -> String {
    if steps.iter().all(Vec::is_empty) {
        return String::new();
    }
    let mut id = 3;
    let mut clicks = String::new();
    for ids in steps.iter().filter(|v| !v.is_empty()) {
        let outer = id;
        let inner = id + 1;
        id += 2;
        let mut effects = String::new();
        for (k, sp) in ids.iter().enumerate() {
            let node = if k == 0 { "clickEffect" } else { "withEffect" };
            let (e, a, b) = (id, id + 1, id + 2);
            id += 3;
            effects += &format!(
                "<p:par><p:cTn id=\"{e}\" presetID=\"10\" presetClass=\"entr\" presetSubtype=\"0\" fill=\"hold\" grpId=\"0\" nodeType=\"{node}\"><p:stCondLst><p:cond delay=\"0\"/></p:stCondLst><p:childTnLst>\
<p:set><p:cBhvr><p:cTn id=\"{a}\" dur=\"1\" fill=\"hold\"><p:stCondLst><p:cond delay=\"0\"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid=\"{sp}\"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val=\"visible\"/></p:to></p:set>\
<p:animEffect transition=\"in\" filter=\"fade\"><p:cBhvr><p:cTn id=\"{b}\" dur=\"300\"/><p:tgtEl><p:spTgt spid=\"{sp}\"/></p:tgtEl></p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par>"
            );
        }
        clicks += &format!(
            "<p:par><p:cTn id=\"{outer}\" fill=\"hold\"><p:stCondLst><p:cond delay=\"indefinite\"/></p:stCondLst><p:childTnLst><p:par><p:cTn id=\"{inner}\" fill=\"hold\"><p:stCondLst><p:cond delay=\"0\"/></p:stCondLst><p:childTnLst>{effects}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"
        );
    }
    format!(
        "<p:timing><p:tnLst><p:par><p:cTn id=\"1\" dur=\"indefinite\" restart=\"never\" nodeType=\"tmRoot\"><p:childTnLst><p:seq concurrent=\"1\" nextAc=\"seek\"><p:cTn id=\"2\" dur=\"indefinite\" nodeType=\"mainSeq\"><p:childTnLst>{clicks}</p:childTnLst></p:cTn>\
<p:prevCondLst><p:cond evt=\"onPrev\" delay=\"0\"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt=\"onNext\" delay=\"0\"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"
    )
}
