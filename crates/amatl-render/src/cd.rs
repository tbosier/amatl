//! Commutative diagrams in the three outputs.
//!
//! The embedded Typst compiler measures each cell and label in the bundled
//! math font. The layout in `amatl_core::math::cdraw` then gives one drawing
//! in em, which each output writes in its own way: Typst curves, an inline
//! SVG under MathML cells, or native PowerPoint shapes and equations. The
//! web page uses the same font, so it needs no script to place anything.

use amatl_core::esc::attr;
use amatl_core::math::cd::{Cd, LabelBody};
use amatl_core::math::cdraw::{draw, Drawing, Size, SCRIPT};
use amatl_core::math::{mathml, typst as tmath, Class, FracStyle, Math, Node};
use amatl_core::scene::{Paint, Scene, Seg, Shape};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as _;

/// Tallest a diagram may be on a slide, in em of body text.
const SLIDE_EM: f64 = 12.7;

/// Room for an equation number beside a diagram, in em.
pub const NUMBER: f64 = 3.0;

thread_local! {
    static SIZES: RefCell<HashMap<String, Size>> = RefCell::new(HashMap::new());
}

/// Rewrite a formula from the leaves up. `f` also learns whether a part is
/// set in script size.
fn rewrite(n: &Node, script: bool, f: &dyn Fn(Node, bool) -> Node) -> Node {
    let go = |x: &Node, s: bool| Box::new(rewrite(x, s, f));
    let opt = |x: &Option<Box<Node>>, s: bool| x.as_ref().map(|x| go(x, s));
    let new = match n {
        Node::Row(v) => Node::Row(v.iter().map(|x| rewrite(x, script, f)).collect()),
        Node::Script { base, sub, sup, limits } => Node::Script { base: go(base, script), sub: opt(sub, true), sup: opt(sup, true), limits: *limits },
        Node::Fence { open, close, body } => Node::Fence { open: open.clone(), close: close.clone(), body: go(body, script) },
        Node::Frac { num, den, style, bar } => {
            let s = script || *style != FracStyle::Display;
            Node::Frac { num: go(num, s), den: go(den, s), style: *style, bar: *bar }
        }
        Node::Root { index, body } => Node::Root { index: opt(index, true), body: go(body, script) },
        Node::Accent { kind, body } => Node::Accent { kind: *kind, body: go(body, script) },
        Node::Line { over, body } => Node::Line { over: *over, body: go(body, script) },
        Node::Brace { over, body, label } => Node::Brace { over: *over, body: go(body, script), label: opt(label, true) },
        Node::Stack { base, over, under } => Node::Stack { base: go(base, script), over: opt(over, true), under: opt(under, true) },
        Node::Matrix { rows, open, close, kind } => Node::Matrix {
            rows: rows.iter().map(|r| r.iter().map(|c| rewrite(c, script, f)).collect()).collect(),
            open: open.clone(),
            close: close.clone(),
            kind: *kind,
        },
        Node::Display(d, body) => Node::Display(*d, go(body, script)),
        Node::Boxed(body) => Node::Boxed(go(body, script)),
        Node::Key { name, body } => Node::Key { name: name.clone(), body: go(body, script) },
        other => other.clone(),
    };
    f(new, script)
}

/// Typst shrinks the entries of a matrix in text style. TeX does not.
fn for_typst(n: &Node, label: bool) -> Node {
    rewrite(n, label, &|n, script| match n {
        Node::Matrix { .. } if !script => Node::Display(true, Box::new(n)),
        n => n,
    })
}

/// Browsers keep the space around operators in script size, where TeX and
/// Typst drop it, and raise a prime twice.
fn for_browser(n: &Node, label: bool) -> Node {
    rewrite(n, label, &|n, script| match n {
        Node::Sym { text, class: Class::Bin | Class::Rel | Class::Punct, upright } if script => Node::Sym { text, class: Class::Ord, upright },
        Node::Script { base, sub: None, sup: Some(p), .. } if matches!(&*p, Node::Sym { text, .. } if text.starts_with('′')) => Node::Row(vec![*base, *p]),
        n => n,
    })
}

/// The math of a cell, or of a label in script size, as a Typst formula.
fn formula(m: &Math, label: bool) -> String {
    format!("$ {}(cramped: #false, {}) $", if label { "script" } else { "inline" }, tmath::part(&for_typst(&m.node, label)))
}

