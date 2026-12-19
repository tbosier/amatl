//! Source text to the semantic model.
//!
//! Two layers: a line scanner finds `:::` blocks, `$$` display math, footnote
//! definitions and slide breaks, while ordinary prose goes to a CommonMark
//! parser. Byte offsets into the original file are kept for every diagnostic.

use crate::assets::{self, Loader};
use crate::chart::{self, ChartSpec, ChartType};
use crate::data::{Grid, Table};
use crate::diag::{suggest, Diagnostic, Diags, Span};
use crate::diagram;
use crate::frames::{self, FrameSpec, MAX_FRAMES};
use crate::ir::*;
use crate::math;
use crate::meta::{self, Kind, Meta};
use pulldown_cmark::{self as md, Event, Options, Tag, TagEnd};
use std::collections::BTreeMap;

const MAX_DEPTH: usize = 24;
const DEEP_HELP: &str = "nest fewer blocks, lists, quotes and emphasis inside one another";
/// Stands in for a piece of source while Markdown is read around it. It is
/// only ever recognized by where it was put, so a document may contain it.
const MARK: char = '\u{e000}';
pub const MAX_SOURCE: usize = 8 * 1024 * 1024;

/// Where the bytes of a string came from in the file. A string made from
/// several pieces of source (an attribute with an escape, a footnote without
/// its indent) keeps one entry per piece: its offset there and in the file.
#[derive(Debug, Clone, Default)]
pub struct Origin(Vec<(usize, usize)>);

impl Origin {
    fn from(base: usize) -> Origin {
        Origin(vec![(0, base)])
    }
    /// The bytes from `out` on were copied from `src` on.
    fn piece(&mut self, out: usize, src: usize) {
        self.0.push((out, src));
    }
    fn at(&self, i: usize) -> usize {
        let k = self.0.partition_point(|p| p.0 <= i).saturating_sub(1);
        self.0.get(k).map_or(i, |(out, src)| src + (i - out))
    }
    fn span(&self, r: &Span) -> Span {
        self.at(r.start)..self.at(r.end)
    }
}

/// One `key=value` attribute with where it was written.
#[derive(Debug, Clone)]
pub struct Attr {
    pub key: String,
    /// The value as plain text: `\"` is a quote, and any other backslash is
    /// itself.
    pub value: String,
    pub span: Span,
    /// The value as Markdown source, for titles and captions. It is `value`,
    /// with a map back to the file.
    md: String,
    origin: Origin,
}

#[derive(Debug, Clone, Default)]
pub struct Attrs {
    pub id: Option<(String, Span)>,
    pub list: Vec<Attr>,
    pub span: Span,
}

impl Attrs {
    pub fn get(&self, k: &str) -> Option<&str> {
        self.list.iter().find(|a| a.key == k).map(|a| a.value.as_str())
    }
    fn attr(&self, k: &str) -> Option<&Attr> {
        self.list.iter().find(|a| a.key == k)
    }
}

/// Parse `{#id key=value key="two words" flag}`. `s` starts at `{`.
pub fn parse_attrs(s: &str, base: usize) -> Result<Attrs, (String, Span)> {
    let mut a = Attrs { span: base..base + s.len(), ..Default::default() };
    let inner = s.strip_prefix('{').and_then(|x| x.strip_suffix('}')).ok_or(("attributes go in { }".into(), a.span.clone()))?;
    let b = inner.as_bytes();
    let mut i = 0;
    let at = |i: usize| base + 1 + i;
    while i < b.len() {
        if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        if b[i] == b'#' {
            i += 1;
            while i < b.len() && !b[i].is_ascii_whitespace() {
                i += 1;
            }
            let id = &inner[start + 1..i];
            if id.is_empty() || !id.chars().all(|c| c.is_alphanumeric() || "-_:.".contains(c)) {
                return Err(("an id is letters, digits and - _ : .".into(), at(start)..at(i)));
            }
            a.id = Some((id.to_string(), at(start)..at(i)));
            continue;
        }
        if b[i] == b'.' {
            // Classes are accepted and ignored: styling is the theme's job.
            while i < b.len() && !b[i].is_ascii_whitespace() {
                i += 1;
            }
            continue;
        }
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'-' || b[i] == b'_') {
            i += 1;
        }
        let key = &inner[start..i];
        if key.is_empty() {
            let c = inner[i..].chars().next().unwrap();
            return Err((format!("unexpected `{c}` in attributes"), at(i)..at(i + c.len_utf8())));
        }
        let mut value = String::from("true");
        let (mut md, mut origin) = (value.clone(), Origin::from(at(start)));
        if i < b.len() && b[i] == b'=' {
            i += 1;
            if i < b.len() && b[i] == b'"' {
                i += 1;
                let mut v = String::new();
                let mut closed = false;
                md.clear();
                origin = Origin::from(at(i));
                while i < b.len() {
                    let c = inner[i..].chars().next().unwrap();
                    i += c.len_utf8();
                    match (c, b.get(i)) {
                        // `\"` is a quote mark. Any other backslash is the
                        // author's, as in title="$\inferrule{A \\ B}{C}$".
                        ('\\', Some(b'"')) => {
                            origin.piece(md.len(), at(i));
                            v.push('"');
                            md.push('"');
                            i += 1;
                        }
                        ('"', _) => {
                            closed = true;
                            break;
                        }
                        _ => {
                            v.push(c);
                            md.push(c);
                        }
                    }
                }
                if !closed {
                    return Err(("a quoted value is never closed".into(), at(start)..at(i)));
                }
                value = v;
            } else {
                let vs = i;
                while i < b.len() && !b[i].is_ascii_whitespace() {
                    i += 1;
                }
                value = inner[vs..i].to_string();
                if value.is_empty() {
                    return Err((format!("`{key}=` needs a value"), at(start)..at(i)));
                }
                if value.contains('"') {
                    return Err(("quote the whole value: key=\"a value\"".into(), at(start)..at(i)));
                }
                md = value.clone();
                origin = Origin::from(at(vs));
            }
        }
        if a.list.iter().any(|x| x.key == key) {
            return Err((format!("`{key}` is given twice"), at(start)..at(i)));
        }
        a.list.push(Attr { key: key.to_string(), value, span: at(start)..at(i), md, origin });
    }
    Ok(a)
}

#[derive(Debug)]
enum Raw {
    Md(Span),
    Fence { name: String, name_span: Span, attrs: Attrs, body: Vec<Raw>, inner: Span, span: Span },
    Math { tex: Span, attrs: Option<Attrs>, span: Span },
    Break(Span),
}

/// Display math written inside a list item. Markdown has to see the item in
/// one piece, so the equation stays in the text as one character and is put
/// back once the list has been read.
#[derive(Debug, Clone)]
struct Held {
    /// From the opening `$$` to the end of the closing line.
    span: Span,
    tex: Span,
    attrs: Option<Attrs>,
    /// It starts on the line of the item's own marker, as in `1. $$ x $$`.
    marked: bool,
}

pub struct Parser<'a> {
    /// How many blocks the text being read sits inside.
    depth: usize,
    pub text: &'a str,
    pub diags: &'a Diags,
    pub loader: &'a dyn Loader,
    pub meta: Meta,
    footnotes: BTreeMap<String, Footnote>,
    uid: usize,
    deck: bool,
    asset_bytes: usize,
    bare_at: Vec<(String, Span)>,
    anchor_links: Vec<(String, Span)>,
    /// In the order they stand in the file.
    held: Vec<Held>,
}

/// Parse a whole document.
pub fn document(text: &str, loader: &dyn Loader, theme: Option<&str>, diags: &Diags) -> Document {
    if text.len() > MAX_SOURCE {
        diags.push(Diagnostic::error("N101", "the source file is larger than 8 MB"));
        return Document {
            meta: Meta::default(),
            blocks: vec![],
            slides: vec![],
            footnotes: BTreeMap::new(),
            footnote_order: vec![],
            bibliography: vec![],
            labels: BTreeMap::new(),
            numeric_citations: false,
            bare_at: vec![],
            anchor_links: vec![],
        };
    }
    let (meta, body_at) = match meta::split(text) {
        Some((r, body)) => (meta::parse(text, r, theme, diags), body),
        None => {
            let mut m = meta::parse(text, 0..0, theme, diags);
            if text.starts_with("---") {
                diags.push(
                    Diagnostic::error("N102", "front matter starts with --- but never ends").at(0..3).help("close it with a line that is exactly ---"),
                );
            }
            m.title = String::new();
            (m, 0)
        }
    };
    let mut p = Parser { text, diags, loader, deck: meta.kind == Kind::Deck, meta, footnotes: BTreeMap::new(), uid: 0, asset_bytes: 0, bare_at: vec![], anchor_links: vec![], held: vec![], depth: 0 };
    let raws = p.scan(body_at, text.len(), 0);
    let mut doc = Document {
        meta: p.meta.clone(),
        blocks: vec![],
        slides: vec![],
        footnotes: BTreeMap::new(),
        footnote_order: vec![],
        bibliography: vec![],
        labels: BTreeMap::new(),
        numeric_citations: false,
        bare_at: vec![],
        anchor_links: vec![],
    };
    if p.deck {
        doc.slides = p.slides(raws);
    } else {
        doc.blocks = p.blocks(&raws, 0);
    }
    doc.bare_at = std::mem::take(&mut p.bare_at);
    doc.anchor_links = std::mem::take(&mut p.anchor_links);
    // A document without a title takes its first heading's text.
    if doc.meta.title.is_empty() {
        let first = doc.blocks.iter().find_map(|b| match &b.kind {
            BlockKind::Heading { level: 1, text, .. } => Some(plain(text)),
            _ => None,
        });
        if let Some(t) = first {
            doc.meta.title = t;
        }
    }
    doc.footnotes = std::mem::take(&mut p.footnotes);
    doc
}

fn fence_len(line: &str) -> Option<usize> {
    let t = line.trim_start();
    if line.len() - t.len() > 3 {
        return None;
    }
    let n = t.bytes().take_while(|b| *b == b':').count();
    (n >= 3).then_some(n)
}

/// The column a line's text reaches, with tab stops every four columns.
fn columns(s: &str) -> usize {
    s.chars().fold(0, |n, c| if c == '\t' { n / 4 * 4 + 4 } else { n + 1 })
}

/// Where a list item's marker (or markers, as in `- 1. text`) ends on its
/// first line, and where its text starts. None when the line starts no item.
fn item_text(line: &str) -> Option<(usize, usize)> {
    let b = line.as_bytes();
    let blank = |i: usize| b.get(i).is_some_and(|c| *c == b' ' || *c == b'\t');
    let mut at = None;
    let mut i = 0;
    loop {
        while blank(i) {
            i += 1;
        }
        if let Some((_, text)) = &mut at {
            *text = i;
        }
        let digits = b[i..].iter().take(9).take_while(|c| c.is_ascii_digit()).count();
        let end = match b.get(i + digits) {
            Some(b'-' | b'+' | b'*') if digits == 0 => i + 1,
            Some(b'.' | b')') if digits > 0 => i + digits + 1,
            _ => return at,
        };
        if matches!(b.get(end), None | Some(b'\n' | b'\r')) {
            return Some((end, end));
        }
        if !blank(end) {
            return at;
        }
        at = Some((end, end));
        i = end;
    }
}

fn code_fence(line: &str) -> Option<(char, usize)> {
    let t = line.trim_start();
    if line.len() - t.len() > 3 {
        return None;
    }
    for c in ['`', '~'] {
        let n = t.chars().take_while(|x| *x == c).count();
        if n >= 3 {
            return Some((c, n));
        }
    }
    None
}

impl<'a> Parser<'a> {
    fn err(&self, code: &'static str, msg: impl Into<String>, span: Span) {
        self.diags.push(Diagnostic::error(code, msg).at(span));
    }

