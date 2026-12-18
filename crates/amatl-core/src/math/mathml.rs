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

fn relation(n: Option<&Node>) -> bool {
    matches!(n, Some(Node::Sym { class: Class::Rel, .. }))
}

/// A relation, with or without its space on each side. TeX puts none
/// between two relations, so `:=` reads as one sign.
fn rel(t: &str, before: bool, after: bool, s: &mut String) {
    let w = |on: bool| if on { "0.2778em" } else { "0" };
    mo(t, &format!(" stretchy=\"false\" lspace=\"{}\" rspace=\"{}\"", w(before), w(after)), s);
}

fn node(n: &Node, s: &mut String) {
    match n {
        Node::Row(v) => {
            for (i, c) in v.iter().enumerate() {
                match c {
                    Node::Sym { text, class: Class::Rel, .. } => {
                        rel(text, i == 0 || !relation(v.get(i - 1)), !relation(v.get(i + 1)), s)
                    }
                    c => node(c, s),
                }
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
                mo(t, &format!(" form=\"{form}\" stretchy=\"false\" lspace=\"0\" rspace=\"0\""), s);
            }
            Class::Punct => mo(t, " separator=\"true\" form=\"postfix\" lspace=\"0\" rspace=\"0.1667em\"", s),
            Class::Rel => rel(t, true, true, s),
            // Signs were made ordinary by the parser; what is left is infix.
            // Browsers know the space around common operators only.
            Class::Bin => mo(t, " form=\"infix\" lspace=\"0.2222em\" rspace=\"0.2222em\"", s),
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
                Node::Classed { class, .. } => *class == Class::Op,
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
        Node::Arrow { ch, over, under } => {
            let tag = match (over.is_some(), under.is_some()) {
                (true, true) => "munderover",
                (false, true) => "munder",
                _ => "mover",
            };
            *s += &format!("<{tag}>");
            mo(ch, " stretchy=\"true\" lspace=\"0.2778em\" rspace=\"0.2778em\"", s);
            if over.is_none() && under.is_none() {
                *s += "<mspace width=\"1.6em\"/>";
            }
            // The space keeps a label off the head and the tail.
            for x in [under, over].into_iter().flatten() {
                *s += "<mrow><mspace width=\"0.6em\"/>";
                row(x, s);
                *s += "<mspace width=\"0.9em\"/></mrow>";
            }
            *s += &format!("</{tag}>");
        }
        Node::Classed { class, body } => {
            let w = match class {
                Class::Rel => "0.2778em",
                Class::Bin => "0.2222em",
                Class::Op | Class::Punct => "0.1667em",
                _ => "0",
            };
            let sp = format!("<mspace width=\"{w}\"/>");
            let (before, after) =
                (matches!(class, Class::Rel | Class::Bin | Class::Op), matches!(class, Class::Rel | Class::Bin | Class::Op | Class::Punct));
            *s += "<mrow>";
            if before {
                *s += &sp;
            }
            match &**body {
                // The class puts the space at both ends, so signs there bring none.
                Node::Row(v) => {
                    for (i, c) in v.iter().enumerate() {
                        match c {
                            Node::Sym { text, class: Class::Rel, .. } => {
                                rel(text, i > 0 && !relation(v.get(i - 1)), i + 1 < v.len() && !relation(v.get(i + 1)), s)
                            }
                            c => node(c, s),
                        }
                    }
                }
                b => node(b, s),
            }
            if after {
                *s += &sp;
            }
            *s += "</mrow>";
        }
        Node::Rule { premises, conclusion, label, left } => {
            // Every line of the tree is set at full size. The struts give the
            // premises one depth, so they all stand on one line whether or
            // not they carry a rule of their own.
            const FULL: &str = "<mstyle displaystyle=\"false\" scriptlevel=\"0\"><mspace width=\"0\" height=\"0.88em\" depth=\"0.36em\"/>";
            let label = label.as_ref().map(|l| {
                let mut t = String::from("<mrow class=\"il\">");
                node(l, &mut t);
                t + "</mrow>"
            });
            *s += "<mrow>";
            if let (true, Some(l)) = (left, &label) {
                *s += l;
                *s += "<mspace width=\"0.3em\"/>";
            }
            *s += "<mstyle displaystyle=\"false\" scriptlevel=\"0\"><mfrac>";
            if premises.is_empty() {
                *s += FULL;
                *s += "</mstyle>";
            } else {
                *s += "<mtable class=\"ir\"><mtr>";
                for p in premises {
                    *s += "<mtd>";
                    if matches!(p, Node::Rule { .. }) {
                        *s += "<mstyle displaystyle=\"false\" scriptlevel=\"0\">";
                    } else {
                        *s += FULL;
                    }
                    node(p, s);
                    *s += "</mstyle></mtd>";
                }
                *s += "</mtr></mtable>";
            }
            *s += FULL;
            node(conclusion, s);
            *s += "</mstyle></mfrac></mstyle>";
            if let (false, Some(l)) = (left, &label) {
                *s += "<mspace width=\"0.3em\"/>";
                *s += l;
            }
            *s += "</mrow>";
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
    fn relations_in_a_row_read_as_one() {
        let h = super::write(&parse("a ::= b").unwrap(), false);
        let space: Vec<&str> = h.split("<mo stretchy").skip(1).map(|m| &m[..m.find('>').unwrap()]).collect();
        assert_eq!(
            space,
            [
                "=\"false\" lspace=\"0.2778em\" rspace=\"0\"",
                "=\"false\" lspace=\"0\" rspace=\"0\"",
                "=\"false\" lspace=\"0\" rspace=\"0.2778em\""
            ]
        );
        // A lone relation in a script has no neighbors to keep off.
        assert!(!super::write(&parse(r"s^\frown t").unwrap(), false).contains("0.2778em"));
    }

    #[test]
    fn output_is_well_formed_xml() {
        for t in [
            r"\hat{\theta}=\operatorname*{arg\,max}_{\theta} p(y\mid\theta)",
            r"\begin{cases} 1 & x>0 \\ 0 & \text{otherwise}\end{cases}",
            r"\underbrace{a+b}_{\text{prior}} \overline{xy} \boxed{z} \key{k}{\sqrt[3]{x}}",
            r"a &= b \\ c &= d",
            r"\inferrule[\land I]{\inferrule*[left=Cut]{A \\ B}{C} \\ D}{E} \inferrule{ }{F}",
            r"A \xrightarrow[a]{b} B \xleftarrow{c} C \xmapsto[d]{} D \xrightarrow{} E",
            r"a \mathrel{R < S} b \mathbin{\&} c \mathop{\mathrm{colim}}_i \with \lvert x \rvert",
        ] {
            let h = super::write(&parse(t).unwrap(), true);
            roxmltree::Document::parse(&h).unwrap_or_else(|e| panic!("{t}: {e}\n{h}"));
        }
    }
}
