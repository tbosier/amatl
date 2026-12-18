//! Typst math output. Every symbol is escaped, so no author text is ever read
//! as Typst code.

use super::symbols::{Class, SYMBOLS};
use super::{FracStyle, Limits, Math, MatrixKind, Node};

/// Body of a Typst equation, without the dollar signs.
pub fn write(m: &Math) -> String {
    let mut s = String::new();
    node(&m.node, &mut s, true);
    s
}

/// One formula inside a Typst math call, such as a cell of a diagram.
pub fn part(n: &Node) -> String {
    inner(n)
}

/// A quoted Typst string.
pub fn string(t: &str) -> String {
    let mut s = String::with_capacity(t.len() + 2);
    s.push('"');
    for c in t.chars() {
        match c {
            '"' => s += "\\\"",
            '\\' => s += "\\\\",
            '\n' | '\t' | '\r' => s.push(' '),
            c if c.is_control() => {}
            c => s.push(c),
        }
    }
    s.push('"');
    s
}

/// One symbol, escaped for math mode.
fn sym(c: char) -> String {
    // Typst pairs these like brackets, so a bare one opens a group that
    // never closes, and reads a root sign as a root. Escaped, each is a
    // plain symbol.
    if c.is_ascii_punctuation() || matches!(c, '‖' | '√' | '∛' | '∜') || paired(c) {
        format!("\\{c}")
    } else {
        c.to_string()
    }
}

/// Characters that Unicode calls opening or closing in math, besides ASCII.
fn paired(c: char) -> bool {
    matches!(c as u32,
        0x2308..=0x230B | 0x231C..=0x231F | 0x2329..=0x232A | 0x23B0..=0x23B1 | 0x2768..=0x2775 | 0x27C5..=0x27C6
        | 0x27E6..=0x27EF | 0x2983..=0x2998 | 0x29D8..=0x29DB | 0x29FC..=0x29FD | 0x2E22..=0x2E29 | 0x3008..=0x301B)
}

fn syms(t: &str) -> String {
    t.chars().map(sym).collect::<Vec<_>>().join(" ")
}

fn inner(n: &Node) -> String {
    let mut s = String::new();
    node(n, &mut s, false);
    if s.trim().is_empty() {
        "\"\"".into()
    } else {
        s
    }
}

fn delim(t: &str) -> String {
    if t.is_empty() {
        "#none".into()
    } else {
        string(t)
    }
}

/// Signs that Typst spaces by another class than TeX does, so the class has
/// to be written out. A test in amatl-render compares the two tables.
pub const RECLASS: &str = "△◊⧫★▿▴▾√⊲⊳⊴⊵◯†‡&▵◂▸϶⋖⋗\\";

fn class_name(c: Class) -> &'static str {
    match c {
        Class::Ord => "normal",
        Class::Op => "large",
        Class::Bin => "binary",
        Class::Rel => "relation",
        Class::Open => "opening",
        Class::Close => "closing",
        Class::Punct => "punctuation",
    }
}

