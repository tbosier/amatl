//! Math: one syntax tree parsed from a documented LaTeX subset, written out as
//! Typst math (PDF), MathML (HTML) and OMML (PowerPoint).

pub mod cd;
pub mod cdraw;
pub mod macros;
pub mod mathml;
pub mod omml;
pub mod parse;
pub mod symbols;
pub mod typst;

pub use macros::{parse_with, Macros};
pub use parse::{parse, MathError};
pub use symbols::Class;

#[derive(Debug, Clone, PartialEq)]
pub struct Math {
    pub tex: String,
    pub node: Node,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limits {
    Auto,
    Always,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentKind {
    Hat,
    Tilde,
    Bar,
    Vec,
    Dot,
    Ddot,
    Breve,
    Check,
    Acute,
    Grave,
}

impl AccentKind {
    /// Spacing character, used by MathML.
    pub fn spacing(self) -> char {
        match self {
            AccentKind::Hat => '^',
            AccentKind::Tilde => '~',
            AccentKind::Bar => '¯',
            AccentKind::Vec => '→',
            AccentKind::Dot => '˙',
            AccentKind::Ddot => '¨',
            AccentKind::Breve => '˘',
            AccentKind::Check => 'ˇ',
            AccentKind::Acute => '´',
            AccentKind::Grave => '`',
        }
    }
    /// Combining character, used by OMML.
    pub fn combining(self) -> char {
        match self {
            AccentKind::Hat => '\u{302}',
            AccentKind::Tilde => '\u{303}',
            AccentKind::Bar => '\u{305}',
            AccentKind::Vec => '\u{20d7}',
            AccentKind::Dot => '\u{307}',
            AccentKind::Ddot => '\u{308}',
            AccentKind::Breve => '\u{306}',
            AccentKind::Check => '\u{30c}',
            AccentKind::Acute => '\u{301}',
            AccentKind::Grave => '\u{300}',
        }
    }
    pub fn typst(self) -> &'static str {
        match self {
            AccentKind::Hat => "hat",
            AccentKind::Tilde => "tilde",
            AccentKind::Bar => "macron",
            AccentKind::Vec => "arrow",
            AccentKind::Dot => "dot",
            AccentKind::Ddot => "dot.double",
            AccentKind::Breve => "breve",
            AccentKind::Check => "caron",
            AccentKind::Acute => "acute",
            AccentKind::Grave => "grave",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixKind {
    Matrix,
    Cases,
    /// Columns alternate right and left around `&`.
    Aligned,
    Gathered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FracStyle {
    Auto,
    Display,
    Inline,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Row(Vec<Node>),
    Sym { text: String, class: Class, upright: bool },
    Num(String),
    Text(String),
    Func { name: String, limits: bool },
    Frac { num: Box<Node>, den: Box<Node>, style: FracStyle, bar: bool },
    Root { index: Option<Box<Node>>, body: Box<Node> },
    Script { base: Box<Node>, sub: Option<Box<Node>>, sup: Option<Box<Node>>, limits: Limits },
    Fence { open: String, close: String, body: Box<Node> },
    Big { ch: String, size: u8, class: Class },
    Accent { kind: AccentKind, body: Box<Node> },
    Line { over: bool, body: Box<Node> },
    Brace { over: bool, body: Box<Node>, label: Option<Box<Node>> },
    Stack { base: Box<Node>, over: Option<Box<Node>>, under: Option<Box<Node>> },
    Matrix { rows: Vec<Vec<Node>>, open: String, close: String, kind: MatrixKind },
    /// `\xrightarrow[under]{over}`: an arrow as long as its labels.
    Arrow { ch: &'static str, over: Option<Box<Node>>, under: Option<Box<Node>> },
    /// `\mathrel{...}` and its family: the body spaces as this class.
    Classed { class: Class, body: Box<Node> },
    /// An inference rule: premises over a line over a conclusion.
    Rule { premises: Vec<Node>, conclusion: Box<Node>, label: Option<Box<Node>>, left: bool },
    Space(f64),
    Display(bool, Box<Node>),
    Boxed(Box<Node>),
    /// Author-chosen identity: `\key{name}{...}` travels between frames.
    Key { name: String, body: Box<Node> },
    /// A commutative diagram. It is always a whole display formula.
    Cd(Box<cd::Cd>),
}

impl Node {
    pub fn children(&self) -> Vec<&Node> {
        match self {
            Node::Row(v) => v.iter().collect(),
            Node::Frac { num, den, .. } => vec![num, den],
            Node::Root { index, body } => index.iter().map(|b| &**b).chain([&**body]).collect(),
            Node::Script { base, sub, sup, .. } => {
                let mut v = vec![&**base];
                v.extend(sub.iter().map(|b| &**b));
                v.extend(sup.iter().map(|b| &**b));
                v
            }
            Node::Fence { body, .. }
            | Node::Accent { body, .. }
            | Node::Line { body, .. }
            | Node::Display(_, body)
            | Node::Boxed(body)
            | Node::Classed { body, .. }
            | Node::Key { body, .. } => vec![body],
            Node::Brace { body, label, .. } => {
                let mut v = vec![&**body];
                v.extend(label.iter().map(|b| &**b));
                v
            }
            Node::Stack { base, over, under } => {
                let mut v = vec![&**base];
                v.extend(over.iter().map(|b| &**b));
                v.extend(under.iter().map(|b| &**b));
                v
            }
            Node::Matrix { rows, .. } => rows.iter().flatten().collect(),
            Node::Cd(c) => c.parts(),
            Node::Arrow { over, under, .. } => over.iter().chain(under).map(|b| &**b).collect(),
            Node::Rule { premises, conclusion, label, .. } => {
                premises.iter().chain([&**conclusion]).chain(label.iter().map(|b| &**b)).collect()
            }
            Node::Sym { .. } | Node::Num(_) | Node::Text(_) | Node::Func { .. } | Node::Big { .. } | Node::Space(_) => {
                vec![]
            }
        }
    }

    /// Every character the equation draws, for font coverage checks.
    pub fn chars(&self, out: &mut Vec<char>) {
        match self {
            Node::Sym { text, .. } | Node::Num(text) | Node::Text(text) => out.extend(text.chars()),
            Node::Func { name, .. } => out.extend(name.chars()),
            Node::Big { ch, .. } => out.extend(ch.chars()),
            Node::Arrow { ch, .. } => out.extend(ch.chars()),
            Node::Fence { open, close, .. } => out.extend(open.chars().chain(close.chars())),
            _ => {}
        }
        for c in self.children() {
            c.chars(out);
        }
    }
}

impl Math {
    /// The diagram, when the formula is one.
    pub fn diagram(&self) -> Option<&cd::Cd> {
        match &self.node {
            Node::Cd(c) => Some(c),
            _ => None,
        }
    }

    /// Linear text reading of the formula, for alt text and plain contexts.
    pub fn plain(&self) -> String {
        let mut s = String::new();
        plain(&self.node, &mut s);
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

fn group(n: &Node, s: &mut String) {
    let mut t = String::new();
    plain(n, &mut t);
    let t = t.trim();
    if t.chars().count() <= 1 {
        *s += t;
    } else {
        *s += &format!("({t})");
    }
}

fn plain(n: &Node, s: &mut String) {
    match n {
        Node::Row(v) => {
            for (i, c) in v.iter().enumerate() {
                let rel = |n: &Node| matches!(n, Node::Sym { class: Class::Rel, .. });
                // Two relations in a row are one sign, as in `:=`.
                if i > 0 && rel(c) && rel(&v[i - 1]) {
                    s.truncate(s.trim_end().len());
                    let mut t = String::new();
                    plain(c, &mut t);
                    *s += t.trim_start();
                } else {
                    plain(c, s);
                }
            }
        }
        Node::Sym { text, class, .. } => match class {
            Class::Bin | Class::Rel => *s += &format!(" {text} "),
            Class::Punct => *s += &format!("{text} "),
            _ => *s += text,
        },
        Node::Num(t) | Node::Text(t) => *s += t,
        Node::Func { name, .. } => *s += &format!(" {name} "),
        Node::Frac { num, den, bar, .. } => {
            if *bar {
                group(num, s);
                *s += "/";
                group(den, s);
            } else {
                *s += "(";
                plain(num, s);
                *s += " choose ";
                plain(den, s);
                *s += ")";
            }
        }
        Node::Root { index, body } => {
            match index {
                Some(i) => {
                    *s += "root ";
                    group(i, s);
                    *s += " of ";
                }
                None => *s += "√",
            }
            group(body, s);
        }
        Node::Script { base, sub, sup, .. } => {
            plain(base, s);
            if let Some(b) = sub {
                *s += "_";
                group(b, s);
            }
            if let Some(b) = sup {
                *s += "^";
                group(b, s);
            }
        }
        Node::Fence { open, close, body } => {
            *s += open;
            plain(body, s);
            *s += close;
        }
        Node::Big { ch, .. } => *s += ch,
        Node::Accent { kind, body } => {
            let mut t = String::new();
            plain(body, &mut t);
            if t.trim().chars().count() == 1 {
                *s += t.trim();
                s.push(kind.combining());
            } else {
                *s += &t;
            }
        }
        Node::Line { body, .. } | Node::Display(_, body) | Node::Boxed(body) | Node::Key { body, .. } => plain(body, s),
        Node::Brace { body, label, .. } => {
            plain(body, s);
            if let Some(l) = label {
                *s += " [";
                plain(l, s);
                *s += "]";
            }
        }
        Node::Stack { base, over, under } => {
            plain(base, s);
            for x in [over, under].into_iter().flatten() {
                *s += " [";
                plain(x, s);
                *s += "]";
            }
        }
        Node::Arrow { ch, over, under } => {
            *s += &format!(" {ch}");
            for (mark, x) in [("^", over), ("_", under)] {
                if let Some(x) = x {
                    *s += mark;
                    group(x, s);
                }
            }
            *s += " ";
        }
        Node::Classed { class, body } => {
            let pad = if matches!(class, Class::Rel | Class::Bin) { " " } else { "" };
            *s += pad;
            plain(body, s);
            *s += pad;
        }
        Node::Rule { premises, conclusion, label, .. } => {
            *s += "(";
            for (i, p) in premises.iter().enumerate() {
                if i > 0 {
                    *s += "; ";
                }
                plain(p, s);
            }
            *s += ")/";
            group(conclusion, s);
            if let Some(l) = label {
                *s += " [";
                plain(l, s);
                *s += "]";
            }
        }
        Node::Matrix { rows, open, close, .. } => {
            *s += open;
            for (i, r) in rows.iter().enumerate() {
                if i > 0 {
                    *s += "; ";
                }
                for (j, c) in r.iter().enumerate() {
                    if j > 0 {
                        *s += " ";
                    }
                    plain(c, s);
                }
            }
            *s += close;
        }
        Node::Space(w) => {
            if *w > 0.1 {
                s.push(' ')
            }
        }
        Node::Cd(c) => *s += &c.describe(),
    }
}
