//! Office Math output, so equations stay editable in PowerPoint.

use super::symbols::Class;
use super::{Limits, Math, MatrixKind, Node};
use crate::esc::{attr, text};

/// `<m:oMath>` with runs in the given size (hundredths of a point) and color.
pub fn write(m: &Math, size: u32, color: &str) -> String {
    let w = Writer { size, color };
    let mut s = String::from("<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">");
    w.node(&m.node, &mut s);
    s += "</m:oMath>";
    s
}

struct Writer<'a> {
    size: u32,
    color: &'a str,
}

impl Writer<'_> {
    /// Run properties shared by every run and control character.
    fn rpr(&self, italic: bool) -> String {
        format!(
            "<a:rPr lang=\"en-US\" sz=\"{}\" i=\"{}\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>\
             <a:latin typeface=\"Cambria Math\" panose=\"02040503050406030204\" pitchFamily=\"18\" charset=\"0\"/></a:rPr>",
            self.size,
            u8::from(italic),
            self.color
        )
    }
    fn ctrl(&self) -> String {
        format!("<m:ctrlPr>{}</m:ctrlPr>", self.rpr(true))
    }
    fn run(&self, t: &str, upright: bool, s: &mut String) {
        if t.is_empty() {
            return;
        }
        let sty = if upright { "<m:rPr><m:sty m:val=\"p\"/></m:rPr>" } else { "" };
        *s += &format!("<m:r>{sty}{}<m:t xml:space=\"preserve\">{}</m:t></m:r>", self.rpr(!upright), text(t));
    }
    fn wrap(&self, tag: &str, n: &Node, s: &mut String) {
        *s += &format!("<m:{tag}>");
        self.node(n, s);
        *s += &format!("</m:{tag}>");
    }
    fn node(&self, n: &Node, s: &mut String) {
        match n {
            Node::Row(v) => self.row(v, s),
            Node::Sym { text, upright, .. } => self.run(text, *upright, s),
            Node::Num(t) | Node::Text(t) => {
                if matches!(n, Node::Text(_)) {
                    *s += &format!(
                        "<m:r><m:rPr><m:nor/></m:rPr>{}<m:t xml:space=\"preserve\">{}</m:t></m:r>",
                        self.rpr(false),
                        text(t)
                    );
                } else {
                    self.run(t, true, s)
                }
            }
            Node::Func { name, .. } => self.run(&format!("{name}\u{2061}"), true, s),
            Node::Frac { num, den, bar, .. } => {
                let t = if *bar { "bar" } else { "noBar" };
                *s += &format!("<m:f><m:fPr><m:type m:val=\"{t}\"/>{}</m:fPr>", self.ctrl());
                self.wrap("num", num, s);
                self.wrap("den", den, s);
                *s += "</m:f>";
            }
            Node::Root { index, body } => {
                let hide = if index.is_none() { "<m:degHide m:val=\"1\"/>" } else { "" };
                *s += &format!("<m:rad><m:radPr>{hide}{}</m:radPr>", self.ctrl());
                match index {
                    Some(i) => self.wrap("deg", i, s),
                    None => *s += "<m:deg/>",
                }
                self.wrap("e", body, s);
                *s += "</m:rad>";
            }
            Node::Script { base, sub, sup, limits } => {
                let lim = match (&**base, limits) {
                    (_, Limits::Always) => true,
                    (Node::Func { limits: l, .. }, Limits::Auto) => *l,
                    (Node::Classed { class: Class::Op, .. }, Limits::Auto) => true,
                    _ => false,
                };
                if lim {
                    let mut inner = String::new();
                    self.node(base, &mut inner);
                    if let Some(x) = sub {
                        let mut t = format!("<m:limLow><m:limLowPr>{}</m:limLowPr><m:e>{inner}</m:e>", self.ctrl());
                        self.wrap("lim", x, &mut t);
                        t += "</m:limLow>";
                        inner = t;
                    }
                    if let Some(x) = sup {
                        let mut t = format!("<m:limUpp><m:limUppPr>{}</m:limUppPr><m:e>{inner}</m:e>", self.ctrl());
                        self.wrap("lim", x, &mut t);
                        t += "</m:limUpp>";
                        inner = t;
                    }
                    *s += &inner;
                    return;
                }
                let tag = match (sub.is_some(), sup.is_some()) {
                    (true, true) => "sSubSup",
                    (true, false) => "sSub",
                    _ => "sSup",
                };
                *s += &format!("<m:{tag}><m:{tag}Pr>{}</m:{tag}Pr>", self.ctrl());
                self.wrap("e", base, s);
                if let Some(x) = sub {
                    self.wrap("sub", x, s);
                }
                if let Some(x) = sup {
                    self.wrap("sup", x, s);
                }
                *s += &format!("</m:{tag}>");
            }
            Node::Fence { open, close, body } => self.delim(open, close, s, |w, s| w.node(body, s)),
            Node::Big { ch, .. } => self.run(ch, true, s),
            Node::Accent { kind, body } => {
                *s += &format!("<m:acc><m:accPr><m:chr m:val=\"{}\"/>{}</m:accPr>", kind.combining(), self.ctrl());
                self.wrap("e", body, s);
                *s += "</m:acc>";
            }
            Node::Line { over, body } => {
                let pos = if *over { "top" } else { "bot" };
                *s += &format!("<m:bar><m:barPr><m:pos m:val=\"{pos}\"/>{}</m:barPr>", self.ctrl());
                self.wrap("e", body, s);
                *s += "</m:bar>";
            }
            Node::Brace { over, body, label } => {
                let (chr, pos, vert, lim) =
                    if *over { ("⏞", "top", "bot", "limUpp") } else { ("⏟", "bot", "top", "limLow") };
                let mut inner = format!(
                    "<m:groupChr><m:groupChrPr><m:chr m:val=\"{chr}\"/><m:pos m:val=\"{pos}\"/><m:vertJc m:val=\"{vert}\"/>{}</m:groupChrPr>",
                    self.ctrl()
                );
                self.wrap("e", body, &mut inner);
                inner += "</m:groupChr>";
                match label {
                    Some(l) => {
                        *s += &format!("<m:{lim}><m:{lim}Pr>{}</m:{lim}Pr><m:e>{inner}</m:e>", self.ctrl());
                        self.wrap("lim", l, s);
                        *s += &format!("</m:{lim}>");
                    }
                    None => *s += &inner,
                }
            }
            Node::Stack { base, over, under } => {
                let mut inner = String::new();
                self.node(base, &mut inner);
                for (x, lim) in [(under, "limLow"), (over, "limUpp")] {
                    if let Some(x) = x {
                        let mut t = format!("<m:{lim}><m:{lim}Pr>{}</m:{lim}Pr><m:e>{inner}</m:e>", self.ctrl());
                        self.wrap("lim", x, &mut t);
                        t += &format!("</m:{lim}>");
                        inner = t;
                    }
                }
                *s += &inner;
            }
            Node::Matrix { rows, open, close, kind } => match kind {
                MatrixKind::Aligned | MatrixKind::Gathered => self.eq_arr(rows, true, s),
                MatrixKind::Cases => self.delim("{", "", s, |w, s| w.eq_arr(rows, false, s)),
                MatrixKind::Matrix => {
                    let body = |w: &Self, s: &mut String| {
                        let cols = rows.iter().map(Vec::len).max().unwrap_or(1);
                        *s += &format!(
                            "<m:m><m:mPr><m:mcs><m:mc><m:mcPr><m:count m:val=\"{cols}\"/></m:mcPr></m:mc></m:mcs>{}</m:mPr>",
                            w.ctrl()
                        );
                        for r in rows {
                            *s += "<m:mr>";
                            for i in 0..cols {
                                match r.get(i) {
                                    Some(c) => w.wrap("e", c, s),
                                    None => *s += "<m:e/>",
                                }
                            }
                            *s += "</m:mr>";
                        }
                        *s += "</m:m>";
                    };
                    if open.is_empty() && close.is_empty() {
                        body(self, s)
                    } else {
                        self.delim(open, close, s, body)
                    }
                }
            },
            Node::Space(w) => {
                let t = if *w >= 0.9 {
                    "\u{2003}"
                } else if *w > 0.2 {
                    "\u{2005}"
                } else if *w > 0.0 {
                    "\u{2009}"
                } else {
                    ""
                };
                self.run(t, true, s)
            }
            Node::Cd(c) => self.run(&c.describe(), true, s),
            Node::Arrow { ch, over, under } => {
                // The form PowerPoint itself writes for an arrow with a label.
                let group = |x: Option<&Node>, pos: &str, s: &mut String| {
                    *s += &format!(
                        "<m:groupChr><m:groupChrPr><m:chr m:val=\"{ch}\"/><m:pos m:val=\"{pos}\"/><m:vertJc m:val=\"{pos}\"/>{}</m:groupChrPr><m:e>",
                        self.ctrl()
                    );
                    self.run("\u{2002}", true, s);
                    if let Some(x) = x {
                        self.node(x, s);
                    }
                    self.run("\u{2002}", true, s);
                    *s += "</m:e></m:groupChr>";
                };
                *s += &format!("<m:box><m:boxPr><m:opEmu m:val=\"1\"/>{}</m:boxPr><m:e>", self.ctrl());
                match (over, under) {
                    (Some(o), Some(u)) => {
                        *s += &format!("<m:limLow><m:limLowPr>{}</m:limLowPr><m:e>", self.ctrl());
                        group(Some(o), "bot", s);
                        *s += "</m:e>";
                        self.wrap("lim", u, s);
                        *s += "</m:limLow>";
                    }
                    (None, Some(u)) => group(Some(u), "top", s),
                    (o, None) => group(o.as_deref(), "bot", s),
                }
                *s += "</m:e></m:box>";
            }
            Node::Classed { class, body } => {
                if matches!(class, Class::Rel | Class::Bin) {
                    *s += &format!("<m:box><m:boxPr><m:opEmu m:val=\"1\"/>{}</m:boxPr>", self.ctrl());
                    self.wrap("e", body, s);
                    *s += "</m:box>";
                } else {
                    self.node(body, s)
                }
            }
            Node::Rule { premises, conclusion, label, left } => {
                let label = label.as_ref().map(|l| {
                    let small = Writer { size: self.size * 4 / 5, color: self.color };
                    let mut t = String::new();
                    small.node(l, &mut t);
                    t
                });
                if let (true, Some(l)) = (left, &label) {
                    *s += l;
                    self.run("\u{2005}", true, s);
                }
                *s += &format!("<m:f><m:fPr><m:type m:val=\"bar\"/>{}</m:fPr><m:num>", self.ctrl());
                if premises.is_empty() {
                    // An empty slot would show as a dotted box.
                    self.run("\u{2003}", true, s);
                }
                let nested = premises.iter().any(|p| matches!(p, Node::Rule { .. }));
                for (i, p) in premises.iter().enumerate() {
                    if i > 0 {
                        self.run("\u{2003}\u{2003}", true, s);
                    }
                    if nested && !matches!(p, Node::Rule { .. }) {
                        // Beside a rule, a plain premise stands level with the
                        // rule's conclusion: the lower half of a fraction
                        // without a bar.
                        *s += &format!("<m:f><m:fPr><m:type m:val=\"noBar\"/>{}</m:fPr><m:num>", self.ctrl());
                        self.run("\u{2003}", true, s);
                        *s += "</m:num>";
                        self.wrap("den", p, s);
                        *s += "</m:f>";
                    } else {
                        self.node(p, s);
                    }
                }
                *s += "</m:num>";
                self.wrap("den", conclusion, s);
                *s += "</m:f>";
                if let (false, Some(l)) = (left, &label) {
                    self.run("\u{2005}", true, s);
                    *s += l;
                }
            }
            Node::Display(_, body) | Node::Key { body, .. } => self.node(body, s),
            Node::Boxed(body) => {
                *s += &format!("<m:borderBox><m:borderBoxPr>{}</m:borderBoxPr>", self.ctrl());
                self.wrap("e", body, s);
                *s += "</m:borderBox>";
            }
        }
    }

    fn delim(&self, open: &str, close: &str, s: &mut String, body: impl FnOnce(&Self, &mut String)) {
        *s += &format!(
            "<m:d><m:dPr><m:begChr m:val=\"{}\"/><m:endChr m:val=\"{}\"/>{}</m:dPr><m:e>",
            attr(open),
            attr(close),
            self.ctrl()
        );
        body(self, s);
        *s += "</m:e></m:d>";
    }

    fn eq_arr(&self, rows: &[Vec<Node>], align: bool, s: &mut String) {
        *s += &format!("<m:eqArr><m:eqArrPr>{}</m:eqArrPr>", self.ctrl());
        for r in rows {
            *s += "<m:e>";
            for (i, c) in r.iter().enumerate() {
                if i > 0 {
                    // `&` inside an equation array is an alignment mark.
                    *s += &format!(
                        "<m:r>{}<m:t xml:space=\"preserve\">{}</m:t></m:r>",
                        self.rpr(false),
                        if align { "&amp;" } else { "\u{2003}&amp;" }
                    );
                }
                self.node(c, s);
            }
            *s += "</m:e>";
        }
        *s += "</m:eqArr>";
    }

    /// Sums and integrals own the expression that follows them.
    fn row(&self, v: &[Node], s: &mut String) {
        let mut i = 0;
        while i < v.len() {
            let nary = match &v[i] {
                Node::Script { base, sub, sup, limits } => match &**base {
                    Node::Sym { text, class: Class::Op, .. } => Some((text, sub, sup, *limits)),
                    _ => None,
                },
                Node::Sym { text, class: Class::Op, .. } => Some((text, &None, &None, Limits::Auto)),
                _ => None,
            };
            let Some((chr, sub, sup, limits)) = nary else {
                self.node(&v[i], s);
                i += 1;
                continue;
            };
            let end = v[i + 1..]
                .iter()
                .position(|n| {
                    matches!(
                        n,
                        Node::Sym { class: Class::Rel | Class::Bin | Class::Punct, .. }
                            | Node::Arrow { .. }
                            | Node::Classed { class: Class::Rel | Class::Bin | Class::Punct, .. }
                    )
                })
                .map_or(v.len(), |p| i + 1 + p);
            let loc = match limits {
                Limits::Never => "subSup",
                Limits::Always => "undOvr",
                Limits::Auto if "∫∬∭∮".contains(chr.as_str()) => "subSup",
                Limits::Auto => "undOvr",
            };
            *s += &format!("<m:nary><m:naryPr><m:chr m:val=\"{}\"/><m:limLoc m:val=\"{loc}\"/>", attr(chr));
            if sub.is_none() {
                *s += "<m:subHide m:val=\"1\"/>";
            }
            if sup.is_none() {
                *s += "<m:supHide m:val=\"1\"/>";
            }
            *s += &format!("{}</m:naryPr>", self.ctrl());
            match sub {
                Some(x) => self.wrap("sub", x, s),
                None => *s += "<m:sub/>",
            }
            match sup {
                Some(x) => self.wrap("sup", x, s),
                None => *s += "<m:sup/>",
            }
            *s += "<m:e>";
            self.row(&v[i + 1..end], s);
            *s += "</m:e></m:nary>";
            i = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::math::parse;

    #[test]
    fn well_formed() {
        for t in [
            r"\sum_{i=1}^n x_i = \int_0^1 f(x)\,dx",
            r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
            r"\hat{\theta} = \arg\max_\theta \left\{ \frac{a}{b} \right\}",
            r"\begin{cases} 1 & x>0 \\ 0 & \text{else} \end{cases}",
            r"\inferrule[\land I]{\inferrule*[left=Cut]{A \\ B}{C} \\ D}{E} \inferrule{ }{F}",
            r"A \xrightarrow[a]{b} B \xleftarrow{c} C \xmapsto[d]{} D \xrightarrow{} E",
            r"a \mathrel{R < S} b \mathbin{\&} c \mathop{\mathrm{colim}}_i \with \lvert x \rvert",
        ] {
            let x = super::write(&parse(t).unwrap(), 2400, "101010");
            let wrapped = format!("<r xmlns:a=\"a\">{x}</r>");
            roxmltree::Document::parse(&wrapped).unwrap_or_else(|e| panic!("{t}: {e}"));
        }
    }
}