fn node(n: &Node, s: &mut String, top: bool) {
    match n {
        Node::Row(v) => {
            // Typst keeps a space written next to a text run, so a word set
            // upright is glued to its neighbours: \mathrm{EVPI}(p) is tight.
            let mut glue: Option<usize> = None;
            for c in v {
                let text = matches!(c, Node::Text(_));
                if text {
                    s.truncate(s.trim_end().len());
                }
                let at = s.len();
                node(c, s, false);
                if let Some(m) = glue.take() {
                    if m <= at {
                        let tail = s[at..].trim_start().to_string();
                        s.truncate(at);
                        s.push_str(&tail);
                    }
                }
                if text {
                    glue = Some(s.len());
                }
            }
        }
        Node::Sym { text, class, upright } => {
            let latin = text.chars().count() == 1 && text.chars().all(char::is_alphabetic);
            if text == "′" || text.starts_with('′') {
                s.push_str(&format!(" {text} "));
            } else if *upright && latin && *class == Class::Ord && text.chars().all(|c| (c as u32) < 0x2000) {
                s.push_str(&format!(" upright({}) ", sym(text.chars().next().unwrap())));
            } else {
                let body = syms(text);
                // Authors typing a bar next to a letter mean an ordinary symbol.
                let ordinary_mark = *class == Class::Ord && text.chars().all(|c| c.is_ascii_punctuation() && !"()[]{}".contains(c));
                // A relation or operator the parser made ordinary, such as
                // the arrow in {\uparrow}x, has to say so or Typst spaces it
                // by its usual class.
                let demoted = *class == Class::Ord && SYMBOLS.iter().any(|(_, t, c)| t == text && matches!(c, Class::Rel | Class::Bin));
                let bar = text == "|" || text == "‖";
                if bar && *class != Class::Ord {
                    s.push_str(&format!(" class(\"{}\", {body}) ", class_name(*class)));
                } else if bar || ordinary_mark || demoted {
                    s.push_str(&format!(" class(\"normal\", {body}) "));
                } else if text == ":" && *class == Class::Punct || text.chars().all(|c| RECLASS.contains(c)) {
                    s.push_str(&format!(" class(\"{}\", {body}) ", class_name(*class)));
                } else {
                    s.push_str(&format!(" {body} "));
                }
            }
        }
        Node::Num(t) => {
            if t.contains(',') {
                s.push_str(&string(t));
            } else {
                s.push_str(&format!(" {t} "));
            }
        }
        Node::Text(t) => s.push_str(&string(t)),
        Node::Func { name, limits } => {
            let l = if *limits { ", limits: #true" } else { "" };
            s.push_str(&format!(" op({}{l}) ", string(name)));
        }
        Node::Frac { num, den, style, bar } => {
            let f = if *bar {
                format!("frac({}, {})", inner(num), inner(den))
            } else {
                // binom without its own parentheses: the fence supplies them
                format!("mat(delim: #none, {}; {})", inner(num), inner(den))
            };
            match style {
                FracStyle::Auto => s.push_str(&format!(" {f} ")),
                FracStyle::Display => s.push_str(&format!(" display({f}) ")),
                FracStyle::Inline => s.push_str(&format!(" inline({f}) ")),
            }
        }
        Node::Root { index, body } => match index {
            Some(i) => s.push_str(&format!(" root({}, {}) ", inner(i), inner(body))),
            None => s.push_str(&format!(" sqrt({}) ", inner(body))),
        },
        Node::Script { base, sub, sup, limits } => {
            let mut b = inner(base);
            match limits {
                Limits::Always => b = format!("limits({b})"),
                Limits::Never => b = format!("scripts({b})"),
                Limits::Auto => {}
            }
            s.push_str(&format!(" attach({b}"));
            if let Some(x) = sup {
                s.push_str(&format!(", t: {}", inner(x)));
            }
            if let Some(x) = sub {
                s.push_str(&format!(", b: {}", inner(x)));
            }
            s.push_str(") ");
        }
        Node::Fence { open, close, body } => {
            s.push_str(&format!(" lr({} {} {}) ", fence(open, "opening"), inner(body), fence(close, "closing")));
        }
        Node::Big { ch, size, class } => {
            let pct = [120, 180, 240, 300][(*size as usize).saturating_sub(1).min(3)];
            let c = match class {
                Class::Open => "opening",
                Class::Close => "closing",
                _ => "normal",
            };
            s.push_str(&format!(" class(\"{c}\", lr(size: #{pct}%, {})) ", syms(ch)));
        }
        Node::Accent { kind, body } => {
            let b = inner(body);
            s.push_str(&format!(" {}({b}) ", kind.typst()));
        }
        Node::Line { over, body } => {
            s.push_str(&format!(" {}({}) ", if *over { "overline" } else { "underline" }, inner(body)))
        }
        Node::Brace { over, body, label } => {
            let f = if *over { "overbrace" } else { "underbrace" };
            match label {
                Some(l) => s.push_str(&format!(" {f}({}, {}) ", inner(body), inner(l))),
                None => s.push_str(&format!(" {f}({}) ", inner(body))),
            }
        }
        Node::Stack { base, over, under } => {
            s.push_str(&format!(" attach(limits({})", inner(base)));
            if let Some(x) = over {
                s.push_str(&format!(", t: {}", inner(x)));
            }
            if let Some(x) = under {
                s.push_str(&format!(", b: {}", inner(x)));
            }
            s.push_str(") ");
        }
        Node::Matrix { rows, open, close, kind } => {
            let aligned = matches!(kind, MatrixKind::Aligned | MatrixKind::Gathered);
            if aligned && top {
                for (i, r) in rows.iter().enumerate() {
                    if i > 0 {
                        s.push_str(" \\\n ");
                    }
                    s.push_str(&r.iter().map(inner_blank).collect::<Vec<_>>().join(" & "));
                }
            } else if *kind == MatrixKind::Cases {
                let body: Vec<String> =
                    rows.iter().map(|r| r.iter().map(inner_blank).collect::<Vec<_>>().join(" & quad ")).collect();
                s.push_str(&format!(" cases({}) ", body.join(", ")));
            } else {
                let width = rows.iter().map(Vec::len).max().unwrap_or(1);
                let body: Vec<String> = rows
                    .iter()
                    .map(|r| {
                        let mut cells: Vec<String> = r.iter().map(inner).collect();
                        cells.resize(width, "\"\"".into());
                        cells.join(", ")
                    })
                    .collect();
                let d = if open.is_empty() && close.is_empty() {
                    "#none".to_string()
                } else {
                    format!("#({}, {})", raw_delim(open), raw_delim(close))
                };
                let gap = if aligned { ", column-gap: #0.15em, row-gap: #0.5em" } else { "" };
                s.push_str(&format!(" mat(delim: {d}{gap}, {}) ", body.join("; ")));
            }
        }
        Node::Arrow { ch, over, under } => {
            // Typst stretches the arrow to its labels. The thin spaces keep
            // the labels off the head and the tail.
            let pad = |x: &Node| format!("#h(0.5em) {} #h(0.7em)", inner(x));
            s.push_str(&format!(" attach(limits(stretch({ch}, size: #(100% + 0.4em)))"));
            if let Some(x) = over {
                s.push_str(&format!(", t: {}", pad(x)));
            }
            if let Some(x) = under {
                s.push_str(&format!(", b: {}", pad(x)));
            }
            s.push_str(") ");
        }
        Node::Classed { class, body } => {
            let b = format!("class(\"{}\", {})", class_name(*class), inner(body));
            s.push_str(&if *class == Class::Op { format!(" limits({b}) ") } else { format!(" {b} ") });
        }
        Node::Rule { premises, conclusion, label, left } => {
            // Every line of the tree is set at full size. The struts give the
            // premises one depth, so they all stand on one line whether or
            // not they carry a rule of their own. Typst trims an inline
            // formula by part of the line spacing, hence the leading of zero.
            let strut = "#box(width: 0pt, height: 1.24em, baseline: 0.36em)";
            // A space beside the strut would show.
            let line = |x: &Node| format!("inline({}{strut})", inner(x).trim());
            let cells: Vec<String> =
                premises.iter().map(|p| format!("${}$", if rule(p) { inner(p) } else { line(p) }.trim())).collect();
            let over = match cells.len() {
                0 => format!("inline({strut})"),
                n => format!(
                    "#box({{set par(leading: 0pt); grid(columns: {n}, column-gutter: 1.8em, align: center + bottom, {})}})",
                    cells.join(", ")
                ),
            };
            let f = format!("inline(frac({over}, {}))", line(conclusion));
            let label = label.as_ref().map(|l| format!("#text(size: 0.8em, ${}$)", inner(l).trim()));
            match label {
                Some(l) if *left => s.push_str(&format!(" {l} #h(0.3em) {f} ")),
                Some(l) => s.push_str(&format!(" {f} #h(0.3em) {l} ")),
                None => s.push_str(&format!(" {f} ")),
            }
        }
        Node::Space(w) => s.push_str(&format!(" #h({w:.4}em) ")),
        Node::Display(d, body) => {
            s.push_str(&format!(" {}({}) ", if *d { "display" } else { "inline" }, inner(body)))
        }
        Node::Boxed(body) => s.push_str(&format!(
            " #box(stroke: 0.6pt, inset: (x: 5pt, y: 3pt), outset: (y: 2pt), $ {} $) ",
            inner(body)
        )),
        Node::Key { body, .. } => node(body, s, top),
        // Drawn by the renderer; in words where it cannot be.
        Node::Cd(c) => s.push_str(&string(&c.describe())),
    }
}

