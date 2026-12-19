//! Numbering, labels, cross-references, citations and footnotes.

use crate::assets::{self, Loader};
use crate::cite::{self, Cited};
use crate::diag::{suggest, Diagnostic, Diags, Span};
use crate::ir::*;
use crate::meta::{Kind, Numbering};
use std::collections::BTreeMap;

/// Prefixes that mark a cross-reference rather than a citation key.
pub const PREFIXES: &[&str] = &[
    "fig", "tbl", "eq", "sec", "app", "thm", "lem", "prop", "cor", "def", "ex", "rem", "slide",
];

#[derive(Default)]
struct Counters {
    sec: [usize; 3],
    appendix: Option<usize>,
    fig: usize,
    tbl: usize,
    eq: usize,
    thm: usize,
}

impl Counters {
    fn chapter(&self) -> String {
        match self.appendix {
            Some(a) => letter(a),
            None => self.sec[0].to_string(),
        }
    }
}

fn letter(n: usize) -> String {
    let mut s = String::new();
    let mut n = n.max(1);
    loop {
        s.insert(0, (b'A' + ((n - 1) % 26) as u8) as char);
        n = (n - 1) / 26;
        if n == 0 {
            break;
        }
    }
    s
}

pub fn resolve(doc: &mut Document, loader: &dyn Loader, diags: &Diags) {
    number(doc, diags);
    footnotes(doc, diags);
    references(doc, loader, diags);
}