    /// Split a byte range into raw items.
    fn scan(&mut self, from: usize, to: usize, depth: usize) -> Vec<Raw> {
        let text = self.text;
        let mut out = vec![];
        let mut pos = from;
        let mut md_start = from;
        let mut prev_blank = true;
        let mut code: Option<(char, usize)> = None;
        // The last list item, if it began since md_start: where, and the
        // column of its text. Then a code block inside it that is indented
        // too far to be one outside a list, with the column that ends it.
        let mut list: Option<(usize, usize)> = None;
        let mut list_code: Option<(char, usize, usize)> = None;
        let flush = |out: &mut Vec<Raw>, a: usize, b: usize| {
            if text[a..b].trim().is_empty() {
                return;
            }
            out.push(Raw::Md(a..b));
        };
        while pos < to {
            let end = text[pos..to].find('\n').map_or(to, |i| pos + i + 1);
            let line = &text[pos..end];
            let trimmed = line.trim();
            if let Some((c, n)) = code {
                if let Some((c2, n2)) = code_fence(line) {
                    if c2 == c && n2 >= n && line.trim().trim_start_matches(c).is_empty() {
                        code = None;
                    }
                }
                pos = end;
                prev_blank = false;
                continue;
            }
            let lead = line.len() - line.trim_start().len();
            let column = columns(&line[..lead]);
            if let Some((c, n, edge)) = list_code {
                // A line left of the item's text ends the item and its code.
                if column >= edge || trimmed.is_empty() {
                    let closes = column < edge + 4 && code_fence(trimmed).is_some_and(|(c2, n2)| c2 == c && n2 >= n && trimmed.trim_start_matches(c).is_empty());
                    if closes {
                        list_code = None;
                    }
                    prev_blank = trimmed.is_empty();
                    pos = end;
                    continue;
                }
                list_code = None;
            }
            let item = item_text(line);
            if let Some((marker, text)) = item {
                // Text far from its marker is indented code, one column in.
                let (from, to) = (columns(&line[..marker]), columns(&line[..text]));
                list = Some((pos, if to - from > 4 || to == from { from + 1 } else { to }));
            } else if prev_blank && lead == 0 && !trimmed.is_empty() {
                list = None;
            }
            let content = list.filter(|l| l.0 >= md_start).map(|l| l.1);
            let text_at = item.map_or(lead, |i| i.1);
            if let Some(content) = content.filter(|_| text_at > 0) {
                let column = columns(&line[..text_at]);
                let fence = code_fence(line[text_at..].trim_end()).filter(|(c, n)| *c == '~' || !line[text_at + n..].contains('`'));
                if let Some((c, n)) = fence.filter(|_| column < content + 4 && (column >= content || lead > 3)) {
                    list_code = Some((c, n, content.min(column)));
                    pos = end;
                    prev_blank = false;
                    continue;
                }
                if line[text_at..].starts_with("$$") {
                    if let Some(next) = self.hold_math(pos + text_at, to, item.is_some()) {
                        pos = next;
                        prev_blank = false;
                        continue;
                    }
                }
            }
            if let Some(cf) = code_fence(line) {
                code = Some(cf);
                pos = end;
                prev_blank = false;
                continue;
            }
            // Footnote definitions are lifted out wherever they sit.
            if depth == 0 && line.starts_with("[^") {
                if let Some(close) = line.find("]:") {
                    let label = line[2..close].to_string();
                    if !label.is_empty() && !label.contains(char::is_whitespace) {
                        flush(&mut out, md_start, pos);
                        let mut body = String::from(&line[close + 2..]);
                        let mut origin = Origin::from(pos + close + 2);
                        let def_at = pos;
                        let mut e = end;
                        while e < to {
                            let ne = text[e..to].find('\n').map_or(to, |i| e + i + 1);
                            let l = &text[e..ne];
                            let next_is_indented = l.starts_with("    ") || l.starts_with('\t');
                            let blank_then_indented = l.trim().is_empty() && text[ne..to].starts_with("    ");
                            if next_is_indented || blank_then_indented {
                                let l = l.strip_prefix("    ").or(l.strip_prefix('\t')).unwrap_or(l);
                                origin.piece(body.len(), ne - l.len());
                                body += l;
                                e = ne;
                            } else {
                                break;
                            }
                        }
                        // Parse the definition body as its own small document.
                        let blocks = self.md_mapped(&body, &origin);
                        if self.footnotes.contains_key(&label) {
                            self.err("N105", format!("footnote `{label}` is defined twice"), def_at..def_at + close + 2);
                        }
                        self.footnotes.insert(label, Footnote { body: blocks, span: def_at..e, number: 0 });
                        pos = e;
                        md_start = e;
                        prev_blank = true;
                        continue;
                    }
                }
            }
            // At the margin it starts a slide even right after text, where
            // Markdown would make the text a heading.
            if self.deck && depth == 0 && trimmed == "---" && (prev_blank || line.trim_end() == "---") {
                if !prev_blank {
                    // Markdown, and Amatl before 0.2.0, read this as a heading
                    // underline.
                    self.diags.push(
                        Diagnostic::warning("N168", "this `---` starts a new slide, so the line above it is not a heading")
                            .at(pos..pos + 3)
                            .help("leave a blank line before --- to keep the slide break quiet; for a heading, write # in front of it"),
                    );
                }
                flush(&mut out, md_start, pos);
                out.push(Raw::Break(pos..pos + line.trim_end().len()));
                pos = end;
                md_start = end;
                prev_blank = true;
                continue;
            }
            if trimmed.starts_with("$$") {
                flush(&mut out, md_start, pos);
                let lead = line.len() - line.trim_start().len();
                let open = pos + lead;
                // Single line form: $$ x $$ {#eq:a}
                let after = &trimmed[2..];
                if let Some(close) = after.find("$$") {
                    let tex = open + 2..open + 2 + close;
                    let rest = after[close + 2..].trim();
                    let attrs = self.attrs_after(rest, open + 2 + close + 2 + (after[close + 2..].len() - after[close + 2..].trim_start().len()));
                    out.push(Raw::Math { tex, attrs, span: pos..end });
                    pos = end;
                    md_start = end;
                    prev_blank = false;
                    continue;
                }
                let tex_start = open + 2;
                let mut e = end;
                let mut found = None;
                while e < to {
                    let ne = text[e..to].find('\n').map_or(to, |i| e + i + 1);
                    let l = &text[e..ne];
                    if let Some(i) = l.find("$$") {
                        found = Some((e, e + i, ne, l[i + 2..].trim().to_string(), e + i + 2));
                        break;
                    }
                    if fence_len(l).is_some() && depth > 0 {
                        break;
                    }
                    e = ne;
                }
                match found {
                    Some((_, close_at, ne, rest, rest_at)) => {
                        let rest_off = rest_at + (text[rest_at..ne].len() - text[rest_at..ne].trim_start().len());
                        let attrs = self.attrs_after(&rest, rest_off);
                        out.push(Raw::Math { tex: tex_start..close_at, attrs, span: pos..ne });
                        pos = ne;
                        md_start = ne;
                    }
                    None => {
                        self.diags.push(
                            Diagnostic::error("N301", "display math opened with $$ is never closed")
                                .at(open..open + 2)
                                .label("opened here")
                                .help("end the formula with $$ on its own line"),
                        );
                        pos = end;
                        md_start = end;
                    }
                }
                prev_blank = false;
                continue;
            }
            if let Some(n) = fence_len(line) {
                let lead = line.len() - line.trim_start().len();
                let head = line.trim_start()[n..].trim();
                if head.is_empty() {
                    self.err("N110", "a closing ::: with no block open", pos + lead..pos + lead + n);
                    pos = end;
                    md_start = end;
                    continue;
                }
                flush(&mut out, md_start, pos);
                let head_at = pos + lead + n + (line.trim_start()[n..].len() - line.trim_start()[n..].trim_start().len());
                let (name, attrs_text, attrs_at) = match head.find(|c: char| c.is_whitespace() || c == '{') {
                    Some(i) => (head[..i].to_string(), head[i..].trim(), head_at + i + (head[i..].len() - head[i..].trim_start().len())),
                    None => (head.to_string(), "", head_at + head.len()),
                };
                let name_span = head_at..head_at + name.len();
                let attrs = if attrs_text.is_empty() {
                    Attrs { span: name_span.clone(), ..Default::default() }
                } else {
                    match parse_attrs(attrs_text, attrs_at) {
                        Ok(a) => a,
                        Err((m, s)) => {
                            self.err("N111", m, s);
                            Attrs { span: name_span.clone(), ..Default::default() }
                        }
                    }
                };
                // Find the matching close: same length, ignoring code.
                let mut e = end;
                let mut close = None;
                let mut inner_code: Option<(char, usize)> = None;
                while e < to {
                    let ne = text[e..to].find('\n').map_or(to, |i| e + i + 1);
                    let l = &text[e..ne];
                    if let Some((c, k)) = inner_code {
                        if let Some((c2, k2)) = code_fence(l) {
                            if c2 == c && k2 >= k && l.trim().trim_start_matches(c).is_empty() {
                                inner_code = None;
                            }
                        }
                    } else if let Some(cf) = code_fence(l) {
                        inner_code = Some(cf);
                    } else if fence_len(l) == Some(n) && l.trim().trim_start_matches(':').is_empty() {
                        close = Some((e, ne));
                        break;
                    }
                    e = ne;
                }
                let (inner_end, after) = match close {
                    Some(c) => c,
                    None => {
                        self.diags.push(
                            Diagnostic::error("N112", format!("block `{name}` is never closed"))
                                .at(pos + lead..pos + lead + n + name.len() + 1)
                                .help(format!("end it with a line of exactly {n} colons. A block inside another needs fewer colons than the one around it, as in :::: columns around ::: column")),
                        );
                        (to, to)
                    }
                };
                let body = if depth + 1 > MAX_DEPTH {
                    self.diags.push(Diagnostic::error("N113", format!("blocks nest more than {MAX_DEPTH} deep")).at(pos..end).help(DEEP_HELP));
                    vec![]
                } else if matches!(name.as_str(), "diagram" | "notes-raw") {
                    vec![Raw::Md(end..inner_end)]
                } else {
                    self.scan(end, inner_end, depth + 1)
                };
                out.push(Raw::Fence { name, name_span, attrs, body, inner: end..inner_end, span: pos..after });
                pos = after;
                md_start = after;
                prev_blank = true;
                continue;
            }
            prev_blank = trimmed.is_empty();
            pos = end;
        }
        flush(&mut out, md_start, to);
        out
    }

    /// Display math that opens at `open`, inside a list. Returns where to go
    /// on reading, or None to treat the line like any other.
    fn hold_math(&mut self, open: usize, to: usize, marked: bool) -> Option<usize> {
        let text = self.text;
        let close = open + 2 + text[open + 2..to].find("$$")?;
        let end = text[close..to].find('\n').map_or(to, |i| close + i);
        let line = text[close + 2..end].trim_end();
        let rest = line.trim_start();
        // With words after it, the equation is part of a sentence, which
        // Markdown can read by itself.
        if !rest.is_empty() && !rest.starts_with('{') {
            return marked.then_some((end + 1).min(to));
        }
        // It must close before a block line, and one that opens on a marker's
        // line must close before the next item.
        let stray = |l: &str| fence_len(l).is_some() || marked && !l.starts_with([' ', '\t']) && item_text(l).is_some();
        if text[open..close].lines().skip(1).any(stray) {
            return None;
        }
        let attrs = self.attrs_after(rest, close + 2 + line.len() - rest.len());
        self.held.push(Held { span: open..close + 2 + line.len(), tex: open + 2..close, attrs, marked });
        Some((end + 1).min(to))
    }

    fn attrs_after(&self, rest: &str, at: usize) -> Option<Attrs> {
        if rest.is_empty() {
            return None;
        }
        match parse_attrs(rest, at) {
            Ok(a) => Some(a),
            Err((m, s)) => {
                self.err("N111", m, s);
                None
            }
        }
    }

    fn next_uid(&mut self) -> usize {
        self.uid += 1;
        self.uid
    }

    fn blocks(&mut self, raws: &[Raw], depth: usize) -> Vec<Block> {
        let outer = std::mem::replace(&mut self.depth, depth);
        let out = self.blocks_at(raws, depth);
        self.depth = outer;
        out
    }

    fn blocks_at(&mut self, raws: &[Raw], depth: usize) -> Vec<Block> {
        let mut out = vec![];
        for r in raws {
            match r {
                Raw::Md(span) => {
                    let a = self.held.partition_point(|h| h.span.start < span.start);
                    let b = self.held.partition_point(|h| h.span.start < span.end);
                    let held = self.held[a..b].to_vec();
                    self.prose(span.clone(), held, true, &mut out);
                }
                Raw::Math { tex, attrs, span } => {
                    if let Some(b) = self.display_math(tex.clone(), attrs.as_ref(), span.clone()) {
                        out.push(b);
                    }
                }
                Raw::Break(span) => out.push(Block { span: span.clone(), id: None, kind: BlockKind::Rule }),
                Raw::Fence { name, body, span, attrs, .. } if name == "appendix" => {
                    for a in &attrs.list {
                        self.err("N116", format!("`{}` is not an option of `appendix`", a.key), a.span.clone());
                    }
                    if depth > 0 {
                        self.err("N122", "an appendix goes at the top level of the document", span.clone());
                    }
                    out.push(Block { span: span.clone(), id: None, kind: BlockKind::AppendixStart });
                    out.extend(self.blocks(body, depth + 1));
                }
                Raw::Fence { .. } => {
                    if let Some(b) = self.fence(r, depth) {
                        out.push(b);
                    }
                }
            }
        }
        out
    }

