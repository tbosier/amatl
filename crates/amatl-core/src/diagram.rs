//! Box-and-arrow diagrams from a tiny grammar:
//!
//! ```text
//! "Observed data" -> "Model" -> "Decision"
//! prior = "Prior belief"
//! prior -> "Model": "weights"
//! a -.-> b      (dashed)    a -- b   (no arrow)    a <-> b
//! ```
//!
//! It is data, not code: there are no loops, variables or expressions.

use crate::fonts::{width, wrap, Font};
use crate::scene::{key_part, Anchor, Paint, Scene, Seg, Shape};

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeStyle {
    Arrow,
    Plain,
    Dashed,
    Both,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub label: String,
    pub style: EdgeStyle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagramSpec {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub down: bool,
    pub highlight: Vec<String>,
    pub title: String,
}

/// An error with the byte offset of the offending line in the body.
#[derive(Debug, Clone, PartialEq)]
pub struct DiagramError {
    pub message: String,
    pub line: usize,
}

const MAX_NODES: usize = 120;
const MAX_EDGES: usize = 300;

#[derive(Debug, PartialEq)]
enum Tok {
    Str(String),
    Id(String),
    Op(EdgeStyle, bool),
    Eq,
    Colon,
}

fn lex(line: &str) -> Result<Vec<Tok>, String> {
    let mut out = vec![];
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let rest = &line[i..];
        let c = rest.chars().next().unwrap();
        if c.is_whitespace() {
            i += c.len_utf8();
        } else if c == '"' {
            let mut s = String::new();
            let mut j = i + 1;
            let mut closed = false;
            while j < line.len() {
                let ch = line[j..].chars().next().unwrap();
                j += ch.len_utf8();
                match (ch, b.get(j)) {
                    // As in block options: only a quote is escaped, and any
                    // other backslash is itself.
                    ('\\', Some(b'"')) => {
                        s.push('"');
                        j += 1;
                    }
                    ('"', _) => {
                        closed = true;
                        break;
                    }
                    _ => s.push(ch),
                }
            }
            if !closed {
                return Err("a quoted label is never closed".into());
            }
            if s.trim().is_empty() {
                return Err("a label cannot be empty".into());
            }
            out.push(Tok::Str(s));
            i = j;
        } else if let Some((op, len)) = [
            ("<->", EdgeStyle::Both, true),
            ("-.->", EdgeStyle::Dashed, true),
            ("-->", EdgeStyle::Arrow, true),
            ("->", EdgeStyle::Arrow, true),
            ("--", EdgeStyle::Plain, true),
            ("<-", EdgeStyle::Arrow, false),
        ]
        .iter()
        .find(|(p, _, _)| rest.starts_with(p))
        .map(|(p, s, fwd)| ((s, fwd), p.len()))
        {
            out.push(Tok::Op(*op.0, *op.1));
            i += len;
        } else if c == '=' {
            out.push(Tok::Eq);
            i += 1;
        } else if c == ':' {
            out.push(Tok::Colon);
            i += 1;
        } else if c.is_alphanumeric() || c == '_' {
            let n = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-' && false)).unwrap_or(rest.len());
            out.push(Tok::Id(rest[..n].to_string()));
            i += n;
        } else {
            return Err(format!("unexpected `{c}`; labels go in double quotes"));
        }
    }
    Ok(out)
}