fn number(doc: &mut Document, diags: &Diags) {
    let numbering = doc.meta.numbering;
    let deck = doc.meta.kind == Kind::Deck;
    let by_section = numbering == Numbering::Section && !deck;
    let mut c = Counters::default();
    let mut labels: BTreeMap<String, Label> = BTreeMap::new();
    let add = |id: &Option<String>, kind: LabelKind, num: &str, span: &Span, labels: &mut BTreeMap<String, Label>| {
        if let Some(id) = id {
            if let Some(prev) = labels.get(id) {
                diags.push(
                    Diagnostic::error("N103", format!("the label `{id}` is used twice"))
                        .at(span.clone())
                        .help(format!("it was first given to {} {}", prev.kind.word(), prev.number)),
                );
                return;
            }
            labels.insert(id.clone(), Label { kind, number: num.to_string(), span: span.clone(), title: String::new() });
        }
    };
    let mut in_appendix = false;
    let mut f = |b: &mut Block, c: &mut Counters, labels: &mut BTreeMap<String, Label>| {
        let fig_num = |c: &mut Counters, n: usize| if by_section { format!("{}.{n}", c.chapter()) } else { n.to_string() };
        let span = b.span.clone();
        let id = b.id.clone();
        match &mut b.kind {
            BlockKind::AppendixStart => {
                in_appendix = true;
                c.appendix = Some(0);
                c.sec = [0; 3];
            }
            BlockKind::Heading { level, number, appendix, unnumbered, text, .. } => {
                *appendix = in_appendix;
                if deck || numbering == Numbering::None || *level > 3 || *unnumbered {
                    add(&id, LabelKind::Section, "", &span, labels);
                    if let Some(l) = id.as_ref().and_then(|i| labels.get_mut(i)) {
                        l.title = crate::ir::plain(text);
                    }
                    return;
                }
                let l = (*level - 1) as usize;
                // An appendix that opens with a subsection counts as
                // Appendix A, and the next top-level heading is B, so no two
                // headings share a number.
                if l > 0 && in_appendix && c.appendix == Some(0) {
                    c.appendix = Some(1);
                }
                if l == 0 && in_appendix {
                    c.appendix = Some(c.appendix.unwrap_or(0) + 1);
                } else {
                    c.sec[l] += 1;
                }
                for k in l + 1..3 {
                    c.sec[k] = 0;
                }
                if l == 0 && by_section {
                    c.fig = 0;
                    c.tbl = 0;
                    c.eq = 0;
                    c.thm = 0;
                }
                let mut parts = vec![c.chapter()];
                for k in 1..=l {
                    parts.push(c.sec[k].to_string());
                }
                let n = parts.join(".");
                *number = Some(n.clone());
                let kind = if in_appendix { LabelKind::Appendix } else { LabelKind::Section };
                add(&id, kind, &n, &span, labels);
            }
            BlockKind::Image { number, caption, .. } | BlockKind::Visual { number, caption, .. } | BlockKind::Animation { number, caption, .. } | BlockKind::Figure { number, caption, .. } => {
                if caption.is_empty() && id.is_none() {
                    return;
                }
                c.fig += 1;
                let n = fig_num(c, c.fig);
                *number = Some(n.clone());
                add(&id, LabelKind::Figure, &n, &span, labels);
            }
            BlockKind::Table { number, caption, .. } => {
                if caption.is_empty() && id.is_none() {
                    return;
                }
                c.tbl += 1;
                let n = fig_num(c, c.tbl);
                *number = Some(n.clone());
                add(&id, LabelKind::Table, &n, &span, labels);
            }
            BlockKind::Math { number, .. } => {
                if id.is_none() {
                    return;
                }
                c.eq += 1;
                let n = fig_num(c, c.eq);
                *number = Some(n.clone());
                add(&id, LabelKind::Equation, &n, &span, labels);
            }
            BlockKind::Theorem { kind, number, .. } => {
                if *kind == TheoremKind::Proof {
                    if id.is_some() {
                        diags.push(Diagnostic::warning("N119", "proofs are not numbered, so this label cannot be referenced").at(span));
                    }
                    return;
                }
                c.thm += 1;
                let n = fig_num(c, c.thm);
                *number = Some(n.clone());
                add(&id, LabelKind::Theorem(*kind), &n, &span, labels);
            }
            _ => {
                if let Some(i) = &id {
                    diags.push(
                        Diagnostic::warning("N119", format!("`{i}` labels something that has no number"))
                            .at(span)
                            .help("labels go on headings, figures, tables, charts, equations and theorems"),
                    );
                }
            }
        }
    };
    if deck {
        // A reference names the slide by the number in its footer, which
        // counts the title slide when there is one.
        let first = doc.meta.first_slide_number();
        for (i, s) in doc.slides.iter_mut().enumerate() {
            s.number = i + 1;
            if let Some(id) = &s.id {
                add(&Some(id.clone()), LabelKind::Slide, &(i + first).to_string(), &s.span, &mut labels);
            }
            walk_mut(&mut s.blocks, &mut |b| f(b, &mut c, &mut labels));
        }
    } else {
        walk_mut(&mut doc.blocks, &mut |b| f(b, &mut c, &mut labels));
    }
    doc.labels = labels;
    let mut unseen = |b: &Block| {
        if let Some(i) = &b.id {
            diags.push(Diagnostic::warning("N119", format!("`{i}` cannot be referenced: nothing in a footnote or speaker notes is numbered")).at(b.span.clone()));
        }
    };
    doc.footnotes.values().for_each(|n| walk(&n.body, &mut unseen));
    doc.slides.iter().for_each(|s| walk(&s.notes, &mut unseen));
}

/// Visit every inline run in the document, in reading order.
fn each_run(doc: &mut Document, f: &mut dyn FnMut(&mut Vec<Inline>)) {
    each_run_seen(doc, &mut |run, _| f(run));
}

/// The same, saying whether the audience sees the run (false in notes).
fn each_run_seen(doc: &mut Document, f: &mut dyn FnMut(&mut Vec<Inline>, bool)) {
    let visit = |blocks: &mut Vec<Block>, seen: bool, f: &mut dyn FnMut(&mut Vec<Inline>, bool)| {
        walk_mut(blocks, &mut |b| {
            for run in inlines_mut(b) {
                f(run, seen);
            }
        });
    };
    visit(&mut doc.blocks, true, f);
    for s in &mut doc.slides {
        f(&mut s.title, true);
        visit(&mut s.blocks, true, f);
        visit(&mut s.notes, false, f);
    }
    let order = doc.footnote_order.clone();
    for k in order {
        if let Some(n) = doc.footnotes.get_mut(&k) {
            visit(&mut n.body, true, f);
        }
    }
}