    /// Markdown text with the equations held out of it. One that turns out
    /// not to sit in a list item (in a code block, say) is taken out and the
    /// text around it read again, which happens at most twice.
    fn prose(&mut self, span: Span, mut held: Vec<Held>, again: bool, out: &mut Vec<Block>) {
        let text = self.text;
        if held.is_empty() {
            out.extend(self.md_string(&text[span.clone()], span.start));
            return;
        }
        let mut s = String::new();
        let mut origin = Origin::default();
        let mut marks = vec![];
        let mut at = span.start;
        for h in &held {
            origin.piece(s.len(), at);
            s += &text[at..h.span.start];
            origin.piece(s.len(), h.span.start);
            marks.push(s.len());
            s.push(MARK);
            at = h.span.end;
        }
        origin.piece(s.len(), at);
        s += &text[at..span.end];
        let events = self.shallow(md_events(&s), &origin);
        let found = placed(&events, &marks);
        if found.iter().all(|f| *f) {
            let held: Vec<(usize, Held)> = marks.into_iter().zip(held).collect();
            out.extend(MdBuilder { p: self, src: &s, origin: &origin, held: &held, events: &events, i: 0, in_ref: false }.blocks(None));
            return;
        }
        // One on a marker's line goes back to being text. Any other becomes a
        // block of its own.
        let mut k = 0;
        held.retain(|h| {
            k += 1;
            found[k - 1] || !h.marked
        });
        let (mut from, mut near) = (span.start, vec![]);
        let mut seen = found.iter().zip(&marks).filter(|(f, _)| **f).map(|(_, m)| origin.at(*m)).peekable();
        for h in held {
            while seen.peek().is_some_and(|p| *p < h.span.start) {
                seen.next();
            }
            if again && seen.peek() == Some(&h.span.start) {
                near.push(h);
            } else if h.marked {
                continue;
            } else {
                self.prose(from..h.span.start, std::mem::take(&mut near), false, out);
                from = h.span.end;
                out.extend(self.display_math(h.tex, h.attrs.as_ref(), h.span));
            }
        }
        self.prose(from..span.end, near, false, out);
    }

    fn display_math(&mut self, tex: Span, attrs: Option<&Attrs>, span: Span) -> Option<Block> {
        let text = self.text;
        self.equation(&text[tex.clone()], &|i| tex.start + i, attrs, span)
    }

    /// Display math as a block. `at` finds a byte of `src` in the file.
    fn equation(&mut self, src: &str, at: &dyn Fn(usize) -> usize, attrs: Option<&Attrs>, span: Span) -> Option<Block> {
        let id = attrs.and_then(|a| a.id.as_ref().map(|i| i.0.clone()));
        if let Some(a) = attrs {
            for x in &a.list {
                self.diags.push(Diagnostic::warning("N114", format!("equations take only an id, not `{}`", x.key)).at(x.span.clone()));
            }
            if let Some((i, s)) = &a.id {
                if !i.starts_with("eq:") {
                    self.diags.push(Diagnostic::warning("N115", "equation labels start with eq:").at(s.clone()).help(format!("write {{#eq:{}}}", i.trim_start_matches('#'))));
                }
            }
        }
        let math = self.math(src, at)?;
        Some(Block { span, id, kind: BlockKind::Math { math, number: None } })
    }

    /// Every formula in a document is read here, with the author's macros.
    /// `at` finds a byte of `tex` in the file.
    fn math(&self, tex: &str, at: &dyn Fn(usize) -> usize) -> Option<math::Math> {
        match math::parse_with(tex, &self.meta.macros) {
            Ok(m) => Some(m),
            Err(e) => {
                let mut d = Diagnostic::error("N302", e.message).at(at(e.span.start)..at(e.span.end));
                if let Some(h) = e.help {
                    d = d.help(h);
                }
                self.diags.push(d);
                None
            }
        }
    }

    /// Markdown text (and anything inside it) to blocks.
    pub fn md_string(&mut self, s: &str, base: usize) -> Vec<Block> {
        self.md_mapped(s, &Origin::from(base))
    }

    fn md_mapped(&mut self, s: &str, origin: &Origin) -> Vec<Block> {
        let events = self.shallow(md_events(s), origin);
        MdBuilder { p: self, src: s, origin, held: &[], events: &events, i: 0, in_ref: false }.blocks(None)
    }