pub fn parse(body: &str) -> Result<DiagramSpec, DiagramError> {
    let mut spec = DiagramSpec { nodes: vec![], edges: vec![], down: false, highlight: vec![], title: String::new() };
    let mut ids: Vec<(String, usize)> = vec![];
    let mut pending: Vec<(String, usize)> = vec![];
    let mut offset = 0;
    for raw in body.split_inclusive('\n') {
        let line_at = offset;
        offset += raw.len();
        let line = raw.trim();
        if line.is_empty() || line.starts_with('%') || line.starts_with("//") {
            continue;
        }
        let err = |m: String| DiagramError { message: m, line: line_at };
        let toks = lex(line).map_err(err)?;
        // id = "Label"
        if let [Tok::Id(id), Tok::Eq, Tok::Str(label)] = toks.as_slice() {
            if ids.iter().any(|(i, _)| i == id) {
                return Err(err(format!("`{id}` is defined twice")));
            }
            spec.nodes.push(Node { id: id.clone(), label: label.clone() });
            ids.push((id.clone(), spec.nodes.len() - 1));
            continue;
        }
        let mut node_of = |t: &Tok, spec: &mut DiagramSpec| -> Result<usize, DiagramError> {
            match t {
                Tok::Str(s) => Ok(match spec.nodes.iter().position(|n| n.id.is_empty() && n.label == *s) {
                    Some(i) => i,
                    None => {
                        spec.nodes.push(Node { id: String::new(), label: s.clone() });
                        spec.nodes.len() - 1
                    }
                }),
                Tok::Id(id) => match ids.iter().find(|(i, _)| i == id) {
                    Some((_, n)) => Ok(*n),
                    None => {
                        // Defined later in the block is fine.
                        spec.nodes.push(Node { id: id.clone(), label: String::new() });
                        let n = spec.nodes.len() - 1;
                        ids.push((id.clone(), n));
                        pending.push((id.clone(), line_at));
                        Ok(n)
                    }
                },
                _ => Err(err("expected a quoted label or a name".into())),
            }
        };
        let mut k = 0;
        let mut prev = node_of(toks.first().ok_or_else(|| err("empty line".into()))?, &mut spec)?;
        k += 1;
        if k == toks.len() {
            continue; // a lone node
        }
        while k < toks.len() {
            let Tok::Op(style, forward) = toks[k] else {
                return Err(err("expected an arrow such as -> between labels".into()));
            };
            let next_tok = toks.get(k + 1).ok_or_else(|| err("an arrow needs something on its right".into()))?;
            let next = node_of(next_tok, &mut spec)?;
            k += 2;
            let mut label = String::new();
            if let Some(Tok::Colon) = toks.get(k) {
                match toks.get(k + 1) {
                    Some(Tok::Str(s)) if k + 2 == toks.len() => label = s.clone(),
                    _ => return Err(err("an edge label is `: \"text\"` at the end of the line".into())),
                }
                k += 2;
            }
            let (from, to) = if forward { (prev, next) } else { (next, prev) };
            spec.edges.push(Edge { from, to, label, style });
            prev = next;
        }
        if spec.nodes.len() > MAX_NODES || spec.edges.len() > MAX_EDGES {
            return Err(err(format!("a diagram holds at most {MAX_NODES} boxes and {MAX_EDGES} arrows")));
        }
    }
    for (id, at) in pending {
        let n = ids.iter().find(|(i, _)| *i == id).unwrap().1;
        if spec.nodes[n].label.is_empty() {
            return Err(DiagramError { message: format!("`{id}` is used but never given a label"), line: at });
        }
    }
    // Ids defined after use replace the placeholder label.
    if spec.nodes.is_empty() {
        return Err(DiagramError { message: "the diagram is empty".into(), line: 0 });
    }
    Ok(spec)
}

struct Placed {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    lines: Vec<String>,
}

impl DiagramSpec {
    pub fn describe(&self) -> String {
        let mut d = format!("Diagram with {} boxes.", self.nodes.len());
        for e in self.edges.iter().take(40) {
            let (a, b) = (&self.nodes[e.from].label, &self.nodes[e.to].label);
            let verb = match e.style {
                EdgeStyle::Plain => "is linked to",
                EdgeStyle::Both => "and back:",
                _ => "leads to",
            };
            d += &format!(" {a} {verb} {b}");
            if !e.label.is_empty() {
                d += &format!(" ({})", e.label);
            }
            d.push('.');
        }
        d
    }

    /// Lay out and draw. Falls back to top-to-bottom when a row will not fit.
    pub fn draw(&self, max_w: f64, size: f64) -> Scene {
        let first = self.layout(self.down, max_w, size);
        if first.w <= max_w + 0.5 || self.down {
            return first;
        }
        let second = self.layout(true, max_w, size);
        if second.w <= first.w {
            second
        } else {
            first
        }
    }