fn footnotes(doc: &mut Document, diags: &Diags) {
    let mut order: Vec<String> = vec![];
    let mut missing: Vec<String> = vec![];
    let defined: Vec<String> = doc.footnotes.keys().cloned().collect();
    let mut visit = |run: &mut Vec<Inline>| {
        walk_inlines_mut(run, &mut |i| {
            if let Inline::Footnote { label, number } = i {
                match order.iter().position(|l| l == label) {
                    Some(p) => *number = p + 1,
                    None if defined.contains(label) => {
                        order.push(label.clone());
                        *number = order.len();
                    }
                    None => {
                        missing.push(label.clone());
                        *i = Inline::Text(format!("[^{label}]"));
                    }
                }
            }
        });
    };
    // Footnotes inside footnotes are not allowed; only walk the body.
    let mut blocks = std::mem::take(&mut doc.blocks);
    walk_mut(&mut blocks, &mut |b| inlines_mut(b).into_iter().for_each(&mut visit));
    doc.blocks = blocks;
    for s in &mut doc.slides {
        visit(&mut s.title);
        walk_mut(&mut s.blocks, &mut |b| inlines_mut(b).into_iter().for_each(&mut visit));
    }
    for m in missing {
        diags.push(Diagnostic::error("N108", format!("footnote `[^{m}]` is never defined")).help(format!("add a line `[^{m}]: The note.` anywhere in the document")));
    }
    for (k, n) in doc.footnotes.iter_mut() {
        match order.iter().position(|l| l == k) {
            Some(p) => n.number = p + 1,
            None => diags.push(Diagnostic::warning("N109", format!("footnote `{k}` is defined but never used")).at(n.span.clone())),
        }
    }
    doc.footnote_order = order;
}

#[derive(Debug)]
enum Piece {
    /// A label, and what follows its number, such as `(2)`.
    Ref(String, String),
    Cite(Cited),
}

/// The words after the comma in `[@thm:a, part (b)]`, ready to print, or what
/// is wrong with them.
fn suffix(loc: Option<&str>) -> Result<String, &'static str> {
    let Some(loc) = loc else { return Ok(String::new()) };
    if loc.is_empty() {
        return Err("there is nothing after the comma");
    }
    if loc.contains(['$', '*', '_', '`', '\\', '<', '@']) {
        return Err("the words after the label must be plain text");
    }
    // The dashes and apostrophes ordinary text gets.
    let t = loc.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(format!(" {}", t.replace("---", "\u{2014}").replace("--", "\u{2013}").replace('\'', "\u{2019}")))
}

/// Every part of the group must parse, or none does: a later part missing
/// its `@` makes the whole group an error instead of vanishing. (A bracket
/// whose first part has no `@` is not read as a reference at all; it stays
/// as the text it is.)
fn parse_pending(raw: &str) -> Result<Vec<(Piece, String)>, &'static str> {
    raw.split(';')
        .map(|part| {
            let p = part.trim();
            let (suppress, p) = match p.strip_prefix('-') {
                Some(r) => (true, r.trim_start()),
                None => (false, p),
            };
            let p = p.strip_prefix('@').ok_or("every part needs a label or key that starts with @")?;
            let (key, loc) = match p.split_once(',') {
                Some((k, l)) => (k.trim(), Some(l.trim())),
                None => (p.trim(), None),
            };
            let is_ref = key.split_once(':').is_some_and(|(pre, _)| PREFIXES.contains(&pre));
            Ok(if is_ref {
                if suppress {
                    return Err("the minus sign is for citations; to print only the number, write the word yourself, as in Figure [@fig:name]");
                }
                (Piece::Ref(key.to_string(), suffix(loc)?), String::new())
            } else {
                let locator = loc.and_then(cite::locator);
                (Piece::Cite(Cited { key: key.to_string(), locator, suppress_author: suppress }), loc.filter(|l| cite::locator(l).is_none()).unwrap_or("").to_string())
            })
        })
        .collect()
}