/// The drawing of a diagram, in em of the math around it.
pub fn drawing(cd: &Cd) -> Drawing<'_> {
    let blank = || "$ $".to_string();
    let cells = cd.rows.iter().flatten().map(|c| c.as_ref().map_or_else(blank, |m| formula(m, false)));
    let labels = cd.arrows.iter().flat_map(|a| &a.labels).map(|l| match &l.body {
        LabelBody::Math(m) => formula(m, !l.full),
        LabelBody::Corner(..) => blank(),
    });
    let want: Vec<String> = cells.chain(labels).collect();
    let mut new: Vec<&str> = vec![];
    SIZES.with_borrow(|known| {
        for f in &want {
            if !known.contains_key(f) && !new.contains(&f.as_str()) {
                new.push(f);
            }
        }
    });
    if !new.is_empty() {
        let got = crate::pdf::measure(&new);
        SIZES.with_borrow_mut(|known| {
            // A long preview session must not grow without end.
            if known.len() > 5000 {
                known.retain(|f, _| want.contains(f));
            }
            known.extend(new.iter().map(|f| f.to_string()).zip(got));
        });
    }
    let sizes: Vec<Size> = SIZES.with_borrow(|known| want.iter().map(|f| known.get(f).copied().unwrap_or_default()).collect());
    draw(cd, &sizes)
}

/// How much a diagram shrinks to fit the height of a slide.
pub fn slide_scale(d: &Drawing) -> f64 {
    (SLIDE_EM / d.h.max(0.01)).min(1.0)
}

fn n(v: f64) -> String {
    let s = format!("{v:.3}");
    let t = s.trim_end_matches('0').trim_end_matches('.');
    if t.is_empty() || t == "-0" { "0".into() } else { t.into() }
}

// ---------------------------------------------------------------------- PDF

/// The diagram as Typst code for a block. `scale` caps its size, and it
/// shrinks further when the column is too narrow.
pub fn typst(cd: &Cd, d: &Drawing, scale: f64, number: Option<&str>) -> String {
    let em = |v: f64| format!("{v:.4}em");
    let mut b = String::new();
    for m in &d.marks {
        let paint = match (m.stroke, m.dash) {
            (Some(w), dash) => {
                let dash = dash.map_or("\"solid\"".to_string(), |(on, off)| format!("(array: ({}, {}), phase: 0pt)", em(on), em(off)));
                format!("stroke: (paint: ink, thickness: {}, cap: \"butt\", join: \"miter\", dash: {dash})", em(w))
            }
            (None, _) => "fill: ink".into(),
        };
        let _ = write!(b, "place(top + left, curve({paint}");
        let pt = |x: f64, y: f64| format!("({}, {})", em(x), em(y));
        for s in &m.segs {
            let _ = match *s {
                Seg::M(x, y) => write!(b, ", curve.move({})", pt(x, y)),
                Seg::L(x, y) => write!(b, ", curve.line({})", pt(x, y)),
                Seg::C(a, e, f, g, x, y) => write!(b, ", curve.cubic({}, {}, {})", pt(a, e), pt(f, g), pt(x, y)),
                Seg::Z => write!(b, ", curve.close(mode: \"straight\")"),
            };
        }
        b += "))\n";
    }
    for t in &d.texts {
        // Wider than the math, so that a rounding error cannot break a line.
        let w = t.size.w + 2.0;
        let _ = writeln!(
            b,
            "place(top + left, dx: {}, dy: {}, box(width: {}, {}))",
            em(t.x - w / 2.0),
            em(t.y - t.size.up),
            em(w),
            formula(t.math, t.label)
        );
    }
    // An equation number sits at the right. A wide diagram moves left of it.
    let side = if number.is_some() { NUMBER } else { 0.0 };
    let body = format!(
        "#layout(room => {{ let ink = text.fill\nlet (all, side, wide, tall) = (room.width.to-absolute(), ({}).to-absolute(), ({}).to-absolute(), ({}).to-absolute())\nlet side = if all > 4 * side {{ side }} else {{ 0pt }}\nlet k = calc.max(0.01, calc.min({scale:.4}, (all - side) / wide, room.height.to-absolute() / tall))\nset align(if k * wide > all - 2 * side {{ left }} else {{ center }})\nset text(size: k * 1em)\nblock(width: {}, above: 0pt, below: 0pt, math.equation(block: true, alt: {}, box(width: {}, height: {}, {{\n{b}}})))\n}})",
        em(side),
        em(d.w),
        em(d.h),
        em(d.w),
        tmath::string(&cd.describe()),
        em(d.w),
        em(d.h),
    );
    let num = number.map_or(String::new(), |t| format!("#place(right + horizon)[#text(style: \"normal\", weight: \"regular\")[\\({t}\\)]]\n"));
    format!("#block(width: 100%, above: 1.2em, below: 1.2em, breakable: false)[{num}{body}]\n")
}

