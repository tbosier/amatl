//! MathML Core output. Accessible, selectable, no script required.

use super::symbols::Class;
use super::{FracStyle, Limits, Math, MatrixKind, Node};
use crate::esc::{attr, text};

pub fn write(m: &Math, display: bool) -> String {
    let mut s = format!(
        "<math{} alttext=\"{}\">",
        if display { " display=\"block\"" } else { "" },
        attr(&m.plain())
    );
    s += "<semantics><mrow>";
    node(&m.node, &mut s);
    s += "</mrow><annotation encoding=\"application/x-tex\">";
    s += &text(&m.tex);
    s += "</annotation></semantics></math>";
    s
}

/// `<math>` for a cell or a label of a diagram, in text or script size. The
/// diagram as a whole carries the description.
pub fn part(n: &Node, script: bool) -> String {
    let mut s = String::from("<math>");
    s += if script { "<mstyle displaystyle=\"false\" scriptlevel=\"1\">" } else { "<mrow>" };
    node(n, &mut s);
    s += if script { "</mstyle></math>" } else { "</mrow></math>" };
    s
}

fn row(n: &Node, s: &mut String) {
    match n {
        Node::Row(_) => {
            *s += "<mrow>";
            node(n, s);
            *s += "</mrow>";
        }
        Node::Text(_) | Node::Func { .. } | Node::Fence { .. } => {
            *s += "<mrow>";
            node(n, s);
            *s += "</mrow>";
        }
        n => node(n, s),
    }
}

fn mo(t: &str, attrs: &str, s: &mut String) {
    *s += &format!("<mo{attrs}>{}</mo>", text(t));
}