/// N157: a link to a label in a frame that `print=final` leaves out.
fn unprinted_link(target: &str, span: &Span) -> Diagnostic {
    Diagnostic::warning("N157", format!("`{target}` is in a frame that print=final leaves out of the PDF"))
        .at(span.clone())
        .help("in the PDF this link goes to the animation's last frame; move the label there, or use print=all")
}

fn references(doc: &mut Document, loader: &dyn Loader, diags: &Diags) {
    let lib = match &doc.meta.bibliography {
        Some(path) => match assets::read_data(loader, path) {
            Ok(b) => match std::str::from_utf8(&b).map_err(|_| "the file is not UTF-8".to_string()).and_then(cite::load) {
                Ok(l) => Some(l),
                Err(e) => {
                    let mut d = Diagnostic::error("N140", format!("{path}: {e}"));
                    if let Some(span) = doc.meta.bibliography_span.clone() {
                        d = d.at(span);
                    }
                    diags.push(d);
                    None
                }
            },
            Err(e) => {
                let mut d = Diagnostic::error(e.code, e.message);
                if let Some(span) = doc.meta.bibliography_span.clone() {
                    d = d.at(span);
                }
                if let Some(h) = e.help {
                    d = d.help(h);
                }
                diags.push(d);
                None
            }
        },
        None => None,
    };
    let has_bib = doc.meta.bibliography.is_some();
    let labels = doc.labels.clone();
    let label_names: Vec<String> = labels.keys().cloned().collect();
    // Labels in the frames that `print=final` leaves out of the PDF.
    let mut unprinted: Vec<String> = vec![];
    let mut find = |b: &Block| {
        if let BlockKind::Animation { frames, print: PrintPolicy::Final, .. } = &b.kind {
            for f in &frames[..frames.len().saturating_sub(1)] {
                walk(&f.blocks, &mut |x| unprinted.extend(x.id.clone()));
            }
        }
    };
    walk(&doc.blocks, &mut find);
    for s in &doc.slides {
        walk(&s.blocks, &mut find);
    }
    for (target, span) in &doc.anchor_links {
        if unprinted.contains(target) {
            diags.push(unprinted_link(target, span));
        }
    }
    let keys: Vec<String> = lib.as_ref().map(|l| l.iter().map(|e| e.key().to_string()).collect()).unwrap_or_default();
    for (k, span) in &doc.bare_at {
        if keys.contains(k) {
            diags.push(
                Diagnostic::warning("N124", format!("`@{k}` is printed as typed"))
                    .at(span.clone())
                    .help(format!("put it in brackets to cite it: [@{k}], or [-@{k}] for the year alone")),
            );
        }
    }
    // Pass 1: check, resolve references, gather citation groups.
    let mut groups: Vec<Vec<Cited>> = vec![];
    // Whether the audience sees each group: one in the speaker notes only
    // must not put its source on a References slide.
    let mut seen: Vec<bool> = vec![];
    let mut bad_cite = false;
    each_run_seen(doc, &mut |run, public| {
        walk_inlines_mut(run, &mut |i| {
            let Inline::Pending { raw, span } = i else { return };
            let pieces = match parse_pending(raw) {
                Ok(p) => p,
                Err(why) => {
                    diags.push(
                        Diagnostic::error("N104", format!("`[{raw}]` is not a reference: {why}"))
                            .at(span.clone())
                            .help("write [@fig:name] or [@thm:name, (2)] for a cross-reference and [@key] for a citation"),
                    );
                    *i = Inline::Text(format!("[{raw}]"));
                    return;
                }
            };
            let refs = pieces.iter().filter(|p| matches!(p.0, Piece::Ref(..))).count();
            if refs > 0 && refs < pieces.len() {
                diags.push(Diagnostic::error("N104", "cross-references and citations go in separate brackets").at(span.clone()));
                *i = Inline::Text(format!("[{raw}]"));
                return;
            }
            if refs > 0 {
                let mut out: Vec<Inline> = vec![];
                for (k, (p, _)) in pieces.iter().enumerate() {
                    let Piece::Ref(target, after) = p else { continue };
                    if k > 0 {
                        out.push(Inline::Text(if k + 1 == pieces.len() { " and ".into() } else { ", ".into() }));
                    }
                    if unprinted.contains(target) {
                        diags.push(unprinted_link(target, span));
                    }
                    match labels.get(target) {
                        Some(l) if !l.number.is_empty() => out.push(Inline::Ref { target: target.clone(), text: l.kind.refer(&l.number) }),
                        Some(l) => out.push(Inline::Ref { target: target.clone(), text: format!("\u{201c}{}\u{201d}", l.title) }),
                        None => {
                            let mut d = Diagnostic::error("N104", format!("no label `{target}`")).at(span.clone());
                            if let Some(s) = suggest(target, label_names.iter().map(String::as_str)) {
                                d = d.help(format!("did you mean `{s}`?"));
                            } else {
                                d = d.help(format!("add {{#{target}}} to the thing you want to point at"));
                            }
                            diags.push(d);
                            out.push(Inline::Text(format!("??{target}")));
                        }
                    }
                    if !after.is_empty() {
                        out.push(Inline::Text(after.clone()));
                    }
                }
                *i = if out.len() == 1 { out.pop().unwrap() } else { Inline::Span(out) };
                return;
            }
            let mut group = vec![];
            for (p, extra) in pieces {
                let Piece::Cite(c) = p else { continue };
                if !extra.is_empty() {
                    diags.push(Diagnostic::error("N105", format!("`{extra}` is not a locator")).at(span.clone()).help("locators look like p. 4, pp. 4-7, ch. 3 or sec. 2"));
                }
                if !has_bib {
                    diags.push(Diagnostic::error("N106", format!("`@{}` is a citation, but there is no bibliography", c.key)).at(span.clone()).help("add `bibliography: refs.bib` to the front matter"));
                    bad_cite = true;
                    continue;
                }
                if lib.is_some() && !keys.contains(&c.key) {
                    let mut d = Diagnostic::error("N107", format!("no entry `{}` in the bibliography", c.key)).at(span.clone());
                    if let Some(s) = suggest(&c.key, keys.iter().map(String::as_str)) {
                        d = d.help(format!("did you mean `{s}`?"));
                    }
                    diags.push(d);
                    bad_cite = true;
                    continue;
                }
                group.push(c);
            }
            if group.is_empty() || lib.is_none() {
                *i = Inline::Text(format!("[{raw}]"));
                return;
            }
            *i = Inline::Cite { keys: group.iter().map(|c| c.key.clone()).collect(), body: vec![] };
            groups.push(group);
            seen.push(public);
        });
    });
    let _ = bad_cite;
    // "Figure [@fig:a]" should not read "Figure Figure 1": when the author
    // already wrote the word, the reference shows only the number.
    each_run(doc, &mut |run| dedupe(run, &labels));
    let Some(lib) = lib else { return };
    if groups.is_empty() {
        return;
    }
    // The groups the audience sees go first, so that numbers on the slides
    // run 1, 2, ... in the order of the list.
    let order: Vec<usize> = (0..groups.len()).filter(|&k| seen[k]).chain((0..groups.len()).filter(|&k| !seen[k])).collect();
    let ordered: Vec<Vec<Cited>> = order.iter().map(|&k| groups[k].clone()).collect();
    let out = match cite::render(&lib, &doc.meta.citation_style, &doc.meta.language, &ordered) {
        Ok(o) => o,
        Err(e) => {
            diags.push(Diagnostic::error("N141", format!("citations could not be formatted: {e}")));
            return;
        }
    };
    // Pass 2: fill citation bodies in reading order.
    let mut bodies = vec![vec![]; groups.len()];
    for (k, body) in order.iter().zip(out.citations) {
        bodies[*k] = body;
    }
    let mut rendered = bodies.into_iter();
    each_run(doc, &mut |run| {
        walk_inlines_mut(run, &mut |i| {
            if let Inline::Cite { body, .. } = i {
                if body.is_empty() {
                    *body = rendered.next().unwrap_or_default();
                }
            }
        });
    });
    let public: std::collections::HashSet<&str> = groups.iter().zip(&seen).filter(|g| *g.1).flat_map(|g| g.0.iter().map(|c| c.key.as_str())).collect();
    doc.bibliography = out.bibliography.into_iter().filter(|b| public.contains(b.key.as_str())).collect();
    doc.numeric_citations = out.numeric;
    if doc.bibliography.is_empty() {
        return;
    }
    // A bibliography block appears where the author put it, or at the end of
    // the main matter.
    let mut placed = false;
    walk(&doc.blocks, &mut |b| placed |= matches!(b.kind, BlockKind::Bibliography));
    for s in &doc.slides {
        walk(&s.blocks, &mut |b| placed |= matches!(b.kind, BlockKind::Bibliography));
    }
    if !placed {
        let block = Block { span: 0..0, id: None, kind: BlockKind::Bibliography };
        if doc.meta.kind == Kind::Deck {
            let n = doc.slides.len() + 1;
            doc.slides.push(Slide { title: vec![Inline::Text("References".into())], layout: SlideLayout::Content, blocks: vec![block], notes: vec![], span: 0..0, id: None, number: n });
        } else {
            let at = doc.blocks.iter().position(|b| matches!(b.kind, BlockKind::AppendixStart)).unwrap_or(doc.blocks.len());
            doc.blocks.insert(at, block);
        }
    }
}