    fn layout(&self, down: bool, max_w: f64, size: f64) -> Scene {
        let n = self.nodes.len();
        // Layers by longest path, ignoring edges that close a cycle.
        let mut order: Vec<usize> = vec![];
        let mut state = vec![0u8; n];
        let mut back = vec![false; self.edges.len()];
        fn visit(v: usize, s: &DiagramSpec, st: &mut [u8], back: &mut [bool], ord: &mut Vec<usize>) {
            st[v] = 1;
            for (k, e) in s.edges.iter().enumerate().filter(|(_, e)| e.from == v) {
                match st[e.to] {
                    0 => visit(e.to, s, st, back, ord),
                    1 => back[k] = true,
                    _ => {}
                }
            }
            st[v] = 2;
            ord.push(v);
        }
        for v in 0..n {
            if state[v] == 0 {
                visit(v, self, &mut state, &mut back, &mut order);
            }
        }
        order.reverse();
        let mut layer = vec![0usize; n];
        for &v in &order {
            for (k, e) in self.edges.iter().enumerate() {
                if e.from == v && !back[k] && e.from != e.to {
                    layer[e.to] = layer[e.to].max(layer[v] + 1);
                }
            }
        }
        let depth = layer.iter().max().copied().unwrap_or(0) + 1;
        // Box sizes
        let pad = size * 0.8;
        let maxw = if down { (max_w * 0.8).min(size * 16.0) } else { size * 11.0 };
        let mut boxes: Vec<Placed> = self
            .nodes
            .iter()
            .map(|nd| {
                let lines = wrap(&nd.label, Font::Sans, size, maxw - pad * 2.0);
                let w = lines.iter().map(|l| width(l, Font::Sans, size)).fold(0.0, f64::max) + pad * 2.0;
                let h = lines.len() as f64 * size * 1.3 + pad * 1.3;
                Placed { x: 0.0, y: 0.0, w: w.max(size * 5.0), h, lines }
            })
            .collect();
        // Order within layers: barycenter sweeps.
        let mut rows: Vec<Vec<usize>> = vec![vec![]; depth];
        for v in 0..n {
            rows[layer[v]].push(v);
        }
        let pos = |rows: &Vec<Vec<usize>>| {
            let mut p = vec![0.0; n];
            for r in rows {
                for (i, v) in r.iter().enumerate() {
                    p[*v] = i as f64;
                }
            }
            p
        };
        for sweep in 0..8 {
            let p = pos(&rows);
            let range: Vec<usize> = if sweep % 2 == 0 { (1..depth).collect() } else { (0..depth.saturating_sub(1)).rev().collect() };
            for l in range {
                let mut keyed: Vec<(f64, usize)> = rows[l]
                    .iter()
                    .map(|&v| {
                        let nb: Vec<f64> = self
                            .edges
                            .iter()
                            .filter_map(|e| {
                                let other = if e.to == v { e.from } else if e.from == v { e.to } else { return None };
                                let want = if sweep % 2 == 0 { l.checked_sub(1) } else { Some(l + 1) };
                                (Some(layer[other]) == want).then_some(p[other])
                            })
                            .collect();
                        let b = if nb.is_empty() { p[v] } else { nb.iter().sum::<f64>() / nb.len() as f64 };
                        (b, v)
                    })
                    .collect();
                keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
                rows[l] = keyed.into_iter().map(|k| k.1).collect();
            }
        }
        // Coordinates. `main` runs along the flow, `cross` across it.
        let gap_main = size * if down { 3.2 } else { 4.2 };
        let gap_cross = size * 1.4;
        let extent = |b: &Placed| if down { (b.h, b.w) } else { (b.w, b.h) };
        let mut main_at = vec![0.0; depth];
        let mut acc = 0.0;
        // A gap must also hold the widest edge label that sits in it.
        let mut label_need = vec![0.0f64; depth];
        for e in &self.edges {
            if e.label.is_empty() || layer[e.to] != layer[e.from] + 1 {
                continue;
            }
            let lw = width(&e.label, Font::SansItalic, size * 0.9) + size * 0.6;
            let need = if down { size * 3.0 } else { lw + size * 2.4 };
            label_need[layer[e.from]] = label_need[layer[e.from]].max(need);
        }
        for l in 0..depth {
            main_at[l] = acc;
            let m = rows[l].iter().map(|v| extent(&boxes[*v]).0).fold(0.0, f64::max);
            acc += m + gap_main.max(label_need[l]);
        }
        let row_len: Vec<f64> = rows
            .iter()
            .map(|r| r.iter().map(|v| extent(&boxes[*v]).1).sum::<f64>() + gap_cross * (r.len().max(1) - 1) as f64)
            .collect();
        let widest = row_len.iter().copied().fold(0.0, f64::max);
        for (l, r) in rows.iter().enumerate() {
            let mut c = (widest - row_len[l]) / 2.0;
            let lane = rows[l].iter().map(|v| extent(&boxes[*v]).0).fold(0.0, f64::max);
            for &v in r {
                let (m, cr) = extent(&boxes[v]);
                let mm = main_at[l] + (lane - m) / 2.0;
                if down {
                    boxes[v].x = c;
                    boxes[v].y = mm;
                } else {
                    boxes[v].x = mm;
                    boxes[v].y = c;
                }
                c += cr + gap_cross;
            }
        }
        let w = boxes.iter().map(|b| b.x + b.w).fold(0.0, f64::max) + 2.0;
        let h = boxes.iter().map(|b| b.y + b.h).fold(0.0, f64::max) + 2.0;
        let mut s = Scene { w, h, title: if self.title.is_empty() { "Diagram".into() } else { self.title.clone() }, desc: self.describe(), ..Default::default() };
        // Edges first, under the boxes.
        let mut detours = 0usize;
        for (k, e) in self.edges.iter().enumerate() {
            let (a, b) = (&boxes[e.from], &boxes[e.to]);
            let key = format!("edge:{}>{}", key_part(&self.nodes[e.from].label), key_part(&self.nodes[e.to].label));
            let (path, mid) = if e.from == e.to {
                let (x, y) = (a.x + a.w, a.y + a.h / 2.0);
                let r = size * 1.4;
                (vec![Seg::M(x, y - r * 0.5), Seg::C(x + r * 2.0, y - r * 1.5, x + r * 2.0, y + r * 1.5, x, y + r * 0.5)], (x + r * 1.6, y))
            } else if back[k] || layer[e.to] <= layer[e.from] {
                // Returning edges bend around the side.
                if down {
                    let (x1, y1) = (a.x + a.w, a.y + a.h / 2.0);
                    let (x2, y2) = (b.x + b.w, b.y + b.h / 2.0);
                    let bend = x1.max(x2) + size * 2.5;
                    (vec![Seg::M(x1, y1), Seg::C(bend, y1, bend, y2, x2, y2)], (bend - size * 0.4, (y1 + y2) / 2.0))
                } else {
                    let (x1, y1) = (a.x + a.w / 2.0, a.y + a.h);
                    let (x2, y2) = (b.x + b.w / 2.0, b.y + b.h);
                    let bend = y1.max(y2) + size * 2.2;
                    (vec![Seg::M(x1, y1), Seg::C(x1, bend, x2, bend, x2, y2)], ((x1 + x2) / 2.0, bend - size * 0.5))
                }
            } else {
                let direct = if down {
                    let (x1, y1) = (a.x + a.w / 2.0, a.y + a.h);
                    let (x2, y2) = (b.x + b.w / 2.0, b.y);
                    let my = (y1 + y2) / 2.0;
                    (vec![Seg::M(x1, y1), Seg::C(x1, my, x2, my, x2, y2)], ((x1 + x2) / 2.0, my))
                } else {
                    let (x1, y1) = (a.x + a.w, a.y + a.h / 2.0);
                    let (x2, y2) = (b.x, b.y + b.h / 2.0);
                    let mx = (x1 + x2) / 2.0;
                    (vec![Seg::M(x1, y1), Seg::C(mx, y1, mx, y2, x2, y2)], (mx, (y1 + y2) / 2.0))
                };
                // An edge that skips a layer and would cross a box in
                // between goes around the outside, on whichever side is clear.
                let crosses = |path: &[Seg]| {
                    let (Some(Seg::M(x0, y0)), Some(Seg::C(c1x, c1y, c2x, c2y, x3, y3))) = (path.first().copied(), path.get(1).copied()) else { return false };
                    (1..40).any(|i| {
                        let t = i as f64 / 40.0;
                        let u = 1.0 - t;
                        let px = u * u * u * x0 + 3.0 * u * u * t * c1x + 3.0 * u * t * t * c2x + t * t * t * x3;
                        let py = u * u * u * y0 + 3.0 * u * u * t * c1y + 3.0 * u * t * t * c2y + t * t * t * y3;
                        boxes.iter().enumerate().any(|(v, r)| {
                            v != e.from && v != e.to && px > r.x - 3.0 && px < r.x + r.w + 3.0 && py > r.y - 3.0 && py < r.y + r.h + 3.0
                        })
                    })
                };
                if layer[e.to] > layer[e.from] + 1 && crosses(&direct.0) {
                    detours += 1;
                    let off = size * (1.6 + 1.3 * (detours - 1) as f64);
                    let around = |before: bool| {
                        if down {
                            let (x1, x2, bend) = if before {
                                (a.x, b.x, boxes.iter().map(|r| r.x).fold(f64::MAX, f64::min) - off)
                            } else {
                                (a.x + a.w, b.x + b.w, boxes.iter().map(|r| r.x + r.w).fold(f64::MIN, f64::max) + off)
                            };
                            let (y1, y2) = (a.y + a.h / 2.0, b.y + b.h / 2.0);
                            (vec![Seg::M(x1, y1), Seg::C(bend, y1, bend, y2, x2, y2)], (bend + if before { size * 0.4 } else { -size * 0.4 }, (y1 + y2) / 2.0))
                        } else {
                            let (y1, y2, bend) = if before {
                                (a.y, b.y, boxes.iter().map(|r| r.y).fold(f64::MAX, f64::min) - off)
                            } else {
                                (a.y + a.h, b.y + b.h, boxes.iter().map(|r| r.y + r.h).fold(f64::MIN, f64::max) + off)
                            };
                            let (x1, x2) = (a.x + a.w / 2.0, b.x + b.w / 2.0);
                            (vec![Seg::M(x1, y1), Seg::C(x1, bend, x2, bend, x2, y2)], ((x1 + x2) / 2.0, bend + if before { size * 0.5 } else { -size * 0.2 }))
                        }
                    };
                    let first = around(true);
                    if crosses(&first.0) {
                        let second = around(false);
                        if crosses(&second.0) {
                            first
                        } else {
                            second
                        }
                    } else {
                        first
                    }
                } else {
                    direct
                }
            };
            let named = |v: usize| self.highlight.iter().any(|h| *h == self.nodes[v].label || *h == self.nodes[v].id);
            let hot = named(e.from) && named(e.to);
            let paint = if hot { Paint::Accent } else { Paint::Muted };
            let end = *path.last().unwrap();
            let start = path[0];
            s.push(Shape::Path(path.clone())).stroke(paint, (size / 9.0).max(1.0)).dash(e.style == EdgeStyle::Dashed).key(key.clone());
            let head = |s: &mut Scene, tip: (f64, f64), from: (f64, f64)| {
                let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
                let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                let (ux, uy) = (dx / len, dy / len);
                let l = size * 0.62;
                let wd = size * 0.32;
                let p = vec![
                    Seg::M(tip.0, tip.1),
                    Seg::L(tip.0 - ux * l - uy * wd, tip.1 - uy * l + ux * wd),
                    Seg::L(tip.0 - ux * l + uy * wd, tip.1 - uy * l - ux * wd),
                    Seg::Z,
                ];
                s.push(Shape::Path(p)).fill(paint);
            };
            let ctrl = |seg: Seg, first: bool| match seg {
                Seg::C(a1, b1, c1, d1, _, _) => if first { (a1, b1) } else { (c1, d1) },
                Seg::L(x, y) | Seg::M(x, y) => (x, y),
                Seg::Z => (0.0, 0.0),
            };
            let tip_end = match end { Seg::C(.., x, y) | Seg::L(x, y) | Seg::M(x, y) => (x, y), Seg::Z => (0.0, 0.0) };
            if matches!(e.style, EdgeStyle::Arrow | EdgeStyle::Dashed | EdgeStyle::Both) {
                head(&mut s, tip_end, ctrl(end, false));
            }
            if e.style == EdgeStyle::Both {
                let tip_start = match start { Seg::M(x, y) => (x, y), _ => (0.0, 0.0) };
                head(&mut s, tip_start, ctrl(path[1], true));
            }
            if !e.label.is_empty() {
                let lw = width(&e.label, Font::SansItalic, size * 0.9) + size * 0.6;
                s.push(Shape::Rect { x: mid.0 - lw / 2.0, y: mid.1 - size * 0.72, w: lw, h: size * 1.3, r: 0.0 }).fill(Paint::Paper);
                s.text(mid.0, mid.1 + size * 0.3, &e.label, size * 0.9, Font::SansItalic, Anchor::Middle, Paint::Muted);
            }
        }
        for (v, b) in boxes.iter().enumerate() {
            let hot = self.highlight.contains(&self.nodes[v].label) || self.highlight.contains(&self.nodes[v].id);
            let key = format!("node:{}", key_part(&self.nodes[v].label));
            let g = v + 1;
            s.push(Shape::Rect { x: b.x, y: b.y, w: b.w, h: b.h, r: size * 0.25 })
                .fill(if hot { Paint::Fill } else { Paint::Paper })
                .stroke(if hot { Paint::Fill } else { Paint::Ink }, (size / 10.0).max(0.9))
                .key(key.clone())
                .tip(self.nodes[v].label.clone())
                .group(g);
            let top = b.y + b.h / 2.0 - (b.lines.len() as f64 - 1.0) * size * 0.65 + size * 0.36;
            for (k, l) in b.lines.iter().enumerate() {
                s.text(b.x + b.w / 2.0, top + k as f64 * size * 1.3, l, size, if hot { Font::SansSemi } else { Font::Sans }, Anchor::Middle, if hot { Paint::OnFill } else { Paint::Ink })
                    .key(format!("{key}:{k}"))
                    .group(g);
            }
        }
        // Back edges and their labels bend outside the boxes.
        s.fit(2.0);
        // Scale down to fit only as a last resort.
        if s.w > max_w {
            let k = max_w / s.w;
            scale(&mut s, k);
        }
        s
    }
}