    /// Lists, quotes and emphasis count toward the same depth as blocks. A
    /// part that goes deeper is reported and left out, so that nothing
    /// after it recurses without bound or reaches a writer's own limit.
    fn shallow<'e>(&mut self, mut events: Events<'e>, origin: &Origin) -> Events<'e> {
        let nests = |e: &Event| match e {
            Event::Start(t) => !matches!(t, Tag::Paragraph | Tag::Item | Tag::Heading { .. } | Tag::Table(_) | Tag::TableHead | Tag::TableRow | Tag::TableCell | Tag::CodeBlock(_) | Tag::HtmlBlock | Tag::MetadataBlock(_)),
            _ => false,
        };
        let budget = MAX_DEPTH.saturating_sub(self.depth);
        let (mut level, mut i) = (0usize, 0);
        let mut stack: Vec<bool> = vec![];
        while i < events.len() {
            match &events[i].0 {
                Event::Start(_) => {
                    let n = nests(&events[i].0);
                    if n && level + 1 > budget {
                        let span = origin.span(&events[i].1);
                        self.diags.push(Diagnostic::error("N113", format!("lists, quotes, emphasis and blocks nest more than {MAX_DEPTH} deep")).at(span).help(DEEP_HELP));
                        // Leave out this part, up to its matching end.
                        let mut d = 0;
                        let mut j = i;
                        while j < events.len() {
                            match events[j].0 {
                                Event::Start(_) => d += 1,
                                Event::End(_) => d -= 1,
                                _ => {}
                            }
                            j += 1;
                            if d == 0 {
                                break;
                            }
                        }
                        events.drain(i..j);
                        continue;
                    }
                    level += usize::from(n);
                    stack.push(n);
                }
                Event::End(_) => level -= usize::from(stack.pop().unwrap_or(false)),
                _ => {}
            }
            i += 1;
        }
        events
    }

    fn fence(&mut self, r: &Raw, depth: usize) -> Option<Block> {
        let Raw::Fence { name, name_span, attrs, body, inner, span } = r else { return None };
        let id = attrs.id.as_ref().map(|i| i.0.clone());
        let span = span.clone();
        let mk = |kind| Some(Block { span: span.clone(), id: id.clone(), kind });
        let known: &[&str] = match name.as_str() {
            "theorem" | "lemma" | "proposition" | "corollary" | "definition" | "proof" | "example" | "remark" => &["title"],
            "note" | "warning" | "insight" => &["title"],
            "figure" => &["src", "alt", "width", "caption"],
            "table" => &["src"],
            "chart" => &[
                "type", "data", "x", "y", "series", "low", "high", "title", "x-label", "y-label", "x-min", "x-max", "y-min", "y-max", "highlight",
                "horizontal", "stack", "hline", "vline", "unit", "values", "height", "alt", "caption", "frame", "id", "frame-title",
                "transition", "duration", "autoplay", "hold", "print",
            ],
            "diagram" => &["direction", "highlight", "caption", "alt", "title"],
            "animation" => &["title", "transition", "duration", "autoplay", "hold", "print", "caption"],
            "frame" => &["title"],
            "columns" => &["ratio"],
            _ => &[],
        };
        for a in &attrs.list {
            if !known.contains(&a.key.as_str()) {
                let mut d = Diagnostic::error("N116", format!("`{}` is not an option of `{name}`", a.key)).at(a.span.clone());
                if let Some(s) = suggest(&a.key, known.iter().copied()) {
                    d = d.help(format!("did you mean `{s}`?"));
                } else if !known.is_empty() {
                    d = d.help(format!("`{name}` takes {}", known.join(", ")));
                }
                self.diags.push(d);
            }
        }
        // These values are drawn or read out as plain text.
        if matches!(name.as_str(), "chart" | "diagram" | "animation" | "figure") {
            let alt = name != "diagram";
            for a in attrs.list.iter().filter(|a| matches!(a.key.as_str(), "title" | "frame-title" | "x-label" | "y-label" | "unit" | "hline" | "vline") || alt && a.key == "alt") {
                self.plain_only(&a.key, &a.value, a.span.clone());
            }
        }
        let title_inl = |p: &mut Self| -> Vec<Inline> {
            match attrs.attr("title") {
                Some(t) => p.inline_attr(t),
                None => vec![],
            }
        };
        match name.as_str() {
            "abstract" => mk(BlockKind::Abstract(self.blocks(body, depth + 1))),
            "theorem" | "lemma" | "proposition" | "corollary" | "definition" | "proof" | "example" | "remark" => {
                let kind = match name.as_str() {
                    "theorem" => TheoremKind::Theorem,
                    "lemma" => TheoremKind::Lemma,
                    "proposition" => TheoremKind::Proposition,
                    "corollary" => TheoremKind::Corollary,
                    "definition" => TheoremKind::Definition,
                    "proof" => TheoremKind::Proof,
                    "example" => TheoremKind::Example,
                    _ => TheoremKind::Remark,
                };
                let title = title_inl(self);
                mk(BlockKind::Theorem { kind, title, body: self.blocks(body, depth + 1), number: None })
            }
            "note" | "warning" | "insight" => {
                let kind = match name.as_str() {
                    "note" => CalloutKind::Note,
                    "warning" => CalloutKind::Warning,
                    _ => CalloutKind::Insight,
                };
                let title = title_inl(self);
                mk(BlockKind::Callout { kind, title, body: self.blocks(body, depth + 1) })
            }
            "reveal" => mk(BlockKind::Reveal(self.blocks(body, depth + 1))),
            "notes" => {
                if !self.deck {
                    self.diags.push(Diagnostic::warning("N117", "speaker notes only appear in decks").at(name_span.clone()));
                }
                mk(BlockKind::Notes(self.blocks(body, depth + 1)))
            }
            "bibliography" => mk(BlockKind::Bibliography),
            "break" => mk(BlockKind::PageBreak),
            "columns" => {
                let mut cols = vec![];
                for c in body {
                    match c {
                        Raw::Fence { name, body, attrs, .. } if name == "column" => {
                            for a in &attrs.list {
                                self.diags.push(Diagnostic::error("N116", format!("`{}` is not an option of `column`", a.key)).at(a.span.clone()).help("a column takes no options; set widths with ratio= on columns"));
                            }
                            if let Some((_, at)) = &attrs.id {
                                self.diags.push(Diagnostic::error("N116", "a column takes no label").at(at.clone()).help("put the label on the block inside the column"));
                            }
                            cols.push(self.blocks(body, depth + 1))
                        }
                        Raw::Md(s) if self.text[s.clone()].trim().is_empty() => {}
                        other => {
                            let s = raw_span(other);
                            self.err("N118", "everything inside columns goes in a ::: column block", s);
                        }
                    }
                }
                if cols.len() < 2 {
                    self.err("N118", "columns needs at least two ::: column blocks inside it", name_span.clone());
                    return None;
                }
                if cols.len() > 4 {
                    self.err("N118", "at most four columns", name_span.clone());
                    return None;
                }
                let ratio = match attrs.attr("ratio") {
                    Some(r) => {
                        let v: Option<Vec<f64>> = r.value.split(':').map(|x| x.trim().parse::<f64>().ok().filter(|v| *v > 0.0 && *v < 100.0)).collect();
                        match v {
                            Some(v) if v.len() == cols.len() => v,
                            _ => {
                                self.err("N119", format!("ratio needs {} positive numbers such as \"2:1\"", cols.len()), r.span.clone());
                                vec![1.0; cols.len()]
                            }
                        }
                    }
                    None => vec![1.0; cols.len()],
                };
                mk(BlockKind::Columns { ratio, cols })
            }
            "column" => {
                self.err("N118", "a column belongs inside a :::: columns block", name_span.clone());
                None
            }
            "figure" => self.figure(attrs, body, inner.clone(), span.clone(), depth),
            "table" => self.table(attrs, body, span.clone(), name_span.clone(), depth),
            "chart" => self.chart(attrs, body, span.clone(), name_span.clone(), depth),
            "diagram" => self.diagram(attrs, inner.clone(), span.clone()),
            "animation" => self.animation(attrs, body, span.clone(), name_span.clone(), depth),
            "frame" => {
                self.err("N120", "a frame belongs inside an animation", name_span.clone());
                None
            }
            other => {
                const NAMES: &[&str] = &[
                    "abstract", "theorem", "lemma", "proposition", "corollary", "definition", "proof", "example", "remark", "note", "warning",
                    "insight", "figure", "table", "chart", "diagram", "animation", "frame", "reveal", "columns", "column", "notes",
                    "bibliography", "appendix", "break",
                ];
                let mut d = Diagnostic::error("N121", format!("unknown block `{other}`")).at(name_span.clone());
                if let Some(s) = suggest(other, NAMES.iter().copied()) {
                    d = d.help(format!("did you mean `{s}`?"));
                }
                self.diags.push(d);
                // Keep the content rather than dropping it.
                mk(BlockKind::Quote(self.blocks(body, depth + 1)))
            }
        }
    }

    /// Say so when text that prints as typed holds math.
    fn plain_only(&self, what: &str, text: &str, span: Span) {
        if has_math(text) {
            self.diags.push(
                Diagnostic::warning("N125", format!("math in `{what}` prints as typed"))
                    .at(span)
                    .help("this is plain text; write \u{3b1} for $\\alpha$, or put the formula in the caption"),
            );
        }
    }

    /// A title or caption written as an attribute: one run of Markdown text.
    fn inline_attr(&mut self, a: &Attr) -> Vec<Inline> {
        // Before, `\\` was the way to keep a backslash, as in `$\\alpha$`.
        // Now it is a TeX row break, so say so where it cannot be one.
        let b = a.md.as_bytes();
        // Inside a code span the text is shown as typed and has no TeX.
        let mut in_code = vec![false; b.len()];
        let mut open = false;
        for (k, c) in b.iter().enumerate() {
            if *c == b'`' {
                open = !open;
            }
            in_code[k] = open;
        }
        for k in 0..b.len().saturating_sub(2) {
            if in_code[k] {
                continue;
            }
            // A letter, `%`, a spacing command such as `\!` or `\,`, or an
            // escaped brace or bar: each read differently before.
            let was_command = b[k + 2].is_ascii_alphabetic() || b"%!,;:>{}|".contains(&b[k + 2]);
            if b[k] == b'\\' && b[k + 1] == b'\\' && was_command && (k == 0 || b[k - 1] != b'\\') {
                let end = k + 2 + b[k + 2..].iter().take_while(|c| c.is_ascii_alphabetic()).count().max(1);
                self.diags.push(
                    Diagnostic::warning("N127", format!("`{}` is a TeX row break and then `{}`", &a.md[k..end], &a.md[k + 2..end]))
                        .at(a.origin.at(k)..a.origin.at(end))
                        .help(format!("inside quotes only \\\" is an escape: write {} for the command", &a.md[k + 1..end])),
                );
            }
        }
        // The character in front keeps "1. The first case" a line of text
        // instead of a list. It is taken off again below.
        let s = format!("{MARK} {}", a.md);
        let lead = s.len() - a.md.len();
        let mut origin = Origin::from(a.origin.at(0));
        origin.0.extend(a.origin.0.iter().map(|(out, src)| (out + lead, *src)));
        let mut v: Vec<Inline> = vec![];
        for b in self.md_mapped(&s, &origin) {
            if !v.is_empty() {
                v.push(Inline::Text(" ".into()));
            }
            match b.kind {
                BlockKind::Para(p) => v.extend(p),
                BlockKind::Math { math, .. } => v.push(Inline::Math(math)),
                _ => {}
            }
        }
        if let Some(Inline::Text(t)) = v.first_mut() {
            *t = t.trim_start_matches(MARK).trim_start().to_string();
            if t.is_empty() {
                v.remove(0);
            }
        }
        v
    }

    /// Split body blocks into (visual blocks, caption inlines).
    fn caption_of(&mut self, blocks: Vec<Block>) -> (Vec<Block>, Vec<Inline>) {
        let mut visual = vec![];
        let mut cap: Vec<Inline> = vec![];
        for b in blocks {
            match b.kind {
                BlockKind::Para(v) => {
                    if !cap.is_empty() {
                        cap.push(Inline::Text(" ".into()));
                    }
                    cap.extend(v);
                }
                _ => visual.push(b),
            }
        }
        (visual, cap)
    }

    fn load_asset(&mut self, path: &str, span: Span) -> Option<Asset> {
        match assets::load(self.loader, path) {
            Ok(a) => {
                self.asset_bytes += a.bytes.len();
                if self.asset_bytes > assets::MAX_TOTAL {
                    self.err("N131", "assets add up to more than 200 MB", span);
                    return None;
                }
                Some(a)
            }
            Err(e) => {
                let mut d = Diagnostic::error(e.code, e.message).at(span);
                if let Some(h) = e.help {
                    d = d.help(h);
                }
                self.diags.push(d);
                None
            }
        }
    }

    fn figure(&mut self, attrs: &Attrs, body: &[Raw], _inner: Span, span: Span, depth: usize) -> Option<Block> {
        let id = attrs.id.as_ref().map(|i| i.0.clone());
        let blocks = self.blocks(body, depth + 1);
        let (visual, mut caption) = self.caption_of(blocks);
        if let Some(c) = attrs.attr("caption") {
            caption = self.inline_attr(c);
        }
        let alt = attrs.get("alt").unwrap_or("").to_string();
        if let Some(src) = attrs.attr("src") {
            if !visual.is_empty() {
                self.err("N132", "a figure with src= takes only caption text in its body", span.clone());
            }
            let asset = self.load_asset(&src.value, src.span.clone())?;
            if alt.is_empty() {
                self.diags.push(
                    Diagnostic::warning("N133", "this figure has no alt text").at(src.span.clone()).help("add alt=\"what the image shows\" for readers who cannot see it"),
                );
            }
            let width = match attrs.attr("width") {
                Some(w) => match w.value.trim_end_matches('%').parse::<f64>() {
                    Ok(v) if v > 0.0 && v <= 100.0 => Some(v / 100.0),
                    _ => {
                        self.err("N134", "width is a percentage of the text width, such as width=60%", w.span.clone());
                        None
                    }
                },
                None => None,
            };
            return Some(Block { span, id, kind: BlockKind::Image { asset, alt, caption, number: None, width } });
        }
        if visual.is_empty() {
            self.err("N132", "a figure needs src=\"file\" or a chart, diagram, image or animation inside it", span.clone());
            return None;
        }
        // A figure wrapping one visual block lends it the label and caption.
        if visual.len() == 1 {
            let mut v = visual.into_iter().next().unwrap();
            match &mut v.kind {
                BlockKind::Visual { caption: c, .. } | BlockKind::Image { caption: c, .. } | BlockKind::Animation { caption: c, .. } | BlockKind::Table { caption: c, .. } => {
                    if c.is_empty() {
                        *c = caption.clone();
                    }
                    if id.is_some() {
                        v.id = id.clone();
                    }
                    v.span = span;
                    return Some(v);
                }
                _ => return Some(Block { span, id, kind: BlockKind::Figure { body: vec![v], caption, alt, number: None } }),
            }
        }
        Some(Block { span, id, kind: BlockKind::Figure { body: visual, caption, alt, number: None } })
    }

    fn table(&mut self, attrs: &Attrs, body: &[Raw], span: Span, name_span: Span, depth: usize) -> Option<Block> {
        let id = attrs.id.as_ref().map(|i| i.0.clone());
        let blocks = self.blocks(body, depth + 1);
        let mut tables = vec![];
        let mut rest = vec![];
        for b in blocks {
            match b.kind {
                BlockKind::Table { table, .. } => tables.push(table),
                _ => rest.push(b),
            }
        }
        let (_, caption) = self.caption_of(rest);
        let table = if let Some(src) = attrs.attr("src") {
            if !tables.is_empty() {
                self.err("N135", "use either src= or a Markdown table, not both", span.clone());
            }
            let asset = self.load_raw(&src.value, src.span.clone())?;
            match Grid::from_csv(&asset) {
                Ok(g) => g.to_table(),
                Err(e) => {
                    self.err("N136", format!("could not read {}: {e}", src.value), src.span.clone());
                    return None;
                }
            }
        } else {
            match tables.len() {
                1 => tables.pop().unwrap(),
                0 => {
                    self.err("N135", "a table block needs one Markdown table or src=\"data.csv\"", name_span);
                    return None;
                }
                _ => {
                    self.err("N135", "a table block holds exactly one table", name_span);
                    return None;
                }
            }
        };
        Some(Block { span, id, kind: BlockKind::Table { table, caption, number: None } })
    }

    fn load_raw(&mut self, path: &str, span: Span) -> Option<Vec<u8>> {
        match assets::read_data(self.loader, path) {
            Ok(b) => Some(b),
            Err(e) => {
                let mut d = Diagnostic::error(e.code, e.message).at(span);
                if let Some(h) = e.help {
                    d = d.help(h);
                }
                self.diags.push(d);
                None
            }
        }
    }

    fn chart(&mut self, attrs: &Attrs, body: &[Raw], span: Span, name_span: Span, depth: usize) -> Option<Block> {
        let id = attrs.id.as_ref().map(|i| i.0.clone());
        let ty_attr = attrs.attr("type");
        let ty = match ty_attr {
            Some(t) => match ChartType::parse(&t.value) {
                Some(ty) => ty,
                None => {
                    self.err("N140", "type is one of line, scatter, bar, dot, histogram or heatmap", t.span.clone());
                    return None;
                }
            },
            None => ChartType::Line,
        };
        let blocks = self.blocks(body, depth + 1);
        let mut tables = vec![];
        let mut rest = vec![];
        for b in blocks {
            match b.kind {
                BlockKind::Table { table, .. } => tables.push(table),
                _ => rest.push(b),
            }
        }
        let (_, mut caption) = self.caption_of(rest);
        if let Some(c) = attrs.attr("caption") {
            caption = self.inline_attr(c);
        }
        let grid = match (attrs.attr("data"), tables.len()) {
            (Some(d), 0) => {
                let bytes = self.load_raw(&d.value, d.span.clone())?;
                match Grid::from_csv(&bytes) {
                    Ok(g) => g,
                    Err(e) => {
                        self.err("N136", format!("could not read {}: {e}", d.value), d.span.clone());
                        return None;
                    }
                }
            }
            (None, 1) => Grid::from_table(&tables[0]),
            (Some(d), _) => {
                self.err("N141", "use either data= or a Markdown table, not both", d.span.clone());
                return None;
            }
            (None, 0) => {
                self.err("N141", "a chart needs data: data=\"file.csv\" or a Markdown table inside it", name_span);
                return None;
            }
            (None, _) => {
                self.err("N141", "a chart holds exactly one data table", name_span);
                return None;
            }
        };
        let mut spec = ChartSpec::new(ty);
        let num = |p: &Self, k: &str| -> Option<f64> {
            let a = attrs.attr(k)?;
            match crate::data::number(&a.value) {
                Some(v) => Some(v),
                None => {
                    p.err("N142", format!("{k} must be a number"), a.span.clone());
                    None
                }
            }
        };
        let flag = |p: &Self, k: &str| -> bool {
            match attrs.attr(k) {
                None => false,
                Some(a) => match a.value.as_str() {
                    "true" => true,
                    "false" => false,
                    _ => {
                        p.err("N142", format!("{k} is true or false"), a.span.clone());
                        false
                    }
                },
            }
        };
        let list = |k: &str| -> Vec<String> { attrs.get(k).map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default() };
        spec.x = attrs.get("x").unwrap_or("").to_string();
        spec.y = list("y");
        spec.series = attrs.get("series").map(str::to_string);
        spec.low = attrs.get("low").map(str::to_string);
        spec.high = attrs.get("high").map(str::to_string);
        // Before 0.2.0 an omitted y could take a column before x. Now it
        // takes only those after, so a chart moved over may plot another
        // column. Say which ones are left out.
        if spec.y.is_empty() && !spec.x.is_empty() {
            let named: Vec<&str> = ["series", "low", "high", "frame", "id"].iter().filter_map(|k| attrs.get(k)).collect();
            if let Some(at) = grid.cols.iter().position(|c| *c == spec.x) {
                let before: Vec<&str> = grid.cols[..at].iter().map(String::as_str).filter(|c| !named.contains(c)).collect();
                if !before.is_empty() {
                    let x = attrs.attr("x").map_or(name_span.clone(), |a| a.span.clone());
                    self.diags.push(
                        Diagnostic::warning("N167", format!("y is not set, so the chart plots columns after `{}` and leaves out {}", spec.x, before.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(", ")))
                            .at(x)
                            .help("name the columns to plot with y=, which also keeps a private column out"),
                    );
                }
            }
        }
        spec.title = attrs.get("title").unwrap_or("").to_string();
        spec.x_label = attrs.get("x-label").unwrap_or("").to_string();
        spec.y_label = attrs.get("y-label").unwrap_or("").to_string();
        spec.unit = attrs.get("unit").unwrap_or("").to_string();
        spec.alt = attrs.get("alt").unwrap_or("").to_string();
        spec.x_min = num(self, "x-min");
        spec.x_max = num(self, "x-max");
        spec.y_min = num(self, "y-min");
        spec.y_max = num(self, "y-max");
        spec.highlight = list("highlight");
        spec.horizontal = flag(self, "horizontal");
        spec.stack = flag(self, "stack");
        spec.values = attrs.attr("values").map(|_| flag(self, "values"));
        if let Some(h) = attrs.attr("height") {
            match h.value.as_str() {
                "short" => spec.aspect = 0.4,
                "tall" => spec.aspect = 0.75,
                "square" => spec.aspect = 1.0,
                _ => self.err("N142", "height is short, tall or square", h.span.clone()),
            }
        }
        for (k, v) in [("hline", &mut spec.hline)] {
            if let Some(a) = attrs.attr(k) {
                for part in a.value.split(';') {
                    let (n, l) = part.split_once(':').unwrap_or((part, ""));
                    match crate::data::number(n) {
                        Some(x) => v.push((x, l.trim().to_string())),
                        None => self.err("N142", "hline is \"value: label\", several separated by ;", a.span.clone()),
                    }
                }
            }
        }
        if let Some(a) = attrs.attr("vline") {
            for part in a.value.split(';') {
                let (n, l) = part.split_once(':').unwrap_or((part, ""));
                spec.vline.push((n.trim().to_string(), l.trim().to_string()));
            }
        }
        let at = attrs.span.clone();
        if let Some((what, v)) = chart::too_large(&spec, &grid) {
            let d = Diagnostic::error("N146", format!("{what} is {v}, too large to draw"))
                .at(at)
                .help("chart values stay between -1e300 and 1e300; divide the column by a power of ten and name the scale with unit=");
            self.diags.push(d);
            return None;
        }
        if let Some(f) = attrs.attr("frame") {
            return self.framed_chart(attrs, f.value.clone(), spec, grid, caption, span);
        }
        for k in ["id", "frame-title", "transition", "duration", "autoplay", "hold", "print"] {
            if let Some(a) = attrs.attr(k) {
                let mut d = Diagnostic::error("N144", format!("`{k}` works only together with frame=")).at(a.span.clone());
                d = d.help(if k == "id" {
                    "id= names a column that follows each point between frames; a label is written {#fig:name}"
                } else {
                    "frame= names the column that says which frame each row belongs to"
                });
                self.diags.push(d);
            }
        }
        match chart::build(spec, grid) {
            Ok(c) => {
                self.unshown_highlight(&c, attrs);
                let uid = self.next_uid();
                let visual = Visual { chart: Some(c), diagram: None, uid };
                Some(Block { span, id, kind: BlockKind::Visual { visual: Box::new(visual), caption, number: None } })
            }
            Err(e) => {
                self.err("N143", e, at);
                None
            }
        }
    }

    /// Warn when `highlight` names a category on a chart that draws no mark
    /// per category, such as a line, so nothing would change.
    fn unshown_highlight(&self, c: &chart::Chart, attrs: &Attrs) {
        if let Some(h) = c.unshown_highlight() {
            let at = attrs.attr("highlight").map_or(&attrs.span, |a| &a.span).clone();
            let d = Diagnostic::warning("N147", format!("highlight=\"{h}\" names a category, and a {} cannot pick out a category", c.spec.ty.word().to_lowercase()))
                .at(at)
                .help("highlight a series here, or use a bar or dot chart to pick out a category");
            self.diags.push(d);
        }
    }

    /// A chart with `frame=`: one data table that becomes an animation, the
    /// same block that `::: animation` makes.
    fn framed_chart(&mut self, attrs: &Attrs, frame: String, spec: ChartSpec, grid: Grid, caption: Vec<Inline>, span: Span) -> Option<Block> {
        let mut title = spec.title.clone();
        let opt = |k: &str| attrs.get(k).map(str::to_string);
        let morph = attrs.get("transition") == Some("morph");
        let by = FrameSpec { frame, id: opt("id"), title: opt("frame-title"), morph };
        let framed = match frames::split(spec, &by, &grid) {
            Ok(f) => f,
            Err((key, e)) => {
                let at = attrs.attr(key).map_or(&attrs.span, |a| &a.span).clone();
                self.err(if key.is_empty() { "N143" } else { "N144" }, e, at);
                return None;
            }
        };
        if title.is_empty() {
            // Screen readers announce the animation by its title.
            title = framed.frames[0].1.name();
        }
        self.unshown_highlight(&framed.frames[0].1, attrs);
        let at = |k: &str| attrs.attr(k).map_or(&attrs.span, |a| &a.span).clone();
        // Titles taken from a column are plain text too.
        if by.title.as_deref().is_some_and(|t| grid.cols.iter().any(|c| c == t)) {
            if let Some((t, _)) = framed.frames.iter().find(|(t, _)| has_math(t)) {
                self.plain_only("frame-title", t, at("frame-title"));
            }
        }
        if let Some(w) = framed.warning {
            self.diags.push(Diagnostic::warning("N145", w).at(at("frame")).help("add a column that names each point, and set id= to it"));
        }
        if by.id.is_some() && !matches!(attrs.get("transition"), Some("morph" | "highlight")) {
            self.diags.push(Diagnostic::warning("N145", "id= has no effect with this transition, because no point moves").at(at("id")).help("add transition=morph"));
        }
        let frames = framed
            .frames
            .into_iter()
            .map(|(title, c)| {
                let visual = Box::new(Visual { chart: Some(c), diagram: None, uid: self.next_uid() });
                let block = Block { span: span.clone(), id: None, kind: BlockKind::Visual { visual, caption: vec![], number: None } };
                Frame { title, blocks: vec![block], span: span.clone() }
            })
            .collect();
        Some(self.playback(attrs, title, caption, frames, span))
    }

    fn diagram(&mut self, attrs: &Attrs, inner: Span, span: Span) -> Option<Block> {
        let id = attrs.id.as_ref().map(|i| i.0.clone());
        let body = &self.text[inner.clone()];
        match diagram::parse(body) {
            Ok(mut d) => {
                if let Some(dir) = attrs.attr("direction") {
                    match dir.value.as_str() {
                        "right" => d.down = false,
                        "down" => d.down = true,
                        _ => self.err("N150", "direction is right or down", dir.span.clone()),
                    }
                }
                d.highlight = attrs.get("highlight").map(|v| v.split(',').map(|s| s.trim().to_string()).collect()).unwrap_or_default();
                d.title = attrs.get("title").unwrap_or("").to_string();
                for h in &d.highlight {
                    if !d.nodes.iter().any(|n| n.label == *h || n.id == *h) {
                        self.err("N151", format!("highlight=\"{h}\" matches no box"), attrs.span.clone());
                    }
                }
                let mut at = inner.start;
                for l in body.split_inclusive('\n') {
                    if !l.trim_start().starts_with(['%', '/']) {
                        self.plain_only("a diagram label", l, at..at + l.trim_end().len());
                    }
                    at += l.len();
                }
                let caption = match attrs.attr("caption") {
                    Some(c) => self.inline_attr(c),
                    None => vec![],
                };
                let uid = self.next_uid();
                let visual = Visual { chart: None, diagram: Some(d), uid };
                Some(Block { span, id, kind: BlockKind::Visual { visual: Box::new(visual), caption, number: None } })
            }
            Err(e) => {
                let line_end = body[e.line..].find('\n').map_or(body.len(), |i| e.line + i);
                self.err("N152", e.message, inner.start + e.line..inner.start + line_end);
                None
            }
        }
    }

    fn animation(&mut self, attrs: &Attrs, body: &[Raw], span: Span, name_span: Span, depth: usize) -> Option<Block> {
        let mut frames = vec![];
        let mut rest = vec![];
        for r in body {
            match r {
                Raw::Fence { name, attrs: fa, body: fb, span: fs, .. } if name == "frame" => {
                    for a in &fa.list {
                        if a.key != "title" {
                            self.err("N116", format!("`{}` is not an option of `frame`", a.key), a.span.clone());
                        } else {
                            self.plain_only("title", &a.value, a.span.clone());
                        }
                    }
                    let blocks = self.blocks(fb, depth + 1);
                    frames.push(Frame { title: fa.get("title").unwrap_or("").to_string(), blocks, span: fs.clone() });
                }
                other => rest.push(other),
            }
        }
        let mut caption = vec![];
        for r in rest {
            let blocks = self.blocks(std::slice::from_ref(r), depth + 1);
            let (vis, cap) = self.caption_of(blocks);
            if !vis.is_empty() {
                self.err("N153", "only frames and caption text go in an animation", raw_span(r));
            }
            caption.extend(cap);
        }
        if let Some(c) = attrs.attr("caption") {
            caption = self.inline_attr(c);
        }
        if frames.len() < 2 {
            self.err("N153", "an animation needs at least two ::: frame blocks", name_span);
            return None;
        }
        if frames.len() > MAX_FRAMES {
            self.err("N153", format!("an animation holds at most {MAX_FRAMES} frames"), name_span);
            return None;
        }
        let title = attrs.get("title").unwrap_or("").to_string();
        Some(self.playback(attrs, title, caption, frames, span))
    }

    /// An animation block from its frames and the options that play it.
    fn playback(&mut self, attrs: &Attrs, title: String, caption: Vec<Inline>, frames: Vec<Frame>, span: Span) -> Block {
        let id = attrs.id.as_ref().map(|i| i.0.clone());
        let transition = match attrs.attr("transition") {
            None => Transition::Fade,
            Some(t) => match t.value.as_str() {
                "none" => Transition::None,
                "fade" => Transition::Fade,
                "slide" => Transition::Slide,
                "highlight" => Transition::Highlight,
                "morph" => Transition::Morph,
                _ => {
                    self.err("N154", "transition is none, fade, slide, highlight or morph", t.span.clone());
                    Transition::Fade
                }
            },
        };
        let dur = |p: &Self, k: &str, default: u32| -> u32 {
            match attrs.attr(k) {
                None => default,
                Some(a) => {
                    let v = a.value.as_str();
                    let ms = if let Some(x) = v.strip_suffix("ms") {
                        x.parse::<f64>().ok()
                    } else if let Some(x) = v.strip_suffix('s') {
                        x.parse::<f64>().ok().map(|s| s * 1000.0)
                    } else {
                        None
                    };
                    match ms {
                        Some(m) if (0.0..=20_000.0).contains(&m) => m as u32,
                        _ => {
                            p.err("N155", format!("{k} is a time such as 400ms or 2s, up to 20s"), a.span.clone());
                            default
                        }
                    }
                }
            }
        };
        let duration_ms = dur(self, "duration", 320);
        let hold_ms = dur(self, "hold", 2400);
        let autoplay = match attrs.attr("autoplay") {
            None => false,
            Some(a) => match a.value.as_str() {
                "true" => true,
                "false" => false,
                _ => {
                    self.diags.push(Diagnostic::error("N155", "autoplay is true or false").at(a.span.clone()).help("write autoplay=true to play the frames on their own"));
                    false
                }
            },
        };
        let print = match attrs.attr("print") {
            None => PrintPolicy::All,
            Some(p) => match p.value.as_str() {
                "all" => PrintPolicy::All,
                "final" => {
                    self.diags.push(
                        Diagnostic::warning("N156", "print=final leaves out the earlier frames in PDF and print").at(p.span.clone()).help("check that the last frame says everything the reader needs"),
                    );
                    PrintPolicy::Final
                }
                _ => {
                    self.err("N155", "print is all or final", p.span.clone());
                    PrintPolicy::All
                }
            },
        };
        let uid = self.next_uid();
        Block { span, id, kind: BlockKind::Animation { title, caption, frames, transition, duration_ms, autoplay, hold_ms, print, number: None, uid } }
    }

    fn slides(&mut self, raws: Vec<Raw>) -> Vec<Slide> {
        let mut groups: Vec<(Vec<Raw>, Span)> = vec![(vec![], 0..0)];
        for r in raws {
            match r {
                Raw::Break(s) => groups.push((vec![], s)),
                other => groups.last_mut().unwrap().0.push(other),
            }
        }
        let mut slides = vec![];
        for (raws, brk) in groups {
            let start = raws.first().map(raw_span).map_or(brk.end, |s| s.start);
            let end = raws.last().map(raw_span).map_or(brk.end, |s| s.end);
            let mut blocks = self.blocks(&raws, 0);
            if blocks.is_empty() {
                if !brk.is_empty() {
                    self.diags.push(Diagnostic::warning("N160", "this slide is empty").at(brk));
                }
                continue;
            }
            let mut title = vec![];
            let mut layout = SlideLayout::Content;
            let mut id = None;
            if let Some(pos) = blocks.iter().position(|b| matches!(b.kind, BlockKind::Heading { .. })) {
                if pos == 0 {
                    let h = blocks.remove(0);
                    if let BlockKind::Heading { text, layout: l, level, .. } = h.kind {
                        title = text;
                        id = h.id;
                        layout = match l.as_deref() {
                            Some("section") => SlideLayout::Section,
                            Some("statement") => SlideLayout::Statement,
                            Some("figure") => SlideLayout::Figure,
                            Some("title") => SlideLayout::Title,
                            Some("content") | None => {
                                if level == 1 && blocks.is_empty() {
                                    SlideLayout::Section
                                } else {
                                    SlideLayout::Content
                                }
                            }
                            Some(other) => {
                                self.diags.push(
                                    Diagnostic::error("N161", format!("unknown slide layout `{other}`")).at(h.span.clone()).help("layouts: content, section, statement, figure, title"),
                                );
                                SlideLayout::Content
                            }
                        };
                    }
                }
            }
            let mut notes = vec![];
            take_notes(&mut blocks, &mut notes);
            // Dropped here, before anything is numbered or cited, so that no
            // output can carry them and no reference list hints at them.
            if !self.meta.notes {
                notes.clear();
            }
            slides.push(Slide { title, layout, blocks, notes, span: start..end, id, number: 0 });
        }
        slides
    }
}