fn words(kind: LabelKind) -> &'static [&'static str] {
    match kind {
        LabelKind::Figure => &["figure", "fig.", "figures", "figs."],
        LabelKind::Table => &["table", "tab.", "tables"],
        LabelKind::Equation => &["equation", "eq.", "equations", "eqs.", "eqn."],
        LabelKind::Section => &["section", "sec.", "sections", "§"],
        LabelKind::Slide => &["slide", "slides"],
        LabelKind::Appendix => &["appendix", "app."],
        LabelKind::Theorem(TheoremKind::Theorem) => &["theorem", "thm."],
        LabelKind::Theorem(TheoremKind::Lemma) => &["lemma"],
        LabelKind::Theorem(TheoremKind::Proposition) => &["proposition", "prop."],
        LabelKind::Theorem(TheoremKind::Corollary) => &["corollary", "cor."],
        LabelKind::Theorem(TheoremKind::Definition) => &["definition", "def."],
        LabelKind::Theorem(TheoremKind::Example) => &["example", "ex."],
        LabelKind::Theorem(TheoremKind::Remark) => &["remark"],
        LabelKind::Theorem(TheoremKind::Proof) => &["proof"],
    }
}

fn dedupe(run: &mut [Inline], labels: &BTreeMap<String, Label>) {
    for k in 0..run.len() {
        match &mut run[k] {
            Inline::Emph(v) | Inline::Strong(v) | Inline::Span(v) | Inline::Link { body: v, .. } => dedupe(v, labels),
            _ => {}
        }
        if k == 0 {
            continue;
        }
        let (before, after) = run.split_at_mut(k);
        let Inline::Text(prev) = &before[k - 1] else { continue };
        let Some(last) = prev.strip_suffix(' ').or_else(|| prev.strip_suffix('\u{a0}')).and_then(|p| p.split_whitespace().last()) else { continue };
        // "(Section [@sec:x])": the word may follow an opening bracket.
        let last = last.trim_start_matches(['(', '[', '\u{201c}', '"']).to_lowercase();
        let fix = |r: &mut Inline| {
            if let Inline::Ref { target, text } = r {
                if let Some(l) = labels.get(target) {
                    if !l.number.is_empty() && words(l.kind).contains(&last.as_str()) {
                        *text = if l.kind == LabelKind::Equation { format!("({})", l.number) } else { l.number.clone() };
                    }
                }
            }
        };
        match &mut after[0] {
            r @ Inline::Ref { .. } => fix(r),
            Inline::Span(v) => v.iter_mut().for_each(fix),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::assets::{Loader, NoFiles};
    use crate::diag::Diags;
    use crate::ir::*;
    use std::path::Path;

    struct Mem(Vec<(&'static str, &'static str)>);
    impl Loader for Mem {
        fn read(&self, p: &Path) -> Result<Vec<u8>, crate::assets::AssetError> {
            self.0.iter().find(|f| Path::new(f.0) == p).map(|f| f.1.as_bytes().to_vec()).ok_or("not found".into())
        }
    }

    fn compile(t: &str, l: &dyn Loader) -> (Document, Vec<crate::Diagnostic>) {
        let d = Diags::default();
        let doc = crate::compile(t, l, None, &d);
        (doc, d.take())
    }

    fn texts(doc: &Document) -> String {
        let mut s = String::new();
        walk(&doc.blocks, &mut |b| {
            if let BlockKind::Para(v) = &b.kind {
                s += &plain(v);
                s.push('\n');
            }
        });
        s
    }

    #[test]
    fn numbering_and_refs() {
        let t = "# Intro {#sec:intro}\n\n$$\nx\n$$ {#eq:x}\n\n::: theorem {#thm:a}\nT\n:::\n\n::: lemma {#lem:b}\nL\n:::\n\n# Next\n\nSee [@sec:intro], [@eq:x], [@lem:b] and [@thm:a].\n";
        let (doc, diags) = compile(t, &NoFiles);
        assert!(diags.is_empty(), "{diags:?}");
        let s = texts(&doc);
        assert!(s.contains("Section 1, Equation (1), Lemma 2 and Theorem 1"), "{s}");
    }

    #[test]
    fn written_words_are_not_repeated() {
        let t = "$$\nx\n$$ {#eq:x}\n\n# A {#sec:a}\n\nEquation [@eq:x] and section [@sec:a], but [@eq:x] alone (Section [@sec:a]).\n";
        let (doc, diags) = compile(t, &NoFiles);
        assert!(diags.is_empty(), "{diags:?}");
        assert!(texts(&doc).contains("Equation (1) and section 1, but Equation (1) alone (Section 1)."), "{}", texts(&doc));
    }

    #[test]
    fn section_numbering_and_appendix() {
        let t = "---\nnumbering: section\n---\n# A\n\n# B\n\n![x](a.png)\n\n::: table {#tbl:t}\n| a |\n|---|\n| 1 |\n\nCap.\n:::\n\n::: appendix\n# Extra {#app:x}\n\n## Sub {#sec:sub}\n:::\n\n[@tbl:t] [@app:x] [@sec:sub]\n";
        let (doc, diags) = compile(t, &NoFiles);
        assert!(diags.iter().all(|d| d.code == "N130"), "{diags:?}");
        let s = texts(&doc);
        assert!(s.contains("Table 2.1 Appendix A Appendix A.1"), "{s}");
    }

    #[test]
    fn unknown_labels_teach() {
        let (_, diags) = compile("# A {#sec:intro}\n\nSee [@sec:intor].\n", &NoFiles);
        assert_eq!(diags[0].code, "N104");
        assert_eq!(diags[0].help.as_deref(), Some("did you mean `sec:intro`?"));
        let (_, diags) = compile("# A {#sec:a}\n\n# B {#sec:a}\n", &NoFiles);
        assert_eq!(diags[0].code, "N103");
    }

    #[test]
    fn citations_need_a_bibliography() {
        let (_, diags) = compile("As shown [@gelman2013].\n", &NoFiles);
        assert_eq!(diags[0].code, "N106");
        let files = Mem(vec![("refs.bib", "@book{mackay2003, author={MacKay, David}, title={Information Theory}, year={2003}, publisher={CUP}}")]);
        let (doc, diags) = compile("---\nbibliography: refs.bib\n---\nAs shown [@mackay2003, p. 4]. Also [@mackay203].\n", &files);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].help.as_deref(), Some("did you mean `mackay2003`?"));
        assert_eq!(doc.bibliography.len(), 1);
        assert!(texts(&doc).contains("MacKay 2003, 4"), "{}", texts(&doc));
        assert!(doc.blocks.iter().any(|b| matches!(b.kind, BlockKind::Bibliography)));
    }

    #[test]
    fn unnumbered_headings_are_skipped_and_named_by_title() {
        let (doc, diags) = compile("# Summary {-}\n\nSee [@sec:n] and [@sec:m].\n\n# Method {#sec:m}\n\n# Notes {#sec:n .unnumbered}\n\n# End\n", &NoFiles);
        assert!(diags.is_empty(), "{diags:?}");
        let nums: Vec<Option<String>> = doc
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                BlockKind::Heading { number, .. } => Some(number.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(nums, vec![None, Some("1".into()), None, Some("2".into())]);
        assert!(texts(&doc).contains("See \u{201c}Notes\u{201d} and Section 1."), "{}", texts(&doc));
    }

    #[test]
    fn appendix_numbers_are_never_shared() {
        let src = "---\nnumbering: section\n---\n\n# Intro\n\n:::: appendix\n## Early {#app:early}\n\n# First {#app:first}\n\n## Sub {#app:sub}\n::::\n";
        let (doc, diags) = compile(src, &NoFiles);
        assert!(diags.is_empty(), "{diags:?}");
        let n = |k: &str| doc.labels[k].number.clone();
        assert_eq!((n("app:early"), n("app:first"), n("app:sub")), ("A.1".into(), "B".into(), "B.1".into()));
    }

    #[test]
    fn slide_references_use_the_footer_number() {
        let (doc, diags) = compile("---\nkind: deck\ntitle: T\n---\n\n# Intro\n\nSee [@slide:end].\n\n---\n\n# End {#slide:end}\n\nE.\n", &NoFiles);
        assert!(diags.is_empty(), "{diags:?}");
        let l = &doc.labels["slide:end"];
        assert_eq!((l.kind, l.number.as_str()), (LabelKind::Slide, "3"));
    }

    #[test]
    fn a_group_part_without_at_is_an_error() {
        let (_, diags) = compile("# A {#sec:a}\n\nSee [@sec:a; sec:b].\n", &NoFiles);
        assert!(diags.iter().any(|d| d.code == "N104"), "{diags:?}");
    }

    #[test]
    fn bare_citation_keys_are_flagged() {
        let files = Mem(vec![("refs.bib", "@book{mackay2003, author={MacKay, David}, title={Information Theory}, year={2003}, publisher={CUP}}")]);
        let (_, diags) = compile("---\nbibliography: refs.bib\n---\nRead @mackay2003 and ask @someone, or cite [@mackay2003].\n", &files);
        let bare: Vec<_> = diags.iter().filter(|d| d.code == "N124").collect();
        assert_eq!(bare.len(), 1, "{diags:?}");
        assert!(bare[0].message.contains("@mackay2003"));
    }

    #[test]
    fn footnotes_number_by_first_use() {
        let (doc, diags) = compile("A[^b] B[^a] C[^b]\n\n[^a]: first\n[^b]: second\n[^c]: unused\n", &NoFiles);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].code, "N109");
        assert_eq!(doc.footnote_order, vec!["b", "a"]);
        assert_eq!(doc.footnotes["a"].number, 2);
        let (_, diags) = compile("A[^x]\n", &NoFiles);
        assert_eq!(diags[0].code, "N108");
    }
}