fn rule(n: &Node) -> bool {
    matches!(n, Node::Rule { .. })
}

fn inner_blank(n: &Node) -> String {
    let mut s = String::new();
    node(n, &mut s, false);
    s
}

fn raw_delim(t: &str) -> String {
    let _ = delim;
    if t.is_empty() {
        "none".into()
    } else {
        string(t)
    }
}

fn fence(t: &str, class: &str) -> String {
    if t.is_empty() {
        "".into()
    } else {
        format!("class(\"{class}\", {})", syms(t))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn upright_words_sit_tight_against_their_neighbours() {
        let t = super::write(&crate::math::parse(r"\mathrm{EVPI}(p) + \text{if } x").unwrap());
        assert!(t.contains("\"EVPI\"\\("), "{t}");
        assert!(t.contains("\"if \"x"), "{t}");
    }

    use crate::math::parse;

    #[test]
    fn a_braced_arrow_is_a_prefix_not_a_relation() {
        let t = super::write(&parse(r"F = {\uparrow} f[U]").unwrap());
        assert!(t.contains("class(\"normal\", ↑)"), "{t}");
        let t = super::write(&parse(r"a \uparrow b").unwrap());
        assert!(!t.contains("class("), "{t}");
    }

    #[test]
    fn author_text_is_never_code() {
        let m = parse(r##"\text{"#panic()} + \#x"##).unwrap();
        let t = super::write(&m);
        assert!(t.contains(r##""\"#panic()""##), "{t}");
        assert!(!t.contains(" #x"), "{t}");
    }

    #[test]
    fn commas_do_not_split_arguments() {
        let t = super::write(&parse(r"\frac{f(a,b)}{c}").unwrap());
        assert!(t.contains("\\,"), "{t}");
    }
}