/// Move speaker notes out of a slide's blocks, however deep they sit, so
/// they are never shown to the audience.
fn take_notes(blocks: &mut Vec<Block>, notes: &mut Vec<Block>) {
    for mut b in std::mem::take(blocks) {
        match &mut b.kind {
            BlockKind::Notes(n) => {
                // Notes inside notes keep their place among the rest.
                for b in std::mem::take(n) {
                    match b.kind {
                        BlockKind::Notes(_) => take_notes(&mut vec![b], notes),
                        _ => notes.push(b),
                    }
                }
                continue;
            }
            BlockKind::Quote(v) | BlockKind::Abstract(v) | BlockKind::Reveal(v) => take_notes(v, notes),
            BlockKind::Theorem { body, .. } | BlockKind::Callout { body, .. } | BlockKind::Figure { body, .. } => take_notes(body, notes),
            BlockKind::Columns { cols, .. } => cols.iter_mut().for_each(|c| take_notes(c, notes)),
            BlockKind::Animation { frames, .. } => frames.iter_mut().for_each(|f| take_notes(&mut f.blocks, notes)),
            _ => {}
        }
        blocks.push(b);
    }
}

fn raw_span(r: &Raw) -> Span {
    match r {
        Raw::Md(s) | Raw::Break(s) => s.clone(),
        Raw::Fence { span, .. } | Raw::Math { span, .. } => span.clone(),
    }
}