// --------------------------------------------------------------------- HTML

fn has_key(m: &Node) -> bool {
    matches!(m, Node::Key { .. }) || m.children().into_iter().any(has_key)
}

/// Arrows as one SVG in em units, with MathML placed over it.
pub fn html(cd: &Cd, d: &Drawing, scale: f64) -> String {
    let mut s = format!(
        "<div class=\"cd\" role=\"img\" aria-label=\"{}\"><div class=\"cdw\" style=\"--w:{};--h:{};--k:{}\"><svg viewBox=\"0 0 {} {}\" aria-hidden=\"true\">",
        attr(&cd.describe()),
        n(d.w),
        n(d.h),
        n(scale),
        n(d.w),
        n(d.h)
    );
    let mut open = None;
    for m in &d.marks {
        if open != Some(m.arrow) {
            if open.is_some() {
                s += "</g>";
            }
            let _ = write!(s, "<g data-key=\"{}\">", attr(&d.keys[m.arrow]));
            open = Some(m.arrow);
        }
        s += "<path d=\"";
        for g in &m.segs {
            let _ = match *g {
                Seg::M(x, y) => write!(s, "M{} {}", n(x), n(y)),
                Seg::L(x, y) => write!(s, "L{} {}", n(x), n(y)),
                Seg::C(a, b, c, e, x, y) => write!(s, "C{} {} {} {} {} {}", n(a), n(b), n(c), n(e), n(x), n(y)),
                Seg::Z => write!(s, "Z"),
            };
        }
        s += "\"";
        if let Some(w) = m.stroke {
            let _ = write!(s, " class=\"s\" stroke-width=\"{}\"", n(w));
            if let Some((on, off)) = m.dash {
                let _ = write!(s, " stroke-dasharray=\"{} {}\"", n(on), n(off));
            }
        }
        s += "/>";
    }
    if open.is_some() {
        s += "</g>";
    }
    s += "</svg>";
    for t in &d.texts {
        // The strut puts the baseline a fixed distance under the top edge.
        let strut = t.size.up + 0.5;
        let key = if has_key(&t.math.node) { String::new() } else { format!(" data-key=\"{}\"", attr(&t.key)) };
        let _ = write!(
            s,
            "<span class=\"cdm{}\"{key} style=\"left:{}em;top:{}em;width:{}em;--a:{}em\"><span>{}</span></span>",
            match t.hold {
                -1 => " a",
                1 => " z",
                _ => "",
            },
            n(t.x - t.size.w / 2.0),
            n(t.y - strut),
            n(t.size.w),
            n(strut),
            mathml::part(&for_browser(&t.math.node, t.label), t.label)
        );
    }
    s += "</div></div>";
    s
}

// --------------------------------------------------------------- PowerPoint

/// The arrows as a scene, one unit to the em.
pub fn scene(d: &Drawing, ink: Paint) -> Scene {
    let mut sc = Scene { w: d.w, h: d.h, ..Default::default() };
    for m in &d.marks {
        let it = sc.push(Shape::Path(m.segs.clone()));
        match m.stroke {
            Some(w) => {
                it.stroke(ink, w);
                it.dash = m.dash.is_some() && !m.dotted;
                it.dots = m.dotted;
            }
            None => {
                it.fill(ink);
            }
        }
    }
    // Morph matches shapes by name, so each needs its own.
    let mut seen: HashMap<usize, usize> = HashMap::new();
    for (it, m) in sc.items.iter_mut().zip(&d.marks) {
        let k = seen.entry(m.arrow).or_default();
        *k += 1;
        it.key = format!("{} {k}", d.keys[m.arrow]);
    }
    sc
}

/// Font size of a piece of text in the diagram, relative to the diagram's.
pub fn text_scale(label: bool) -> f64 {
    if label { SCRIPT } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emptying_the_cache_keeps_the_sizes_in_use() {
        let read = |t: &str| amatl_core::math::parse(&format!("\\begin{{tikzcd}}{t}\\end{{tikzcd}}")).unwrap();
        let (a, b) = (read("A \\rar & B"), read("A \\rar & C"));
        let first = drawing(a.diagram().unwrap()).texts[0].size.w;
        assert!(first > 0.3);
        SIZES.with_borrow_mut(|k| k.extend((0..6000).map(|i| (i.to_string(), Size::default()))));
        assert_eq!(drawing(b.diagram().unwrap()).texts[0].size.w, first);
        assert!(SIZES.with_borrow(HashMap::len) < 10);
    }
}
