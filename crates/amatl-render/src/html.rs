//! Semantic, self-contained HTML. One file: fonts, images and the small
//! runtime are embedded, and a content security policy forbids everything
//! else, so the page works offline and cannot load or run anything foreign.

use amatl_core::esc::{attr, text};
use amatl_core::fonts::{Font, FONTS};
use amatl_core::ir::*;
use amatl_core::math::mathml;
use amatl_core::meta::Kind;
use amatl_core::theme::{self, Face, Palette, Theme};
use base64::Engine;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

const CSS: &str = include_str!("../assets/amatl.css");
const JS: &str = include_str!("../assets/amatl.js");

/// Drawn widths for charts in articles, with their label sizes. The page
/// shows the widest one that fits, so text never shrinks much below its size.
const ARTS: [(f64, f64); 4] = [(800.0, 14.0), (620.0, 13.5), (480.0, 13.0), (360.0, 12.5)];

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

pub fn render(doc: &Document) -> String {
    let theme = theme::get(&doc.meta.theme);
    let pal = theme.palette(&doc.meta.ink);
    let deck = doc.meta.kind == Kind::Deck;
    let mut w = W { doc, pal, theme, deck, ids: HashMap::new(), used: HashSet::new(), fn_seen: RefCell::new(HashMap::new()), has_math: false, has_code: false, caps: if deck { crate::plan::chart_caps(doc, if doc.meta.four_by_three { 720.0 } else { 960.0 }) } else { HashMap::new() } };
    w.assign_ids();
    let body = if deck { w.deck() } else { w.article() };
    w.has_math = body.contains("<math");
    w.has_code = body.contains("<code");
    w.page(&body)
}

struct W<'a> {
    doc: &'a Document,
    pal: Palette,
    theme: Theme,
    deck: bool,
    /// Heading anchors by source offset.
    ids: HashMap<usize, String>,
    used: HashSet<String>,
    /// How many times each footnote has been referenced so far.
    fn_seen: RefCell<HashMap<usize, usize>>,
    has_math: bool,
    has_code: bool,
    caps: HashMap<usize, f64>,
}

fn slug(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            o.push(c);
        } else if !o.ends_with('-') && !o.is_empty() {
            o.push('-');
        }
        if o.len() > 48 {
            break;
        }
    }
    o.trim_end_matches('-').to_string()
}