type Events<'e> = Vec<(Event<'e>, std::ops::Range<usize>)>;

fn md_events(s: &str) -> Events<'_> {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_SMART_PUNCTUATION);
    opts.insert(Options::ENABLE_MATH);
    opts.insert(Options::ENABLE_HEADING_ATTRIBUTES);
    let mut cb = |l: md::BrokenLink| -> Option<(md::CowStr, md::CowStr)> {
        let r = l.reference.to_string();
        let t = r.trim();
        (t.starts_with('@') || t.starts_with('-') && t[1..].trim_start().starts_with('@') || t.starts_with('^'))
            .then(|| (md::CowStr::from(format!("amatl-ref:{t}")), md::CowStr::from("")))
    };
    md::Parser::new_with_broken_link_callback(s, opts, Some(&mut cb)).into_offset_iter().collect()
}

/// True when `$...$` in plain text was surely meant as a formula, and not as
/// two amounts of money.
pub(crate) fn has_math(s: &str) -> bool {
    s.contains('$')
        && md_events(s).iter().any(|(e, _)| match e {
            Event::InlineMath(t) | Event::DisplayMath(t) => t.contains(['\\', '^', '_', '=']) || t.chars().count() == 1,
            _ => false,
        })
}

/// Which marks Markdown read as text of their own in a paragraph or a list
/// item, the places where display math can stand.
fn placed(events: &Events, marks: &[usize]) -> Vec<bool> {
    let mut found = vec![false; marks.len()];
    let mut open: Vec<bool> = vec![];
    for (e, r) in events {
        match e {
            Event::Start(t) => open.push(matches!(t, Tag::Paragraph | Tag::Item)),
            Event::End(_) => {
                open.pop();
            }
            Event::Text(_) if r.len() == MARK.len_utf8() && open.last() == Some(&true) => {
                if let Ok(k) = marks.binary_search(&r.start) {
                    found[k] = true;
                }
            }
            _ => {}
        }
    }
    found
}

/// Walks pulldown-cmark events into blocks.
struct MdBuilder<'p, 'a, 'e> {
    p: &'p mut Parser<'a>,
    src: &'e str,
    origin: &'e Origin,
    /// Equations held out of `src`, by where their mark stands in it.
    held: &'e [(usize, Held)],
    events: &'e [(Event<'e>, std::ops::Range<usize>)],
    i: usize,
    /// Inside a `[@...]` group, whose text is not printed as typed.
    in_ref: bool,
}

