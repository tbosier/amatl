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
    // never closes. Escaped, each is a plain symbol.
    if c.is_ascii_punctuation() || matches!(c, '⌈' | '⌉' | '⌊' | '⌋' | '⟨' | '⟩' | '⟦' | '⟧' | '‖') {
        format!("\\{c}")
    } else {
        c.to_string()
    }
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
                if text == "|" || text == "‖" || ordinary_mark || demoted {
                    s.push_str(&format!(" class(\"normal\", {body}) "));
                } else if text == ":" && *class == Class::Punct {
                    s.push_str(&format!(" class(\"punctuation\", {body}) "));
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