impl W<'_> {
    fn assign_ids(&mut self) {
        let mut all = vec![];
        walk(&self.doc.blocks, &mut |b| all.push(b));
        for s in &self.doc.slides {
            walk(&s.blocks, &mut |b| all.push(b));
        }
        for b in &all {
            if let Some(id) = &b.id {
                self.used.insert(id.clone());
            }
        }
        for b in all {
            if let BlockKind::Heading { text: t, .. } = &b.kind {
                if b.id.is_none() {
                    let base = slug(&plain(t));
                    let base = if base.is_empty() { "section".to_string() } else { base };
                    let mut id = base.clone();
                    let mut k = 2;
                    while self.used.contains(&id) {
                        id = format!("{base}-{k}");
                        k += 1;
                    }
                    self.used.insert(id.clone());
                    self.ids.insert(b.span.start, id);
                }
            }
        }
    }

    fn id_of(&self, b: &Block) -> Option<String> {
        b.id.clone().or_else(|| self.ids.get(&b.span.start).cloned())
    }

    fn page(&self, body: &str) -> String {
        let m = &self.doc.meta;
        let script_hash = b64(&Sha256::digest(JS.as_bytes()));
        let mut h = String::with_capacity(body.len() + 600_000);
        let _ = write!(
            h,
            "<!doctype html>\n<html lang=\"{}\" class=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; font-src data:; style-src 'unsafe-inline'; script-src 'sha256-{script_hash}'; base-uri 'none'; form-action 'none'\">\n<meta name=\"generator\" content=\"Amatl {}\">\n<meta name=\"color-scheme\" content=\"{}\">\n<title>{}</title>\n",
            attr(if m.language.is_empty() { "en" } else { &m.language }),
            self.html_classes(),
            env!("CARGO_PKG_VERSION"),
            if self.pal.dark { "dark" } else { "light" },
            text(if m.title.is_empty() { "Untitled" } else { &m.title }),
        );
        if !m.authors.is_empty() {
            let names: Vec<&str> = m.authors.iter().map(|a| a.name.as_str()).collect();
            let _ = writeln!(h, "<meta name=\"author\" content=\"{}\">", attr(&names.join(", ")));
        }
        if !m.keywords.is_empty() {
            let _ = writeln!(h, "<meta name=\"keywords\" content=\"{}\">", attr(&m.keywords.join(", ")));
        }
        h += "<style>\n";
        h += &self.font_faces();
        h += &self.tokens();
        h += CSS;
        h += "</style>\n</head>\n<body>\n";
        h += body;
        h += "<script>";
        h += JS;
        h += "</script>\n</body>\n</html>\n";
        h
    }

    fn html_classes(&self) -> String {
        let mut c = vec![format!("theme-{}", self.theme.name)];
        if self.theme.justify {
            c.push("justify".into());
        }
        if self.theme.hang_numbers {
            c.push("hang".into());
        }
        c.join(" ")
    }

    fn font_faces(&self) -> String {
        let serif = self.theme.body == Face::Serif || self.theme.heading == Face::Serif;
        let mut s = String::new();
        for f in FONTS {
            let want = match f.font {
                Font::Serif | Font::SerifItalic | Font::SerifBold | Font::SerifBoldItalic => serif || self.has_math,
                Font::Math => self.has_math,
                Font::Mono => self.has_code,
                Font::Display => self.theme.heading == Face::Sans || self.deck,
                _ => true,
            };
            if !want {
                continue;
            }
            let _ = writeln!(
                s,
                "@font-face{{font-family:\"{}\";src:url(data:font/woff2;base64,{}) format(\"woff2\");font-weight:{};font-style:{};font-display:block}}",
                f.family,
                b64(f.web),
                f.weight,
                if f.italic { "italic" } else { "normal" }
            );
        }
        s
    }

    fn tokens(&self) -> String {
        let p = &self.pal;
        let serif = "\"XCharter\",\"Charter\",\"Bitstream Charter\",\"Iowan Old Style\",Georgia,serif";
        let sans = "\"Archivo\",\"Helvetica Neue\",Arial,sans-serif";
        let (body, size) = match self.theme.body {
            Face::Serif => (serif, "1.125rem"),
            Face::Sans => (sans, "1.0625rem"),
        };
        let (heading, hw) = match self.theme.heading {
            Face::Serif => (serif, 700),
            Face::Sans => (sans, 600),
        };
        let (display, dw) = match self.theme.heading {
            Face::Serif if !self.deck => (serif.to_string(), 700),
            _ => (format!("\"Archivo SemiExpanded\",{sans}"), 600),
        };
        let (aspect, ar, gw, page) =
            if self.doc.meta.four_by_three { ("4/3", "1.3333", 720, "7.5in 5.625in") } else { ("16/9", "1.7778", 960, "10in 5.625in") };
        let mut s = format!(
            ":root{{--paper:{};--ink:{};--muted:{};--line:{};--wash:{};--accent:{};--fill:{};--on-fill:{};--warn:{};--s1:{};--s2:{};--s3:{};--s4:{};--s5:{};--scheme:{};--body:{body};--heading:{heading};--heading-weight:{hw};--display:{display};--display-weight:{dw};--sans:{sans};--mono:\"Chivo Mono\",ui-monospace,Menlo,Consolas,monospace;--math:\"XCharter Math\",\"STIX Two Math\",math;--size:{size};--lh:1.56;--measure:36rem;--nums:normal;--surround:{};--aspect:{aspect};--ar:{ar};--grid-w:{gw};--dur:320ms}}\n",
            p.paper.css(),
            p.ink.css(),
            p.muted.css(),
            p.line.css(),
            p.wash.css(),
            p.accent.css(),
            p.fill.css(),
            p.on_fill.css(),
            p.warn.css(),
            p.series[0].css(),
            p.series[1].css(),
            p.series[2].css(),
            p.series[3].css(),
            p.series[4].css(),
            if p.dark { "dark" } else { "light" },
            p.wash.css(),
        );
        if self.deck {
            let _ = writeln!(s, "@media print{{@page{{size:{page};margin:0}}.slide{{width:100%!important;height:100vh!important;aspect-ratio:auto!important}}}}");
            s += ".js .present{background:#0b0f11}\n";
        } else {
            s += "@media print{@page{size:";
            s += if self.doc.meta.page == amatl_core::meta::Page::Letter { "letter" } else { "A4" };
            s += ";margin:22mm 20mm}}\n";
        }
        s
    }

    // ---------------------------------------------------------------- article

    fn article(&mut self) -> String {
        let doc = self.doc;
        let mut o = String::from("<a class=\"skip\" href=\"#main\">Skip to content</a>\n<main class=\"doc\" id=\"main\">\n");
        o += &self.title_block("header");
        if doc.meta.toc {
            o += &self.toc();
        }
        let mut body = String::new();
        self.blocks(&doc.blocks, &mut body);
        o += &body;
        o += &self.endnotes();
        o += "</main>\n";
        o
    }

    fn title_block(&self, tag: &str) -> String {
        let m = &self.doc.meta;
        if m.title.is_empty() {
            return String::new();
        }
        let mut o = format!("<{tag} class=\"top\">\n<h1 class=\"title\">{}</h1>\n", text(&m.title));
        if !m.subtitle.is_empty() {
            let _ = writeln!(o, "<p class=\"sub\">{}</p>", text(&m.subtitle));
        }
        o += "<div class=\"register\" aria-hidden=\"true\"></div>\n";
        if !m.authors.is_empty() {
            o += "<p class=\"byline\">";
            for (i, a) in m.authors.iter().enumerate() {
                if i > 0 {
                    o += if i + 1 == m.authors.len() { " and " } else { ", " };
                }
                o += &text(&a.name);
                if !a.affiliation.is_empty() {
                    let _ = write!(o, " <span class=\"aff\">({})</span>", text(&a.affiliation));
                }
            }
            o += "</p>\n";
        }
        if !m.date.is_empty() {
            let _ = writeln!(o, "<p class=\"date\">{}</p>", text(&m.date));
        }
        let _ = writeln!(o, "</{tag}>");
        o
    }

    fn toc(&self) -> String {
        let mut items: Vec<(u8, String, String, String)> = vec![];
        for b in &self.doc.blocks {
            if let BlockKind::Heading { level, text: t, number, .. } = &b.kind {
                if *level <= 2 {
                    items.push((*level, number.clone().unwrap_or_default(), self.inl(t), self.id_of(b).unwrap_or_default()));
                }
            }
        }
        if items.is_empty() {
            return String::new();
        }
        let mut o = String::from("<nav class=\"toc\" aria-labelledby=\"toc-h\">\n<p class=\"lab\" id=\"toc-h\">Contents</p>\n<ol>");
        let mut open_sub = false;
        for (i, (lvl, num, t, id)) in items.iter().enumerate() {
            if *lvl == 2 && !open_sub && i > 0 {
                o += "<ol>";
                open_sub = true;
            } else if *lvl == 1 && open_sub {
                o += "</ol></li>";
                open_sub = false;
            } else if i > 0 {
                o += "</li>";
            }
            let n = if num.is_empty() { String::new() } else { format!("<span class=\"num\">{num}</span>") };
            let _ = write!(o, "<li><a href=\"#{}\">{n}<span>{t}</span></a>", attr(id));
        }
        if open_sub {
            o += "</ol>";
        }
        o += "</li></ol>\n</nav>\n";
        o
    }

    /// The body of footnote `n`, rendered with a fresh writer state for ids.
    fn footnote(&self, n: usize) -> Option<String> {
        let f = self.doc.footnotes.get(self.doc.footnote_order.get(n.checked_sub(1)?)?)?;
        let mut inner = String::new();
        let mut sub = W {
            doc: self.doc,
            pal: self.pal.clone(),
            theme: self.theme.clone(),
            deck: self.deck,
            ids: self.ids.clone(),
            used: HashSet::new(),
            fn_seen: RefCell::new(HashMap::new()),
            has_math: false,
            has_code: false,
            caps: HashMap::new(),
        };
        sub.blocks(&f.body, &mut inner);
        Some(inner)
    }

    fn endnotes(&self) -> String {
        let d = self.doc;
        if d.footnote_order.is_empty() {
            return String::new();
        }
        let mut o = String::from("<section class=\"notes\" aria-labelledby=\"notes-h\">\n<h2 id=\"notes-h\">Notes</h2>\n<ol>\n");
        // Footnote bodies are rendered with a fresh writer state for ids.
        for n in 1..=d.footnote_order.len() {
            let Some(inner) = self.footnote(n) else { continue };
            let back = format!(" <a class=\"back\" href=\"#fnref-{n}-1\">Back</a>");
            // Put the back link inside the last paragraph when there is one.
            let inner = match inner.rfind("</p>") {
                Some(p) if inner[p..].trim() == "</p>" => format!("{}{back}</p>", &inner[..p]),
                _ => format!("{inner}<p>{back}</p>"),
            };
            let _ = writeln!(o, "<li id=\"fn-{n}\">{inner}</li>");
        }
        o += "</ol>\n</section>\n";
        o
    }

    // ----------------------------------------------------------------- blocks

    fn blocks(&mut self, bs: &[Block], o: &mut String) {
        for b in bs {
            self.block(b, o);
        }
    }

    fn idattr(&self, b: &Block) -> String {
        match self.id_of(b) {
            Some(id) => format!(" id=\"{}\"", attr(&id)),
            None => String::new(),
        }
    }

    fn caption(&self, label: &str, number: &Option<String>, cap: &[Inline]) -> String {
        if number.is_none() && cap.is_empty() {
            return String::new();
        }
        let mut s = String::from("<figcaption>");
        if let Some(n) = number {
            let _ = write!(s, "<span class=\"lab\">{label} {n}.</span>");
        }
        s += &self.inl(cap);
        s += "</figcaption>";
        s
    }

    fn block(&mut self, b: &Block, o: &mut String) {
        let id = self.idattr(b);
        match &b.kind {
            BlockKind::Heading { level, text: t, number, .. } => {
                let tag = (*level + 1).min(5);
                let n = match number {
                    Some(n) => format!("<span class=\"num\">{n}</span>"),
                    None => String::new(),
                };
                let _ = writeln!(o, "<h{tag}{id}>{n}{}</h{tag}>", self.inl(t));
            }
            BlockKind::Para(v) => {
                let _ = writeln!(o, "<p>{}</p>", self.inl(v));
            }
            BlockKind::List { start, items } => {
                let (open, close) = match start {
                    Some(1) => ("<ol>".to_string(), "</ol>"),
                    Some(n) => (format!("<ol start=\"{n}\">"), "</ol>"),
                    None => ("<ul>".to_string(), "</ul>"),
                };
                o.push_str(&open);
                for it in items {
                    o.push_str("<li>");
                    match it.blocks.as_slice() {
                        [Block { kind: BlockKind::Para(v), .. }] => o.push_str(&self.inl(v)),
                        bs => {
                            let mut inner = String::new();
                            self.blocks(bs, &mut inner);
                            o.push_str(&inner);
                        }
                    }
                    o.push_str("</li>");
                }
                o.push_str(close);
                o.push('\n');
            }
            BlockKind::Quote(v) => {
                o.push_str("<blockquote>");
                self.blocks(v, o);
                o.push_str("</blockquote>\n");
            }
            BlockKind::Code { lang, text: t } => {
                let cls = if lang.is_empty() { String::new() } else { format!(" class=\"language-{}\"", attr(lang)) };
                let _ = writeln!(o, "<pre{id}><code{cls}>{}</code></pre>", text(t));
            }
            BlockKind::Math { math, number } => {
                let n = match number {
                    Some(n) => format!("<span class=\"eqn\">({n})</span>"),
                    None => String::new(),
                };
                let body = match math.diagram() {
                    Some(c) => {
                        let d = crate::cd::drawing(c);
                        crate::cd::html(c, &d, if self.deck { crate::cd::slide_scale(&d) } else { 1.0 })
                    }
                    None => mathml::write(math, true),
                };
                let _ = writeln!(o, "<div class=\"eq\"{id}>{body}{n}</div>");
            }
            BlockKind::Image { asset, alt, caption, number, width } => {
                let style = match width {
                    Some(w) => format!(" style=\"width:{:.1}%\"", w * 100.0),
                    None => String::new(),
                };
                let _ = writeln!(
                    o,
                    "<figure{id}><img src=\"data:{};base64,{}\" alt=\"{}\" width=\"{}\" height=\"{}\"{style}>{}</figure>",
                    asset.format.mime(),
                    b64(&asset.bytes),
                    attr(alt),
                    asset.width.round(),
                    asset.height.round(),
                    self.caption("Figure", number, caption)
                );
            }
            BlockKind::Figure { body, caption, alt, number } => {
                let aria = if alt.is_empty() { String::new() } else { format!(" aria-label=\"{}\"", attr(alt)) };
                let _ = write!(o, "<figure{id}{aria}>");
                self.blocks(body, o);
                let _ = writeln!(o, "{}</figure>", self.caption("Figure", number, caption));
            }
            BlockKind::Table { table, caption, number } => {
                let t = self.table(table);
                if number.is_none() && caption.is_empty() {
                    let _ = writeln!(o, "<div class=\"scroll\"{id}>{t}</div>");
                } else {
                    let _ = writeln!(o, "<figure class=\"tbl\"{id}>{}<div class=\"scroll\">{t}</div></figure>", self.caption("Table", number, caption));
                }
            }
            BlockKind::Visual { visual, caption, number } => self.visual(visual, caption, number, &id, o),
            BlockKind::Theorem { kind, title, body, number } => self.theorem(*kind, title, body, number, &id, o),
            BlockKind::Callout { kind, title, body } => {
                let (cls, mark) = match kind {
                    CalloutKind::Note => ("note", "<svg viewBox=\"0 0 16 16\" aria-hidden=\"true\"><circle cx=\"8\" cy=\"8\" r=\"6.6\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\"/><rect x=\"7.2\" y=\"7\" width=\"1.6\" height=\"4.6\" fill=\"currentColor\"/><rect x=\"7.2\" y=\"4.2\" width=\"1.6\" height=\"1.7\" fill=\"currentColor\"/></svg>"),
                    CalloutKind::Warning => ("warning", "<svg viewBox=\"0 0 16 16\" aria-hidden=\"true\"><path d=\"M8 1.6 15 14.2H1Z\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linejoin=\"round\"/><rect x=\"7.2\" y=\"6\" width=\"1.6\" height=\"4.4\" fill=\"currentColor\"/><rect x=\"7.2\" y=\"11.3\" width=\"1.6\" height=\"1.6\" fill=\"currentColor\"/></svg>"),
                    CalloutKind::Insight => ("insight", "<svg viewBox=\"0 0 16 16\" aria-hidden=\"true\"><path d=\"M8 1 15 8 8 15 1 8Z\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linejoin=\"round\"/><path d=\"M8 5 11 8 8 11 5 8Z\" fill=\"currentColor\"/></svg>"),
                };
                let word = kind.word();
                let t = if title.is_empty() { String::new() } else { format!(": {}", self.inl(title)) };
                let _ = write!(o, "<aside class=\"callout {cls}\"{id} aria-label=\"{word}\"><p class=\"lab\">{mark}<span>{word}{t}</span></p>");
                self.blocks(body, o);
                o.push_str("</aside>\n");
            }
            BlockKind::Abstract(v) => {
                let _ = write!(o, "<section class=\"abstract\"{id} aria-labelledby=\"abstract-h\"><p class=\"lab\" id=\"abstract-h\">Abstract</p>");
                self.blocks(v, o);
                o.push_str("</section>\n");
            }
            BlockKind::Animation { .. } => self.animation(b, o),
            BlockKind::Reveal(v) => {
                let cls = if self.deck { "step" } else { "reveal" };
                let _ = write!(o, "<div class=\"{cls}\">");
                self.blocks(v, o);
                o.push_str("</div>\n");
            }
            BlockKind::Columns { ratio, cols } => {
                let tpl: Vec<String> = ratio.iter().map(|r| format!("{}fr", r)).collect();
                let _ = write!(o, "<div class=\"colwrap\" style=\"grid-template-columns:{}\">", tpl.join(" "));
                for c in cols {
                    o.push_str("<div>");
                    self.blocks(c, o);
                    o.push_str("</div>");
                }
                o.push_str("</div>\n");
            }
            BlockKind::Notes(_) => {}
            BlockKind::Bibliography => o.push_str(&self.bibliography()),
            BlockKind::AppendixStart => o.push_str("<hr class=\"appendix-mark\" aria-hidden=\"true\">\n"),
            BlockKind::PageBreak => o.push_str("<div class=\"pb\" aria-hidden=\"true\"></div>\n"),
            BlockKind::Rule => o.push_str("<hr>\n"),
        }
    }

    fn table(&self, t: &amatl_core::data::Table) -> String {
        use amatl_core::data::Align;
        let cls = |i: usize| match t.align.get(i) {
            Some(Align::Right) => " class=\"r\"",
            Some(Align::Center) => " class=\"c\"",
            _ => "",
        };
        let mut s = String::from("<table>");
        if !t.head.is_empty() {
            s += "<thead><tr>";
            for (i, c) in t.head.iter().enumerate() {
                let _ = write!(s, "<th scope=\"col\"{}>{}</th>", cls(i), self.inl(c));
            }
            s += "</tr></thead>";
        }
        s += "<tbody>";
        for r in &t.rows {
            s += "<tr>";
            for (i, c) in r.iter().enumerate() {
                let _ = write!(s, "<td{}>{}</td>", cls(i), self.inl(c));
            }
            s += "</tr>";
        }
        s += "</tbody></table>";
        s
    }

    fn visual(&mut self, v: &Visual, caption: &[Inline], number: &Option<String>, id: &str, o: &mut String) {
        let cap = self.caption("Figure", number, caption);
        if let Some(d) = &v.diagram {
            let svg = d.draw(760.0, 15.0).svg(&self.pal, true, &format!("v{}", v.uid));
            let _ = writeln!(o, "<figure class=\"diagram\"{id}>{svg}{cap}</figure>");
            return;
        }
        let Some(c) = &v.chart else { return };
        let wide = if self.deck { "" } else { " wide" };
        let _ = write!(o, "<figure class=\"chart{wide}\"{id}>");
        if self.deck {
            let s = c.draw(832.0, Some(self.slide_chart_h(c, v.uid)), 17.0);
            let _ = write!(o, "<div class=\"art\">{}</div>", s.svg(&self.pal, true, &format!("v{}", v.uid)));
        } else {
            for (k, (w, size)) in ARTS.iter().enumerate() {
                let s = c.draw(*w, None, *size);
                let _ = write!(o, "<div class=\"art a{}\">{}</div>", k + 1, s.svg(&self.pal, true, &format!("v{}a{}", v.uid, k + 1)));
            }
        }
        o.push_str(&cap);
        if let Some(t) = v.data() {
            let _ = write!(o, "<details class=\"data\"><summary>Data</summary><div class=\"scroll\">{}</div></details>", self.table(&t));
        }
        o.push_str("</figure>\n");
    }

    fn slide_chart_h(&self, c: &amatl_core::chart::Chart, uid: usize) -> f64 {
        (832.0 * c.spec.aspect).min(self.caps.get(&uid).copied().unwrap_or(330.0))
    }

    fn theorem(&mut self, kind: TheoremKind, title: &[Inline], body: &[Block], number: &Option<String>, id: &str, o: &mut String) {
        let proof = kind == TheoremKind::Proof;
        let mut cls = String::from("thm");
        if kind.italic_body() {
            cls += " it";
        }
        if proof {
            cls += " proof";
        }
        let mut lab = format!("<span class=\"lab\">{}", kind.word());
        if let Some(n) = number {
            let _ = write!(lab, " {n}");
        }
        if !title.is_empty() {
            let _ = write!(lab, "</span> <span class=\"ttl\">({})</span><span class=\"lab\">.</span>", self.inl(title));
        } else {
            lab += ".</span>";
        }
        let _ = write!(o, "<div class=\"{cls}\"{id}>");
        let mut inner = String::new();
        match body.split_first() {
            Some((Block { kind: BlockKind::Para(v), .. }, rest)) => {
                let _ = writeln!(inner, "<p>{lab} {}</p>", self.inl(v));
                self.blocks(rest, &mut inner);
            }
            _ => {
                let _ = writeln!(inner, "<p>{lab}</p>");
                self.blocks(body, &mut inner);
            }
        }
        if proof {
            let qed = "<span class=\"qed\" aria-label=\"End of proof\">∎</span>";
            match inner.rfind("</p>") {
                Some(p) if inner[p..].trim() == "</p>" => inner = format!("{}{qed}</p>\n", &inner[..p]),
                _ => inner += &format!("<p>{qed}</p>\n"),
            }
        }
        o.push_str(&inner);
        o.push_str("</div>\n");
    }

    fn animation(&mut self, b: &Block, o: &mut String) {
        let BlockKind::Animation { title, caption, frames, transition, duration_ms, autoplay, hold_ms, print, number, uid } = &b.kind else { return };
        let id = self.id_of(b).unwrap_or_else(|| format!("anim-{uid}"));
        let t = match transition {
            Transition::None => "none",
            Transition::Fade => "fade",
            Transition::Slide => "slide",
            Transition::Highlight => "highlight",
            Transition::Morph => "morph",
        };
        let label = if title.is_empty() { "Animation".to_string() } else { title.clone() };
        let n = frames.len();
        let _ = write!(
            o,
            "<figure class=\"anim\" id=\"{}\" data-transition=\"{t}\" data-duration=\"{duration_ms}\" data-hold=\"{hold_ms}\" data-autoplay=\"{autoplay}\" data-print=\"{}\" tabindex=\"0\" role=\"group\" aria-roledescription=\"animation\" aria-label=\"{}, {n} steps\" style=\"--dur:{duration_ms}ms\"><div class=\"stage\">",
            attr(&id),
            if *print == PrintPolicy::Final { "final" } else { "all" },
            attr(&label),
        );
        for (k, f) in frames.iter().enumerate() {
            let ft = if f.title.is_empty() { String::new() } else { format!(" {}", text(&f.title)) };
            let _ = write!(o, "<section class=\"frame\" aria-label=\"Step {} of {n}\"><p class=\"ftitle\"><span class=\"k\">{}/{n}</span>{ft}</p>", k + 1, k + 1);
            self.blocks(&f.blocks, o);
            o.push_str("</section>");
        }
        o.push_str("</div><div class=\"ctl\"><button class=\"back\" type=\"button\">Back</button><button class=\"play\" type=\"button\" aria-pressed=\"false\">Play</button><button class=\"next\" type=\"button\">Next</button><span class=\"tally\" aria-hidden=\"true\">");
        for _ in 0..n {
            o.push_str("<i></i>");
        }
        let _ = write!(o, "</span><span class=\"count\" aria-live=\"polite\">1 / {n}</span></div>");
        o.push_str(&self.caption("Figure", number, caption));
        o.push_str("</figure>\n");
    }

    fn bibliography(&self) -> String {
        let d = self.doc;
        if d.bibliography.is_empty() {
            return String::new();
        }
        let num = d.numeric_citations;
        let mut o = format!("<section class=\"refs\" id=\"references\" aria-labelledby=\"refs-h\">\n<h2 id=\"refs-h\">References</h2>\n<ol class=\"bib{}\" role=\"list\">\n", if num { " numeric" } else { "" });
        for it in &d.bibliography {
            if num {
                let _ = writeln!(o, "<li id=\"ref-{}\"><span class=\"ff\">{}</span><span>{}</span></li>", attr(&it.key), self.inl(&it.first_field), self.inl(&it.content));
            } else {
                let _ = writeln!(o, "<li id=\"ref-{}\">{}</li>", attr(&it.key), self.inl(&it.content));
            }
        }
        o += "</ol>\n</section>\n";
        o
    }

    // ---------------------------------------------------------------- inlines

    fn inl(&self, v: &[Inline]) -> String {
        let mut s = String::new();
        for i in v {
            self.inline(i, &mut s);
        }
        s
    }

    fn inline(&self, i: &Inline, s: &mut String) {
        match i {
            Inline::Text(t) => s.push_str(&text(t)),
            Inline::Emph(v) => {
                let _ = write!(s, "<em>{}</em>", self.inl(v));
            }
            Inline::Strong(v) => {
                let _ = write!(s, "<strong>{}</strong>", self.inl(v));
            }
            Inline::Strike(v) => {
                let _ = write!(s, "<s>{}</s>", self.inl(v));
            }
            Inline::Sup(v) => {
                let _ = write!(s, "<sup>{}</sup>", self.inl(v));
            }
            Inline::SmallCaps(v) => {
                let _ = write!(s, "<span class=\"sc\">{}</span>", self.inl(v));
            }
            Inline::Span(v) => s.push_str(&self.inl(v)),
            Inline::Code(t) => {
                let _ = write!(s, "<code>{}</code>", text(t));
            }
            Inline::Math(m) => s.push_str(&mathml::write(m, false)),
            Inline::Link { href, body } => {
                let h = match href.strip_prefix("doi:") {
                    Some(d) => format!("https://doi.org/{d}"),
                    None => href.clone(),
                };
                let _ = write!(s, "<a href=\"{}\">{}</a>", attr(&h), self.inl(body));
            }
            Inline::Ref { target, text: t } => {
                let _ = write!(s, "<a class=\"xref\" href=\"#{}\">{}</a>", attr(target), text(t));
            }
            Inline::Pending { raw, .. } => {
                let _ = write!(s, "[{}]", text(raw));
            }
            // A link only to an entry the page lists: a source cited only in
            // speaker notes is left off the References.
            Inline::Cite { keys, body } => match keys.first().filter(|k| self.doc.bibliography.iter().any(|b| &b.key == *k)) {
                Some(k) => {
                    let _ = write!(s, "<a class=\"cite\" href=\"#ref-{}\">{}</a>", attr(k), self.inl(body));
                }
                None => s.push_str(&self.inl(body)),
            },
            Inline::Footnote { number, .. } => {
                if *number == 0 {
                    return;
                }
                let k = {
                    let mut m = self.fn_seen.borrow_mut();
                    let e = m.entry(*number).or_insert(0);
                    *e += 1;
                    *e
                };
                let _ = write!(s, "<sup class=\"fn\" id=\"fnref-{number}-{k}\"><a href=\"#fn-{number}\" aria-label=\"Note {number}\">{number}</a></sup>");
            }
            Inline::Image { asset, alt } => {
                let a = &asset.0;
                let _ = write!(s, "<img src=\"data:{};base64,{}\" alt=\"{}\">", a.format.mime(), b64(&a.bytes), attr(alt));
            }
            Inline::SoftBreak => s.push('\n'),
            Inline::HardBreak => s.push_str("<br>\n"),
        }
    }

    // ------------------------------------------------------------------- deck

    fn deck(&mut self) -> String {
        let doc = self.doc;
        let total = doc.slides.len() + usize::from(doc.meta.title_slide && !doc.meta.title.is_empty());
        let mut o = format!(
            "<main class=\"deck\" id=\"main\" data-title=\"{}\" aria-label=\"Slides\">\n",
            attr(if doc.meta.title.is_empty() { "Slides" } else { &doc.meta.title })
        );
        let mut n = 0;
        let foot_title = text(&doc.meta.title);
        if doc.meta.title_slide && !doc.meta.title.is_empty() {
            n += 1;
            let _ = write!(o, "<section class=\"slide L-title on\" id=\"s{n}\" aria-roledescription=\"slide\" aria-label=\"Slide {n} of {total}\"><div class=\"in\">");
            o += &self.title_block("div").replacen("<h1 class=\"title\">", "<h1>", 1);
            o += "</div></section>\n";
        }
        for s in &doc.slides {
            n += 1;
            let layout = match s.layout {
                SlideLayout::Title => "L-title",
                SlideLayout::Section => "L-section",
                SlideLayout::Content => "L-content",
                SlideLayout::Statement => "L-statement",
                SlideLayout::Figure => "L-figure",
            };
            let sid = s.id.clone().unwrap_or_else(|| format!("s{n}"));
            let _ = write!(o, "<section class=\"slide {layout}\" id=\"{}\" aria-roledescription=\"slide\" aria-label=\"Slide {n} of {total}\"><div class=\"in\">", attr(&sid));
            let seen: HashSet<usize> = self.fn_seen.borrow().keys().copied().collect();
            if !s.title.is_empty() {
                if s.layout == SlideLayout::Title {
                    let _ = write!(o, "<h1>{}</h1>", self.inl(&s.title));
                } else {
                    let _ = write!(o, "<h2>{}</h2>", self.inl(&s.title));
                }
            }
            if !s.blocks.is_empty() {
                let mut body = String::new();
                self.blocks(&s.blocks, &mut body);
                let only_visual = s.blocks.len() == 1
                    && matches!(s.blocks[0].kind, BlockKind::Visual { .. } | BlockKind::Image { .. } | BlockKind::Math { .. } | BlockKind::Animation { .. } | BlockKind::Figure { .. });
                if only_visual {
                    let _ = write!(o, "<div class=\"body\"><div class=\"fill\">{body}</div></div>");
                } else {
                    let _ = write!(o, "<div class=\"body\">{body}</div>");
                }
            }
            // Footnotes first cited on this slide sit at its foot, as in the
            // PDF and PowerPoint.
            let mut here: Vec<usize> = self.fn_seen.borrow().keys().copied().filter(|k| !seen.contains(k)).collect();
            here.sort_unstable();
            if !here.is_empty() {
                o += "<ol class=\"slide-fns\">";
                for k in here {
                    if let Some(body) = self.footnote(k) {
                        let body = body.strip_prefix("<p>").and_then(|b| b.strip_suffix("</p>\n").or_else(|| b.strip_suffix("</p>"))).unwrap_or(&body).to_string();
                        let _ = write!(o, "<li value=\"{k}\">{body}</li>");
                    }
                }
                o += "</ol>";
            }
            if s.layout != SlideLayout::Title {
                let _ = write!(o, "<p class=\"foot\"><span>{foot_title}</span><span>{n}</span></p>");
            }
            o += "</div>";
            if !s.notes.is_empty() {
                let mut notes = String::new();
                self.blocks(&s.notes, &mut notes);
                let _ = write!(o, "<template class=\"slide-notes-src\">{notes}</template></section>\n<details class=\"slide-notes\"><summary>Speaker notes</summary>{notes}</details>\n");
            } else {
                o += "</section>\n";
            }
        }
        let (panel, button) = if doc.meta.notes {
            ("<div class=\"notes-panel\" aria-live=\"polite\" aria-label=\"Speaker notes\"></div>\n", "<button class=\"shownotes\" type=\"button\" aria-pressed=\"false\">Notes</button>")
        } else {
            ("", "")
        };
        let _ = writeln!(o, "</main>\n{panel}<nav class=\"deckbar\" aria-label=\"Deck controls\"><button class=\"mode\" type=\"button\">All slides</button>{button}</nav>");
        let fns = self.endnotes();
        if !fns.is_empty() {
            o += &fns.replace("class=\"notes\"", "class=\"notes doc\"");
        }
        o
    }
}