impl<'a, 'e> MdBuilder<'_, 'a, 'e> {
    fn span(&self, r: &std::ops::Range<usize>) -> Span {
        self.origin.span(r)
    }

    /// The same source with a cursor on other events.
    fn sub<'s>(&'s mut self, events: &'s [(Event<'s>, std::ops::Range<usize>)], i: usize) -> MdBuilder<'s, 'a, 's> {
        MdBuilder { p: self.p, src: self.src, origin: self.origin, held: self.held, events, i, in_ref: self.in_ref }
    }

    /// Display math at the cursor, if that is what is there. A label may
    /// follow it on its line. `Some(None)` is math that could not be read.
    fn display(&mut self) -> Option<Option<Block>> {
        let (ev, range) = &self.events[self.i];
        if let Event::Text(_) = ev {
            let k = self.held.binary_search_by_key(&range.start, |h| h.0).ok()?;
            let h = &self.held[k].1;
            self.i += 1;
            return Some(self.p.display_math(h.tex.clone(), h.attrs.as_ref(), h.span.clone()));
        }
        let Event::DisplayMath(t) = ev else { return None };
        self.i += 1;
        let mut end = range.end;
        let line = self.src[end..].lines().next().unwrap_or("").trim_end();
        let label = line.trim_start();
        let mut attrs = None;
        if label.starts_with("{#") {
            let at = end + line.len() - label.len();
            match parse_attrs(label, self.origin.at(at)) {
                Ok(a) => attrs = Some(a),
                Err((m, s)) => self.p.err("N111", m, s),
            }
            end += line.len();
            while self.events.get(self.i).is_some_and(|(e, r)| matches!(e, Event::Text(_)) && r.end <= end) {
                self.i += 1;
            }
        }
        let origin = self.origin;
        let tex_at = range.start + 2;
        // Markdown hands over the TeX without the `>` and indents it took
        // off each line. Walk both to find where each byte came from.
        let src = &self.src[tex_at.min(range.end)..range.end];
        let mut map = Vec::with_capacity(t.len() + 1);
        let mut j = 0;
        for c in t.chars() {
            while j < src.len() && !src[j..].starts_with(c) {
                j += src[j..].chars().next().map_or(1, char::len_utf8);
            }
            map.extend((0..c.len_utf8()).map(|k| j + k));
            j = (j + c.len_utf8()).min(src.len());
        }
        map.push(j);
        Some(self.p.equation(t, &|i| origin.at(tex_at + map.get(i).copied().unwrap_or(i)), attrs.as_ref(), origin.span(&(range.start..end))))
    }

    /// The rest of a paragraph, with display math as blocks of its own.
    fn paragraph(&mut self, span: Span) -> Vec<Block> {
        let mut out = vec![];
        let mut run = vec![];
        while self.i < self.events.len() {
            if let Event::End(TagEnd::Paragraph) = self.events[self.i].0 {
                self.i += 1;
                break;
            }
            if let Some(math) = self.display() {
                out.extend(split_para(merge_text(std::mem::take(&mut run)), span.clone()));
                out.extend(math);
            } else {
                run.extend(self.inline_one());
            }
        }
        out.extend(split_para(merge_text(run), span));
        out
    }

    fn blocks(&mut self, until: Option<TagEnd>) -> Vec<Block> {
        let mut out = vec![];
        while self.i < self.events.len() {
            let (ev, range) = &self.events[self.i];
            let span = self.span(range);
            self.i += 1;
            match ev {
                Event::End(t) if Some(*t) == until => return out,
                Event::Start(Tag::Paragraph) => out.extend(self.paragraph(span)),
                Event::Start(Tag::Heading { level, id, attrs, classes }) => {
                    // The markdown parser drops one-letter attributes, so `{-}`
                    // is read from the heading's own line.
                    let line = self.p.text.get(span.clone()).unwrap_or("").lines().next().unwrap_or("").trim_end();
                    let short = line.ends_with('}') && line.rfind('{').is_some_and(|o| line[o + 1..line.len() - 1].split_whitespace().any(|w| w == "-"));
                    let unnumbered = short || classes.iter().any(|c| c.as_ref() == "unnumbered");
                    let lvl = *level as u8;
                    let mut text = self.inlines(TagEnd::Heading(*level));
                    let mut layout = None;
                    for (k, v) in attrs {
                        match (k.as_ref(), v) {
                            ("layout", Some(v)) => layout = Some(v.to_string()),
                            (k, _) => self.p.diags.push(Diagnostic::warning("N162", format!("headings take only an id, layout= and {{-}}, not `{k}`")).at(span.clone())),
                        }
                    }
                    trim_inlines(&mut text);
                    out.push(Block { span, id: id.as_ref().map(|s| s.to_string()), kind: BlockKind::Heading { level: lvl, text, number: None, layout, appendix: false, unnumbered } });
                }
                Event::Start(Tag::BlockQuote(_)) => {
                    let b = self.blocks(Some(TagEnd::BlockQuote(None)));
                    out.push(Block { span, id: None, kind: BlockKind::Quote(b) });
                }
                Event::Start(Tag::CodeBlock(kind)) => {
                    if matches!(kind, md::CodeBlockKind::Indented) {
                        let mut at = range.start;
                        for l in self.src[range.clone()].split_inclusive('\n') {
                            self.stray_block(at + l.len() - l.trim_start().len());
                            at += l.len();
                        }
                    }
                    let lang = match kind {
                        md::CodeBlockKind::Fenced(l) => l.split_whitespace().next().unwrap_or("").to_string(),
                        md::CodeBlockKind::Indented => String::new(),
                    };
                    let mut text = String::new();
                    while self.i < self.events.len() {
                        let (e, _) = &self.events[self.i];
                        self.i += 1;
                        match e {
                            Event::Text(t) => text += t,
                            Event::End(TagEnd::CodeBlock) => break,
                            _ => {}
                        }
                    }
                    if text.ends_with('\n') {
                        text.pop();
                    }
                    out.push(Block { span, id: None, kind: BlockKind::Code { lang, text } });
                }
                Event::Start(Tag::List(start)) => {
                    let mut items = vec![];
                    while self.i < self.events.len() {
                        let (e, _) = &self.events[self.i];
                        self.i += 1;
                        match e {
                            Event::Start(Tag::Item) => {
                                let b = self.item();
                                items.push(ListItem { blocks: b });
                            }
                            Event::End(TagEnd::List(_)) => break,
                            _ => {}
                        }
                    }
                    out.push(Block { span, id: None, kind: BlockKind::List { start: *start, items } });
                }
                Event::Start(Tag::Table(al)) => {
                    let align = al
                        .iter()
                        .map(|a| match a {
                            md::Alignment::Right => crate::data::Align::Right,
                            md::Alignment::Center => crate::data::Align::Center,
                            _ => crate::data::Align::Left,
                        })
                        .collect();
                    let mut head = vec![];
                    let mut rows: Vec<Vec<Vec<Inline>>> = vec![];
                    let mut in_head = false;
                    while self.i < self.events.len() {
                        let (e, _) = &self.events[self.i];
                        self.i += 1;
                        match e {
                            Event::Start(Tag::TableHead) => in_head = true,
                            Event::End(TagEnd::TableHead) => in_head = false,
                            Event::Start(Tag::TableRow) => rows.push(vec![]),
                            Event::Start(Tag::TableCell) => {
                                let c = self.inlines(TagEnd::TableCell);
                                if in_head {
                                    head.push(c);
                                } else if let Some(r) = rows.last_mut() {
                                    r.push(c);
                                }
                            }
                            Event::End(TagEnd::Table) => break,
                            _ => {}
                        }
                    }
                    let mut table = Table { head, rows, align };
                    // Numeric columns align right unless the author chose.
                    let g = crate::data::Grid::from_table(&table);
                    for (i, a) in table.align.iter_mut().enumerate() {
                        if *a == crate::data::Align::Left && al.get(i) == Some(&md::Alignment::None) {
                            let any = g.rows.iter().any(|r| r.get(i).is_some_and(|c| !c.is_empty()));
                            if any && g.rows.iter().all(|r| r.get(i).is_none_or(|c| c.is_empty() || crate::data::number(c).is_some())) {
                                *a = crate::data::Align::Right;
                            }
                        }
                    }
                    out.push(Block { span, id: None, kind: BlockKind::Table { table, caption: vec![], number: None } });
                }
                Event::Rule => out.push(Block { span, id: None, kind: BlockKind::Rule }),
                Event::Html(h) => {
                    self.p.diags.push(Diagnostic::warning("N163", "raw HTML is shown as text").at(span.clone()).help("Amatl writes every output itself; use a block such as ::: note"));
                    out.push(Block { span, id: None, kind: BlockKind::Para(vec![Inline::Text(h.trim_end().to_string())]) });
                }
                Event::Start(Tag::HtmlBlock) => {}
                Event::End(TagEnd::HtmlBlock) => {}
                _ => {}
            }
        }
        out
    }

    /// List items hold blocks; tight items hold bare text.
    fn item(&mut self) -> Vec<Block> {
        let mut out = vec![];
        let mut loose: Vec<Inline> = vec![];
        let mut loose_span = 0..0;
        while self.i < self.events.len() {
            if let Some(math) = self.display() {
                out.extend(split_para(std::mem::take(&mut loose), loose_span.clone()));
                out.extend(math);
                continue;
            }
            let (ev, range) = &self.events[self.i];
            match ev {
                Event::End(TagEnd::Item) => {
                    self.i += 1;
                    break;
                }
                Event::Start(Tag::Paragraph | Tag::List(_) | Tag::CodeBlock(_) | Tag::BlockQuote(_) | Tag::Heading { .. } | Tag::Table(_)) | Event::Rule => {
                    if !loose.is_empty() {
                        out.extend(split_para(std::mem::take(&mut loose), loose_span.clone()));
                    }
                    out.extend(self.one_block());
                }
                _ => {
                    if loose.is_empty() {
                        loose_span = self.span(range);
                    }
                    let mut v = self.inline_one();
                    loose.append(&mut v);
                }
            }
        }
        if !loose.is_empty() {
            out.extend(split_para(loose, loose_span));
        }
        out
    }

    fn one_block(&mut self) -> Vec<Block> {
        // Run the block loop for exactly one top-level construct.
        let start = self.i;
        let (ev, _) = &self.events[start];
        let end_tag = match ev {
            Event::Start(t) => Some(t.to_end()),
            _ => None,
        };
        match end_tag {
            None => {
                let b = self.sub(&self.events[start..start + 1], 0).blocks(None);
                self.i = start + 1;
                b
            }
            Some(end) => {
                // Find the matching end at the same depth.
                let mut depth = 0;
                let mut j = start;
                while j < self.events.len() {
                    match &self.events[j].0 {
                        Event::Start(t) if t.to_end() == end => depth += 1,
                        Event::End(t) if *t == end => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                let b = self.sub(&self.events[start..(j + 1).min(self.events.len())], 0).blocks(None);
                self.i = j + 1;
                b
            }
        }
    }

    fn inlines(&mut self, end: TagEnd) -> Vec<Inline> {
        let mut out = vec![];
        while self.i < self.events.len() {
            if let Event::End(t) = &self.events[self.i].0 {
                if *t == end {
                    self.i += 1;
                    break;
                }
            }
            out.extend(self.inline_one());
        }
        merge_text(out)
    }

    /// Warn about `::: name` that Markdown reads as text, because it is
    /// indented or quoted. Notes written so would be shown to the audience.
    fn stray_block(&mut self, at: usize) {
        let word = self.src[at..].trim_start_matches(':').trim_start_matches([' ', '\t']);
        let colons = self.src.len() - at - self.src[at..].trim_start_matches(':').len();
        if colons < 3 || self.in_ref || !word.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return;
        }
        let starts_line = self.src[..at].chars().rev().take_while(|c| *c != '\n').take(200).all(|c| " \t>-+*.)".contains(c) || c.is_ascii_digit());
        if starts_line {
            let len = self.src[at..].lines().next().unwrap_or("").trim_end().len();
            self.p.diags.push(
                Diagnostic::warning("N126", "this `:::` line is printed as typed, and so is the block it was meant to open")
                    .at(self.span(&(at..at + len)))
                    .help("start the line at the left margin, outside lists and quotes"),
            );
        }
    }

    /// Warn about `@fig:x` written without brackets: Pandoc readers expect
    /// it to work, but here only `[@fig:x]` is a reference, and the bare
    /// form would print as typed.
    fn bare_refs(&mut self, range: &std::ops::Range<usize>) {
        if self.in_ref {
            return;
        }
        let raw = &self.src[range.clone()];
        let mut from = 0;
        while let Some(k) = raw[from..].find('@') {
            let at = from + k;
            from = at + 1;
            let head = &self.src[..range.start + at];
            // `[see @fig:x]` is not a group: one starts with its @ or with -@.
            let bracket = head.strip_suffix('[').filter(|h| !h.ends_with('\\'));
            let head = bracket.unwrap_or(head);
            if bracket.is_none() && head.chars().next_back().is_some_and(|c| !(c.is_whitespace() || c == '(')) {
                continue;
            }
            let rest = &raw[at + 1..];
            let end = rest.find(|c: char| !(c.is_alphanumeric() || matches!(c, ':' | '-' | '_' | '.'))).unwrap_or(rest.len());
            let key = rest[..end].trim_end_matches('.');
            let r = range.start + at..range.start + at + 1 + key.len();
            let Some((_, label)) = key.split_once(':').filter(|(pre, _)| crate::resolve::PREFIXES.contains(pre)) else {
                if !key.is_empty() {
                    let span = self.span(&r);
                    self.p.bare_at.push((key.to_string(), span));
                }
                continue;
            };
            if label.is_empty() {
                continue;
            }
            let d = if bracket.is_some() {
                Diagnostic::error("N104", format!("`[@{key}` does not start a reference here")).help("a reference has no brackets inside it and no link address after it")
            } else {
                Diagnostic::warning("N123", format!("`@{key}` is printed as typed")).help(format!("a reference needs brackets of its own: [@{key}]"))
            };
            let d = d.at(self.span(&r));
            self.p.diags.push(d);
        }
    }

    /// Consume one inline event (and its children).
    fn inline_one(&mut self) -> Vec<Inline> {
        let (ev, range) = &self.events[self.i];
        let span = self.span(range);
        self.i += 1;
        match ev {
            Event::Text(t) => {
                self.bare_refs(range);
                self.stray_block(range.start);
                // Dollars that open nothing arrive one at a time.
                let at = range.start;
                if self.src[at..].starts_with("$$") && !self.src[..at].ends_with(['$', '\\']) {
                    self.p.diags.push(
                        Diagnostic::warning("N301", "`$$` is printed as typed: no second `$$` closes it here")
                            .at(self.span(&(at..at + 2)))
                            .help("close the formula in the same paragraph or list item, or write \\$\\$ for the characters"),
                    );
                }
                vec![Inline::Text(t.to_string())]
            }
            Event::Code(t) => vec![Inline::Code(t.to_string())],
            Event::SoftBreak => vec![Inline::SoftBreak],
            Event::HardBreak => vec![Inline::HardBreak],
            Event::InlineHtml(h) | Event::Html(h) => {
                self.p.diags.push(Diagnostic::warning("N163", "raw HTML is shown as text").at(span));
                vec![Inline::Text(h.to_string())]
            }
            Event::InlineMath(t) => {
                // `$5 and $10`: a closing $ before a digit is money, not math.
                let after = self.src[range.end..].chars().next();
                if after.is_some_and(|c| c.is_ascii_digit()) {
                    return vec![Inline::Text(self.src[range.clone()].to_string())];
                }
                let tex_at = range.start + 1;
                let origin = self.origin;
                match self.p.math(t, &|i| origin.at(tex_at + i)) {
                    Some(m) if m.diagram().is_some() => {
                        self.p.diags.push(
                            Diagnostic::error("N302", "a tikzcd diagram does not fit in a line of text")
                                .at(origin.at(range.start)..origin.at(range.end))
                                .help("put it between $$ marks on lines of their own"),
                        );
                        vec![]
                    }
                    Some(m) => vec![Inline::Math(m)],
                    None => vec![Inline::Code(t.to_string())],
                }
            }
            Event::DisplayMath(t) => {
                // Set apart only in a paragraph of its own. In a heading or a
                // table cell it is part of the line.
                let tex_at = range.start + 2;
                let origin = self.origin;
                match self.p.math(t, &|i| origin.at(tex_at + i)) {
                    Some(m) if m.diagram().is_some() => {
                        self.p.diags.push(
                            Diagnostic::error("N302", "a tikzcd diagram does not fit in a heading or table cell")
                                .at(origin.at(range.start)..origin.at(range.end))
                                .help("put it between $$ marks on lines of their own"),
                        );
                        vec![]
                    }
                    Some(m) => vec![Inline::Math(m)],
                    None => vec![],
                }
            }
            Event::Start(Tag::Emphasis) => vec![Inline::Emph(self.inlines(TagEnd::Emphasis))],
            Event::Start(Tag::Strong) => vec![Inline::Strong(self.inlines(TagEnd::Strong))],
            Event::Start(Tag::Strikethrough) => vec![Inline::Strike(self.inlines(TagEnd::Strikethrough))],
            Event::Start(Tag::Link { dest_url, link_type, .. }) => {
                // `[a][@thm:x]` is one link to Markdown, and `[a]` its text.
                if dest_url.starts_with("amatl-ref:") && !matches!(link_type, md::LinkType::ShortcutUnknown) {
                    self.p.diags.push(
                        Diagnostic::error("N104", "two bracket groups in a row read as one link, and the first would be lost")
                            .at(span.clone())
                            .help("put a space or a word between them: [@thm:a] and [@thm:b], or [@thm:a; @thm:b]"),
                    );
                }
                let outer = self.in_ref;
                self.in_ref |= dest_url.starts_with("amatl-ref:");
                let body = self.inlines(TagEnd::Link);
                self.in_ref = outer;
                if let Some(raw) = dest_url.strip_prefix("amatl-ref:") {
                    if let Some(label) = raw.strip_prefix('^') {
                        return vec![Inline::Footnote { label: label.to_string(), number: 0 }];
                    }
                    return vec![Inline::Pending { raw: raw.to_string(), span }];
                }
                match crate::esc::safe_href(dest_url) {
                    Some(href) => {
                        if let Some(id) = href.strip_prefix('#') {
                            self.p.anchor_links.push((id.to_string(), span));
                        }
                        vec![Inline::Link { href, body }]
                    }
                    None => {
                        self.p.diags.push(Diagnostic::warning("N164", format!("link to `{dest_url}` was removed: only http, https, mailto, doi and relative links are kept")).at(span).help("a relative link uses / between folders and does not start with //; write https:// for another site"));
                        body
                    }
                }
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                let alt_inl = self.inlines(TagEnd::Image);
                let alt = plain(&alt_inl);
                match self.p.load_asset(dest_url, span) {
                    Some(a) => vec![Inline::Image { asset: Box::new(AssetRef(a)), alt }],
                    None => vec![],
                }
            }
            Event::Start(t) => {
                // Unknown container: keep its text.
                let end = t.to_end();
                self.inlines(end)
            }
            _ => vec![],
        }
    }
}

/// A run of text as a paragraph, or as an image when that is all it holds.
fn split_para(inl: Vec<Inline>, span: Span) -> Vec<Block> {
    let mut out = vec![];
    let mut cur: Vec<Inline> = vec![];
    let push_cur = |cur: &mut Vec<Inline>, out: &mut Vec<Block>| {
        trim_inlines(cur);
        if !cur.is_empty() {
            out.push(Block { span: span.clone(), id: None, kind: BlockKind::Para(std::mem::take(cur)) });
        }
    };
    let only_image = inl.iter().filter(|i| !matches!(i, Inline::SoftBreak) && !matches!(i, Inline::Text(t) if t.trim().is_empty())).count() == 1
        && inl.iter().any(|i| matches!(i, Inline::Image { .. }));
    for i in inl {
        match i {
            Inline::Image { asset, alt } if only_image => {
                out.push(Block { span: span.clone(), id: None, kind: BlockKind::Image { asset: asset.0, alt, caption: vec![], number: None, width: None } });
            }
            other => cur.push(other),
        }
    }
    push_cur(&mut cur, &mut out);
    out
}

fn merge_text(v: Vec<Inline>) -> Vec<Inline> {
    let mut out: Vec<Inline> = vec![];
    for i in v {
        match (out.last_mut(), i) {
            (Some(Inline::Text(a)), Inline::Text(b)) => a.push_str(&b),
            (_, i) => out.push(i),
        }
    }
    out
}