fn scale(s: &mut Scene, k: f64) {
    s.w *= k;
    s.h *= k;
    for it in &mut s.items {
        it.stroke_w *= k;
        match &mut it.shape {
            Shape::Rect { x, y, w, h, r } => {
                *x *= k;
                *y *= k;
                *w *= k;
                *h *= k;
                *r *= k;
            }
            Shape::Circle { cx, cy, r } => {
                *cx *= k;
                *cy *= k;
                *r *= k;
            }
            Shape::Path(p) => {
                for g in p {
                    *g = match *g {
                        Seg::M(x, y) => Seg::M(x * k, y * k),
                        Seg::L(x, y) => Seg::L(x * k, y * k),
                        Seg::C(a, b, c, d, x, y) => Seg::C(a * k, b * k, c * k, d * k, x * k, y * k),
                        Seg::Z => Seg::Z,
                    }
                }
            }
            Shape::Text { x, y, size, .. } => {
                *x *= k;
                *y *= k;
                *size *= k;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_shorthand() {
        let d = parse("\"Observed data\" -> \"Statistical model\" -> \"Decision\"\n").unwrap();
        assert_eq!(d.nodes.len(), 3);
        assert_eq!(d.edges.len(), 2);
    }

    #[test]
    fn skip_edges_go_around_boxes() {
        for down in [false, true] {
            let mut d = parse("\"A\" -> \"B\"\n\"B\" -> \"C\"\n\"C\" -> \"D\"\n\"A\" -> \"D\": \"skips\"\n\"E\" -> \"C\": \"z\"\n").unwrap();
            d.down = down;
            let sc = d.draw(2000.0, 12.0);
            let rects: Vec<(f64, f64, f64, f64)> = sc
                .items
                .iter()
                .filter_map(|it| match it.shape {
                    Shape::Rect { x, y, w, h, r } if r > 0.0 => Some((x, y, w, h)),
                    _ => None,
                })
                .collect();
            for it in &sc.items {
                let Shape::Path(segs) = &it.shape else { continue };
                let (Some(Seg::M(x0, y0)), Some(Seg::C(c1x, c1y, c2x, c2y, x3, y3))) = (segs.first(), segs.get(1)) else { continue };
                for i in 1..40 {
                    let t = i as f64 / 40.0;
                    let u = 1.0 - t;
                    let px = u * u * u * x0 + 3.0 * u * u * t * c1x + 3.0 * u * t * t * c2x + t * t * t * x3;
                    let py = u * u * u * y0 + 3.0 * u * u * t * c1y + 3.0 * u * t * t * c2y + t * t * t * y3;
                    for (x, y, w, h) in &rects {
                        let inside = px > x + 1.0 && px < x + w - 1.0 && py > y + 1.0 && py < y + h - 1.0;
                        assert!(!inside, "down={down}: an edge passes through the box at ({x:.0},{y:.0})");
                    }
                }
            }
        }
    }

    #[test]
    fn back_edges_stay_on_the_canvas() {
        for dir in ["down", "right"] {
            let mut d = parse("\"Measure\" -> \"Step\"\n\"Step\" -> \"Check\"\n\"Check\" -> \"Measure\": \"no\"\n").unwrap();
            d.down = dir == "down";
            let sc = d.draw(600.0, 12.0);
            let mut s2 = sc.clone();
            let (w, h) = (sc.w, sc.h);
            s2.fit(0.0);
            assert!(s2.w <= w + 1e-6 && s2.h <= h + 1e-6, "{dir}: drawing reaches past {w}x{h}");
        }
    }

    #[test]
    fn edge_labels_clear_the_boxes() {
        let d = parse("\"Posterior\" -> \"Ship or wait\": \"P(B > A), lift and more\"").unwrap();
        let sc = d.draw(800.0, 17.0);
        let rects: Vec<(f64, f64, f64, f64, bool)> = sc
            .items
            .iter()
            .filter_map(|it| match it.shape {
                Shape::Rect { x, y, w, h, .. } => Some((x, y, w, h, it.key.starts_with("node:"))),
                _ => None,
            })
            .collect();
        let labels: Vec<_> = rects.iter().filter(|r| !r.4).collect();
        assert!(!labels.is_empty());
        for l in labels {
            for n in rects.iter().filter(|r| r.4) {
                let apart = l.0 + l.2 <= n.0 || n.0 + n.2 <= l.0 || l.1 + l.3 <= n.1 || n.1 + n.3 <= l.1;
                assert!(apart, "label {l:?} overlaps node {n:?}");
            }
        }
    }

    #[test]
    fn ids_labels_and_styles() {
        let d = parse("p = \"Prior\"\np -.-> \"Posterior\": \"update\"\n\"Posterior\" <- \"Data\"\n").unwrap();
        assert_eq!(d.edges[0].style, EdgeStyle::Dashed);
        assert_eq!(d.edges[0].label, "update");
        assert_eq!(d.nodes[d.edges[1].from].label, "Data");
    }

    #[test]
    fn errors_are_specific() {
        assert!(parse("\"a\" -> ").unwrap_err().message.contains("right"));
        assert!(parse("\"a\" => \"b\"").is_err());
        assert!(parse("x -> \"b\"").unwrap_err().message.contains("never given a label"));
        assert!(parse("\"open").is_err());
    }

    #[test]
    fn cycles_and_many_nodes_lay_out() {
        let mut t = String::new();
        for i in 0..40 {
            t += &format!("\"n{i}\" -> \"n{}\"\n", (i * 7 + 3) % 40);
        }
        let d = parse(&t).unwrap();
        let s = d.draw(700.0, 12.0);
        assert!(s.w <= 700.5 && s.h > 0.0);
    }
}