fn node(n: &Node, s: &mut String) {
    match n {
        Node::Row(v) => {
            for (i, c) in v.iter().enumerate() {
                node(c, s);
                // A named function needs air unless a parenthesis follows.
                let func = match c {
                    Node::Func { .. } => true,
                    Node::Script { base, .. } => matches!(**base, Node::Func { .. }),
                    _ => false,
                };
                if func {
                    let open = match v.get(i + 1) {
                        Some(Node::Sym { class, .. }) => !matches!(class, Class::Ord),
                        Some(Node::Fence { .. }) | Some(Node::Space(_)) | None => true,
                        _ => false,
                    };
                    if !open {
                        *s += "<mspace width=\"0.1667em\"/>";
                    }
                }
            }
        }
        Node::Sym { text: t, class, upright } => match class {
            Class::Ord => {
                let c = t.chars().next().unwrap_or(' ');
                if t == "|" || t == "‖" {
                    mo(t, " stretchy=\"false\" lspace=\"0\" rspace=\"0\"", s);
                } else if matches!(c, '−' | '+' | '±' | '∓') {
                    mo(t, " form=\"prefix\" lspace=\"0\" rspace=\"0\"", s);
                } else if c == '′' {
                    mo(t, " lspace=\"0\" rspace=\"0\"", s);
                } else if c.is_alphabetic() {
                    let single = t.chars().count() == 1;
                    let v = if *upright && single && (c as u32) < 0x2000 { " mathvariant=\"normal\"" } else { "" };
                    *s += &format!("<mi{v}>{}</mi>", text(t));
                } else {
                    *s += &format!("<mi mathvariant=\"normal\">{}</mi>", text(t));
                }
            }
            Class::Open | Class::Close => {
                let form = if *class == Class::Open { "prefix" } else { "postfix" };
                mo(t, &format!(" form=\"{form}\" stretchy=\"false\""), s);
            }
            Class::Punct => mo(t, " separator=\"true\" form=\"postfix\" lspace=\"0\" rspace=\"0.1667em\"", s),
            Class::Rel => mo(t, " stretchy=\"false\" lspace=\"0.2778em\" rspace=\"0.2778em\"", s),
            // Signs were made ordinary by the parser; what is left is infix.
            Class::Bin => mo(t, " form=\"infix\"", s),
            Class::Op => mo(t, "", s),
        },
        Node::Num(t) => *s += &format!("<mn>{}</mn>", text(t)),
        Node::Text(t) => {
            let t = t.replace(' ', "\u{a0}");
            *s += &format!("<mtext>{}</mtext>", text(&t));
        }
        Node::Func { name, limits } => {
            if *limits {
                mo(name, " movablelimits=\"true\" lspace=\"0.1667em\" rspace=\"0\"", s);
            } else {
                *s += &format!("<mi mathvariant=\"normal\">{}</mi>", text(name));
            }
        }
        Node::Frac { num, den, style, bar } => {
            let (a, b) = match style {
                FracStyle::Auto => ("", ""),
                FracStyle::Display => ("<mstyle displaystyle=\"true\" scriptlevel=\"0\">", "</mstyle>"),
                FracStyle::Inline => ("<mstyle displaystyle=\"false\" scriptlevel=\"0\">", "</mstyle>"),
            };
            *s += a;
            *s += if *bar { "<mfrac>" } else { "<mfrac linethickness=\"0\">" };
            row(num, s);
            row(den, s);
            *s += "</mfrac>";
            *s += b;
        }
        Node::Root { index, body } => match index {
            Some(i) => {
                *s += "<mroot>";
                row(body, s);
                row(i, s);
                *s += "</mroot>";
            }
            None => {
                *s += "<msqrt>";
                node(body, s);
                *s += "</msqrt>";
            }
        },
        Node::Script { base, sub, sup, limits } => {
            let auto_limits = match &**base {
                Node::Sym { text, class: Class::Op, .. } => !"∫∬∭∮".contains(text.as_str()),
                Node::Func { limits, .. } => *limits,
                _ => false,
            };
            let lim = match limits {
                Limits::Always => true,
                Limits::Never => false,
                Limits::Auto => auto_limits,
            };
            let tag = match (lim, sub.is_some(), sup.is_some()) {
                (true, true, true) => "munderover",
                (true, true, false) => "munder",
                (true, false, _) => "mover",
                (false, true, true) => "msubsup",
                (false, true, false) => "msub",
                (false, false, _) => "msup",
            };
            *s += &format!("<{tag}>");
            match (&**base, limits) {
                (Node::Sym { text: t, class: Class::Op, .. }, Limits::Always) => mo(t, " movablelimits=\"false\"", s),
                (Node::Func { name, .. }, _) if lim => {
                    mo(name, " movablelimits=\"true\" lspace=\"0.1667em\" rspace=\"0\"", s)
                }
                _ => row(base, s),
            }
            if let Some(x) = sub {
                row(x, s);
            }
            if let Some(x) = sup {
                row(x, s);
            }
            *s += &format!("</{tag}>");
        }
        Node::Fence { open, close, body } => {
            if !open.is_empty() {
                mo(open, " form=\"prefix\" fence=\"true\" stretchy=\"true\" symmetric=\"true\"", s);
            }
            row(body, s);
            if !close.is_empty() {
                mo(close, " form=\"postfix\" fence=\"true\" stretchy=\"true\" symmetric=\"true\"", s);
            }
        }
        Node::Big { ch, size, class } => {
            let em = [1.2, 1.8, 2.4, 3.0][(*size as usize).saturating_sub(1).min(3)];
            let form = match class {
                Class::Open => "prefix",
                Class::Close => "postfix",
                _ => "infix",
            };
            mo(
                ch,
                &format!(" form=\"{form}\" stretchy=\"true\" symmetric=\"true\" minsize=\"{em}em\" maxsize=\"{em}em\""),
                s,
            );
        }
        Node::Accent { kind, body } => {
            let wide = match &**body {
                Node::Row(v) => v.len() > 1,
                Node::Text(_) => true,
                _ => false,
            };
            *s += "<mover accent=\"true\">";
            row(body, s);
            mo(&kind.spacing().to_string(), if wide { " stretchy=\"true\"" } else { " stretchy=\"false\"" }, s);
            *s += "</mover>";
        }
        Node::Line { over, body } => {
            // A CSS border follows the box exactly in every engine.
            *s += &format!("<mrow class=\"{}\">", if *over { "ol" } else { "ul" });
            node(body, s);
            *s += "</mrow>";
        }
        Node::Brace { over, body, label } => {
            let (tag, ch) = if *over { ("mover", "⏞") } else { ("munder", "⏟") };
            let inner = |s: &mut String| {
                *s += &format!("<{tag}>");
                row(body, s);
                mo(ch, " stretchy=\"true\" accent=\"true\"", s);
                *s += &format!("</{tag}>");
            };
            match label {
                Some(l) => {
                    *s += &format!("<{tag}>");
                    inner(s);
                    row(l, s);
                    *s += &format!("</{tag}>");
                }
                None => inner(s),
            }
        }
        Node::Stack { base, over, under } => {
            let tag = match (over.is_some(), under.is_some()) {
                (true, true) => "munderover",
                (true, false) => "mover",
                _ => "munder",
            };
            *s += &format!("<{tag}>");
            row(base, s);
            if let Some(x) = under {
                row(x, s);
            }
            if let Some(x) = over {
                row(x, s);
            }
            *s += &format!("</{tag}>");
        }
        Node::Matrix { rows, open, close, kind } => {
            if !open.is_empty() {
                mo(open, " form=\"prefix\" fence=\"true\" stretchy=\"true\" symmetric=\"true\"", s);
            }
            let (class, disp) = match kind {
                MatrixKind::Matrix => ("mx", false),
                MatrixKind::Cases => ("cs", false),
                MatrixKind::Aligned => ("al", true),
                MatrixKind::Gathered => ("ga", true),
            };
            *s += &format!("<mtable class=\"{class}\"{}>", if disp { " displaystyle=\"true\"" } else { "" });
            for r in rows {
                *s += "<mtr>";
                for c in r {
                    *s += "<mtd>";
                    row(c, s);
                    *s += "</mtd>";
                }
                *s += "</mtr>";
            }
            *s += "</mtable>";
            if !close.is_empty() {
                mo(close, " form=\"postfix\" fence=\"true\" stretchy=\"true\" symmetric=\"true\"", s);
            }
        }
        Node::Space(w) => *s += &format!("<mspace width=\"{w:.4}em\"/>"),
        Node::Display(d, body) => {
            *s += &format!("<mstyle displaystyle=\"{d}\">");
            node(body, s);
            *s += "</mstyle>";
        }
        Node::Boxed(body) => {
            *s += "<mrow class=\"bx\">";
            node(body, s);
            *s += "</mrow>";
        }
        Node::Key { name, body } => {
            *s += &format!("<mrow data-key=\"{}\">", attr(name));
            node(body, s);
            *s += "</mrow>";
        }
        Node::Cd(c) => *s += &format!("<mtext>{}</mtext>", text(&c.describe())),
    }
}

#[cfg(test)]
mod tests {
    use crate::math::parse;

    #[test]
    fn markup_in_formulas_is_escaped() {
        let h = super::write(&parse(r"\text{<script>alert(1)</script>} < 3").unwrap(), true);
        assert!(!h.contains("<script"));
    }

    #[test]
    fn output_is_well_formed_xml() {
        for t in [
            r"\hat{\theta}=\operatorname*{arg\,max}_{\theta} p(y\mid\theta)",
            r"\begin{cases} 1 & x>0 \\ 0 & \text{otherwise}\end{cases}",
            r"\underbrace{a+b}_{\text{prior}} \overline{xy} \boxed{z} \key{k}{\sqrt[3]{x}}",
            r"a &= b \\ c &= d",
        ] {
            let h = super::write(&parse(t).unwrap(), true);
            roxmltree::Document::parse(&h).unwrap_or_else(|e| panic!("{t}: {e}\n{h}"));
        }
    }
}