fn trim_inlines(v: &mut Vec<Inline>) {
    while matches!(v.last(), Some(Inline::SoftBreak | Inline::HardBreak)) {
        v.pop();
    }
    while matches!(v.first(), Some(Inline::SoftBreak | Inline::HardBreak)) {
        v.remove(0);
    }
    if let Some(Inline::Text(t)) = v.last_mut() {
        let n = t.trim_end().len();
        t.truncate(n);
        if t.is_empty() {
            v.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::NoFiles;

    fn doc(t: &str) -> (Document, Vec<Diagnostic>) {
        let d = Diags::default();
        let doc = document(t, &NoFiles, None, &d);
        (doc, d.take())
    }

    #[test]
    fn heading_and_text_compile_without_boilerplate() {
        let (d, diags) = doc("# Hello\n\nA paragraph.\n");
        assert!(diags.is_empty(), "{diags:?}");
        assert_eq!(d.meta.title, "Hello");
        assert_eq!(d.blocks.len(), 2);
    }

    #[test]
    fn north_star_example() {
        let t = "---\ntitle: An Introduction to Bayesian Inference\nauthor: Ada Lovelace\ntheme: monograph\n---\n\n# The central idea\n\nBayesian inference combines what we know with what we observe.\n\n$$\np(\\theta \\mid y) = \\frac{p(y \\mid \\theta)p(\\theta)}{p(y)}\n$$\n\n::: note\nThe posterior becomes the prior for the next observation.\n:::\n";
        let (d, diags) = doc(t);
        assert!(diags.is_empty(), "{diags:?}");
        assert!(matches!(d.blocks[2].kind, BlockKind::Math { .. }));
        assert!(matches!(d.blocks[3].kind, BlockKind::Callout { kind: CalloutKind::Note, .. }));
    }

    #[test]
    fn equation_labels_on_the_closing_line() {
        let (d, diags) = doc("$$\nx = 1\n$$ {#eq:one}\n\nSee [@eq:one].\n");
        assert!(diags.is_empty(), "{diags:?}");
        assert_eq!(d.blocks[0].id.as_deref(), Some("eq:one"));
        assert!(matches!(&d.blocks[1].kind, BlockKind::Para(v) if v.iter().any(|i| matches!(i, Inline::Pending { raw, .. } if raw == "@eq:one"))));
    }

    #[test]
    fn nested_fences_and_code_are_literal() {
        let t = "::::: theorem {#thm:a title=\"Bayes\"}\nText\n```\n:::\nnot a fence\n```\n:::::\n";
        let (d, diags) = doc(t);
        assert!(diags.is_empty(), "{diags:?}");
        match &d.blocks[0].kind {
            BlockKind::Theorem { body, .. } => assert!(body.iter().any(|b| matches!(&b.kind, BlockKind::Code { text, .. } if text.contains(":::")))),
            k => panic!("{k:?}"),
        }
    }

    /// A line of `---` in a deck starts a slide even right after text,
    /// where Markdown would make the text a heading.
    #[test]
    fn a_rule_right_after_text_starts_a_slide() {
        let (d, diags) = doc("---\nkind: deck\n---\n\n# First\n\nVisible\n---\n# Second\n\nSecond body\n");
        // Before 0.2.0 this was a heading, so it is said out loud.
        assert_eq!(diags.iter().map(|d| (d.code, d.span.clone().unwrap())).collect::<Vec<_>>(), [("N168", 37..40)], "{diags:?}");
        assert_eq!(d.slides.len(), 2, "{:?}", d.slides);
        assert_eq!(d.slides[1].title, vec![Inline::Text("Second".into())]);
        assert!(matches!(&d.slides[0].blocks[..], [Block { kind: BlockKind::Para(_), .. }]), "{:?}", d.slides[0].blocks);
        // Indented under a list item it is still the item's own.
        let (d, _) = doc("---\nkind: deck\n---\n\n# First\n\n- a\n  ---\n");
        assert_eq!(d.slides.len(), 1);
    }

    /// Options that 0.2.0 took without a word: math in a frame title, any
    /// option on a column, and an autoplay that is not true or false.
    #[test]
    fn every_option_is_checked() {
        let chart = |o: &str| format!("::: chart {{type=scatter x=x y=y frame=t {o}}}\n|t|x|y|\n|---|---|---|\n|1|1|1|\n|2|2|3|\n:::\n");
        let codes = |t: &str| doc(t).1.iter().map(|d| (d.code, t[d.span.clone().unwrap()].to_string())).collect::<Vec<_>>();
        assert_eq!(codes(&chart("frame-title=\"Dose $x^2$ {}\"")), [("N125", "frame-title=\"Dose $x^2$ {}\"".to_string())]);
        assert_eq!(codes(&chart("autoplay=tru")), [("N155", "autoplay=tru".to_string())]);
        let from_column = "::: chart {type=scatter x=x y=y frame=t frame-title=label}\n|t|x|y|label|\n|---|---|---|---|\n|1|1|1|`Dose $x^2$`|\n|2|2|3|`Dose $y^2$`|\n:::\n";
        assert_eq!(codes(from_column), [("N125", "frame-title=label".to_string())]);
        assert!(codes(&chart("autoplay=false")).is_empty());
        assert!(codes(&chart("autoplay=true")).is_empty());
        let t = "::::: animation {autoplay=yes}\n::: frame\nA\n:::\n::: frame\nB\n:::\n:::::\n";
        assert_eq!(codes(t), [("N155", "autoplay=yes".to_string())]);
        let t = ":::: columns\n::: column {unknown=true}\nLeft.\n:::\n::: column {#c:x}\nRight.\n:::\n::::\n";
        let d = doc(t).1;
        assert_eq!(d.iter().map(|d| (d.code, &t[d.span.clone().unwrap()])).collect::<Vec<_>>(), [("N116", "unknown=true"), ("N116", "#c:x")], "{d:?}");
        assert!(d.iter().all(|d| d.help.is_some()), "{d:?}");
    }

    #[test]
    fn unknown_blocks_and_attributes_are_reported_not_dropped() {
        let (d, diags) = doc("::: theorm\nkept\n:::\n");
        assert!(diags[0].message.contains("unknown block"));
        assert_eq!(diags[0].help.as_deref(), Some("did you mean `theorem`?"));
        assert!(!d.blocks.is_empty());
        let (_, diags) = doc("::: note {colour=red}\nx\n:::\n");
        assert!(diags[0].message.contains("not an option"));
    }

    /// Every place that takes math takes macros, and an error there points at
    /// the use.
    #[test]
    fn macros_work_and_fail_in_every_place() {
        let head = "---\ntitle: T\nmacros:\n  \\good: \\mathbb{N}\n  \\bad: x + \\nosuch\n---\n\n";
        for place in [
            "Inline $@$.\n",
            "# Heading $@$\n",
            "$$\n@\n$$\n",
            "$$ @ $$ {#eq:a}\n",
            "Text then $$@$$ and more.\n",
            "- item $@$\n- item $$@$$\n",
            "> quote $@$\n",
            "| a | b |\n|---|---|\n| $@$ | 1 |\n",
            "::: table\n| a |\n|---|\n| 1 |\n\nCaption $@$.\n:::\n",
            "::: theorem {title=\"On $@$\"}\nx\n:::\n",
            "::: note {title=\"On $@$\"}\nx\n:::\n",
            "::: chart {type=line x=a y=b}\n| a | b |\n|---|---|\n| 1 | 2 |\n| 2 | 3 |\n\nCaption $@$.\n:::\n",
            ":::: animation {caption=\"On $@$\"}\n::: frame\n$@$\n:::\n::: frame\n$$@$$\n:::\n::::\n",
            "Note.[^a]\n\n[^a]: See $@$.\n",
            ":::: appendix\n# App $@$\n::::\n",
        ] {
            let t = head.to_string() + &place.replace('@', "\\good");
            let diags = Diags::default();
            let d = crate::compile(&t, &NoFiles, None, &diags);
            let diags = diags.take();
            assert!(diags.is_empty(), "{place}: {diags:?}");
            let s = format!("{d:?}");
            assert!(s.contains("ℕ") && !s.contains("Code(\""), "{place}: {s}");
            let t = head.to_string() + &place.replace('@', "\\bad");
            let errs = crate::compile_errors(&t);
            assert!(!errs.is_empty(), "{place}");
            for e in errs {
                assert!(e.message.ends_with("from the macro `\\bad`"), "{place}: {e:?}");
                assert_eq!(&t[e.span.clone().unwrap()], "\\bad", "{place}");
            }
        }
    }

    #[test]
    fn unclosed_things_are_errors_with_spans() {
        for t in ["::: note\nnever closed\n", "$$\nx\n", "::: note {title=\"x}\n:::\n"] {
            let (_, diags) = doc(t);
            assert!(diags.iter().any(|d| d.severity == crate::diag::Severity::Error && d.span.is_some()), "{t}: {diags:?}");
        }
    }

    #[test]
    fn currency_is_not_math() {
        let (d, _) = doc("It cost $5 and $10 today.\n");
        let BlockKind::Para(v) = &d.blocks[0].kind else { panic!() };
        assert!(!v.iter().any(|i| matches!(i, Inline::Math(_))), "{v:?}");
    }

    #[test]
    fn raw_html_is_text() {
        let (d, diags) = doc("<script>alert(1)</script>\n\nHi <b>x</b>\n");
        assert!(diags.iter().all(|d| d.code == "N163"));
        assert!(matches!(&d.blocks[0].kind, BlockKind::Para(v) if matches!(&v[0], Inline::Text(t) if t.contains("<script>"))));
    }

    #[test]
    fn bare_references_are_flagged() {
        let (_, diags) = doc("See @fig:z, mail a@fig:b.com, ask @someone, cite [@fig:a] and [-@eq:b; @sec:c].\n");
        let bare: Vec<_> = diags.iter().filter(|d| d.code == "N123").collect();
        assert_eq!(bare.len(), 1, "{diags:?}");
        assert!(bare[0].message.contains("@fig:z"));
    }

    #[test]
    fn deck_splits_on_rules_and_takes_titles() {
        let t = "---\nkind: deck\ntitle: T\n---\n\n# One\n\nText\n\n---\n\n# Two {layout=statement}\n\nBig idea\n\n::: notes\nSay this.\n:::\n";
        let (d, diags) = doc(t);
        assert!(diags.is_empty(), "{diags:?}");
        assert_eq!(d.slides.len(), 2);
        assert_eq!(d.slides[1].layout, SlideLayout::Statement);
        assert_eq!(d.slides[1].notes.len(), 1);
    }

    #[test]
    fn inline_chart_data() {
        let t = "::: chart {#fig:l type=line x=epoch y=loss}\n| epoch | loss |\n|---|---|\n| 1 | 2.3 |\n| 2 | 1.1 |\n\nLoss falls.\n:::\n";
        let (d, diags) = doc(t);
        assert!(diags.is_empty(), "{diags:?}");
        assert!(matches!(&d.blocks[0].kind, BlockKind::Visual { caption, .. } if plain(caption) == "Loss falls."));
    }

    #[test]
    fn animation_frames() {
        let t = ":::: animation {#fig:a transition=morph}\n::: frame {title=\"One\"}\n$x$\n:::\n::: frame {title=\"Two\"}\n$y$\n:::\nCaption.\n::::\n";
        let (d, diags) = doc(t);
        assert!(diags.is_empty(), "{diags:?}");
        assert!(matches!(&d.blocks[0].kind, BlockKind::Animation { frames, transition: Transition::Morph, .. } if frames.len() == 2));
    }

    #[test]
    fn footnotes_are_lifted() {
        let (d, diags) = doc("Text.[^a]\n\n[^a]: The note.\n");
        assert!(diags.is_empty(), "{diags:?}");
        assert!(d.footnotes.contains_key("a"));
        assert_eq!(d.blocks.len(), 1);
    }

    #[test]
    fn hostile_input_does_not_panic() {
        let cases = [
            "::::::::::".to_string(),
            "$$".to_string(),
            "{".to_string(),
            "---\n".to_string(),
            "---\n---\n".to_string(),
            ":::\n".repeat(50),
            format!("{}x{}", ":::: note\n".repeat(40), "\n::::".repeat(40)),
            "[^]: x\n[^".to_string(),
            "::: chart\n:::\n".to_string(),
            "::: diagram\n\"a\" -> \n:::\n".to_string(),
            "# é {#é}\n".to_string(),
            "\u{feff}---\ntitle: ü\n---\n$$\\frac{a}{$$\n".to_string(),
        ];
        for c in cases {
            let _ = doc(&c);
        }
    }
}
