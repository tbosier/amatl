use super::symbols::{self, styled, Class, Variant};
use super::{AccentKind, FracStyle, Limits, Math, MatrixKind, Node};
use crate::diag::suggest;
use std::ops::Range;

#[derive(Debug, Clone, PartialEq)]
pub struct MathError {
    pub message: String,
    pub span: Range<usize>,
    pub help: Option<String>,
}

const MAX_DEPTH: usize = 48;
pub(super) const MAX_LEN: usize = 16 * 1024;

pub fn parse(tex: &str) -> Result<Math, MathError> {
    if tex.len() > MAX_LEN {
        return Err(MathError { message: "formula is longer than 16 KB".into(), span: 0..1, help: None });
    }
    if let Some(d) = super::cd::parse(tex, &parse) {
        return d;
    }
    let mut p = Parser { s: tex, pos: 0, depth: 0, variant: Variant::Normal };
    let mut node = p.top()?;
    unary(&mut node, &mut None);
    p.ws();
    if p.pos < tex.len() {
        let c = p.peek().unwrap();
        return Err(p.err_here(match c {
            '}' => "unmatched `}` in formula".into(),
            '&' => "`&` only works inside an environment such as aligned or matrix".into(),
            _ => format!("unexpected `{c}` in formula"),
        }));
    }
    Ok(Math { tex: trim(tex).to_string(), node })
}

struct Parser<'a> {
    s: &'a str,
    pos: usize,
    depth: usize,
    variant: Variant,
}

type R<T> = Result<T, MathError>;

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> {
        self.s[self.pos..].chars().next()
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }
    fn ws(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => {
                    self.bump();
                }
                Some('%') => {
                    while let Some(c) = self.bump() {
                        if c == '\n' {
                            break;
                        }
                    }
                }
                _ => break,
            }
        }
    }
    fn err(&self, span: Range<usize>, m: impl Into<String>) -> MathError {
        MathError { message: m.into(), span, help: None }
    }
    fn err_here(&self, m: String) -> MathError {
        let end = self.pos + self.peek().map_or(0, |c| c.len_utf8());
        let start = self.pos.min(self.s.len());
        self.err(start..end.max(start), m)
    }

    /// Peek at a command name without consuming it.
    fn peek_cmd(&self) -> Option<&'a str> {
        let rest = self.s[self.pos..].strip_prefix('\\')?;
        let n = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        if n == 0 {
            let c = rest.chars().next()?;
            Some(&rest[..c.len_utf8()])
        } else {
            Some(&rest[..n])
        }
    }
    fn take_cmd(&mut self) -> Option<&'a str> {
        let c = self.peek_cmd()?;
        self.pos += 1 + c.len();
        Some(c)
    }

    /// A whole formula; `\\` at the top level makes aligned lines.
    fn top(&mut self) -> R<Node> {
        let mut rows = vec![vec![]];
        loop {
            let cell = self.row(false)?;
            rows.last_mut().unwrap().push(cell);
            self.ws();
            if self.peek() == Some('&') {
                self.bump();
            } else if self.peek_cmd() == Some("\\") {
                self.take_cmd();
                self.skip_row_gap();
                rows.push(vec![]);
            } else {
                break;
            }
        }
        if rows.len() == 1 && rows[0].len() == 1 {
            return Ok(rows.pop().unwrap().pop().unwrap());
        }
        while rows.len() > 1 && rows.last().is_some_and(|r| r.iter().all(is_empty)) {
            rows.pop();
        }
        let aligned = rows.iter().any(|r| r.len() > 1);
        Ok(Node::Matrix {
            rows,
            open: String::new(),
            close: String::new(),
            kind: if aligned { MatrixKind::Aligned } else { MatrixKind::Gathered },
        })
    }

    /// `\\[4pt]` spacing is accepted and ignored.
    fn skip_row_gap(&mut self) {
        if self.s[self.pos..].starts_with('[') {
            if let Some(i) = self.s[self.pos..].find(']') {
                self.pos += i + 1;
            }
        }
    }

    fn row(&mut self, in_fence: bool) -> R<Node> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.err_here(format!("formula is nested more than {MAX_DEPTH} levels deep")));
        }
        let saved = self.variant;
        let mut out: Vec<Node> = vec![];
        loop {
            self.ws();
            let Some(c) = self.peek() else { break };
            if c == '}' || c == '&' {
                break;
            }
            if let Some(cmd) = self.peek_cmd() {
                if matches!(cmd, "\\" | "end") || (cmd == "right" || cmd == "middle") && in_fence {
                    break;
                }
                if cmd == "right" {
                    return Err(self.err(self.pos..self.pos + 6, "`\\right` without a matching `\\left`"));
                }
                if matches!(cmd, "displaystyle" | "textstyle") {
                    self.take_cmd();
                    let rest = self.row(in_fence)?;
                    out.push(Node::Display(cmd == "displaystyle", Box::new(rest)));
                    break;
                }
                if matches!(cmd, "rm" | "bf" | "it") {
                    self.take_cmd();
                    self.variant = match cmd {
                        "rm" => Variant::Upright,
                        "bf" => Variant::Bold,
                        _ => Variant::Italic,
                    };
                    continue;
                }
                if matches!(cmd, "limits" | "nolimits") {
                    let at = self.pos;
                    self.take_cmd();
                    let lim = if cmd == "limits" { Limits::Always } else { Limits::Never };
                    match out.pop() {
                        Some(base) => {
                            let n = self.scripts(base, lim)?;
                            out.push(n);
                        }
                        None => return Err(self.err(at..self.pos, "nothing for this command to apply to")),
                    }
                    continue;
                }
            }
            let atom = if c == '^' || c == '_' { Node::Row(vec![]) } else { self.atom()? };
            let n = self.scripts(atom, Limits::Auto)?;
            out.push(n);
        }
        self.variant = saved;
        self.depth -= 1;
        Ok(if out.len() == 1 { out.pop().unwrap() } else { Node::Row(out) })
    }

    fn scripts(&mut self, base: Node, mut limits: Limits) -> R<Node> {
        let (mut sub, mut sup): (Option<Node>, Option<Node>) = (None, None);
        let mut primes = 0;
        loop {
            self.ws();
            match self.peek() {
                Some('\'') => {
                    self.bump();
                    primes += 1;
                }
                Some('^') => {
                    let at = self.pos;
                    self.bump();
                    if sup.is_some() {
                        return Err(self.err(at..at + 1, "two superscripts on one symbol; use braces"));
                    }
                    sup = Some(self.arg()?);
                }
                Some('_') => {
                    let at = self.pos;
                    self.bump();
                    if sub.is_some() {
                        return Err(self.err(at..at + 1, "two subscripts on one symbol; use braces"));
                    }
                    sub = Some(self.arg()?);
                }
                Some('\\') if matches!(self.peek_cmd(), Some("limits" | "nolimits")) => {
                    limits = if self.take_cmd() == Some("limits") { Limits::Always } else { Limits::Never };
                }
                _ => break,
            }
        }
        if primes > 0 {
            let p = Node::Sym { text: "′".repeat(primes), class: Class::Ord, upright: true };
            sup = Some(match sup {
                Some(s) => Node::Row(vec![p, s]),
                None => p,
            });
        }
        if sub.is_none() && sup.is_none() {
            return Ok(base);
        }
        // \underbrace{x}_{label} takes its script as a label.
        match (base, sub, sup) {
            (Node::Brace { over: false, body, label: None }, Some(l), None) => {
                Ok(Node::Brace { over: false, body, label: Some(Box::new(l)) })
            }
            (Node::Brace { over: true, body, label: None }, None, Some(l)) => {
                Ok(Node::Brace { over: true, body, label: Some(Box::new(l)) })
            }
            (base, sub, sup) => {
                Ok(Node::Script { base: Box::new(base), sub: sub.map(Box::new), sup: sup.map(Box::new), limits })
            }
        }
    }

    /// `{group}` or a single token. As in TeX, a lone symbol here is ordinary:
    /// `s^\frown` has no space around the sign.
    fn arg(&mut self) -> R<Node> {
        self.raw_arg().map(lone_is_ordinary)
    }

    /// An argument that keeps the class of a lone symbol, for the base of
    /// `\overset`, which stays a relation if it was one.
    fn raw_arg(&mut self) -> R<Node> {
        self.ws();
        match self.peek() {
            Some('{') => self.raw_group(),
            Some('}') | Some('&') | None => Err(self.err_here("expected something here, such as `{x}`".into())),
            Some(c) if c.is_ascii_digit() => {
                self.bump();
                Ok(self.digit(c))
            }
            _ => self.atom(),
        }
    }

    fn group(&mut self) -> R<Node> {
        // As in TeX, a lone symbol in braces is ordinary: `100{,}000` has no
        // space after the comma.
        self.raw_group().map(lone_is_ordinary)
    }

    fn raw_group(&mut self) -> R<Node> {
        let at = self.pos;
        self.bump();
        let n = self.row(false)?;
        if self.peek() != Some('}') {
            return Err(self.err(at..at + 1, "this `{` is never closed"));
        }
        self.bump();
        Ok(n)
    }

    /// The text of `[...]`, if one is next, and where it starts.
    fn option(&mut self) -> R<Option<Range<usize>>> {
        self.ws();
        if self.peek() != Some('[') {
            return Ok(None);
        }
        self.bump();
        let start = self.pos;
        let mut level = 0;
        // The level outside a `\text{...}` group, where `%` is a percent sign.
        let mut text: Option<i32> = None;
        while let Some(c) = self.bump() {
            match c {
                '\\' => {
                    let word: String = self.s[self.pos..].chars().take_while(char::is_ascii_alphabetic).collect();
                    if word.is_empty() {
                        self.bump();
                    } else {
                        self.pos += word.len();
                        if text.is_none() && super::macros::TEXT.contains(&word.as_str()) && self.s[self.pos..].trim_start().starts_with('{') {
                            text = Some(level);
                        }
                    }
                }
                '%' if text.is_none() => {
                    while self.bump().is_some_and(|c| c != '\n') {}
                }
                '{' => level += 1,
                '}' => {
                    level -= 1;
                    if text == Some(level) {
                        text = None;
                    }
                }
                ']' if level <= 0 => return Ok(Some(start..self.pos - 1)),
                _ => {}
            }
        }
        Err(self.err(start - 1..start, "this `[` is never closed"))
    }

    /// Math from a part of the formula, such as the text of an option.
    fn part(&self, r: Range<usize>, what: &str) -> R<Node> {
        let mut p = Parser { s: &self.s[r.clone()], pos: 0, depth: self.depth + 1, variant: self.variant };
        let node = p.row(false).map_err(|mut e| {
            e.span = e.span.start + r.start..e.span.end + r.start;
            e
        })?;
        if p.pos < p.s.len() {
            return Err(self.err(r, format!("could not read {what}")));
        }
        Ok(node)
    }

    /// Raw text inside braces.
    fn raw(&mut self) -> R<String> {
        self.ws();
        let at = self.pos;
        if self.peek() != Some('{') {
            return Err(self.err_here("expected `{text}`".into()));
        }
        self.bump();
        let start = self.pos;
        let mut level = 1;
        while let Some(c) = self.bump() {
            match c {
                '\\' => {
                    self.bump();
                }
                '{' => level += 1,
                '}' => {
                    level -= 1;
                    if level == 0 {
                        return Ok(self.s[start..self.pos - 1].to_string());
                    }
                }
                _ => {}
            }
        }
        Err(self.err(at..at + 1, "this `{` is never closed"))
    }

    /// Text in which `\,` `\_` and friends are unescaped.
    fn plain_text(&mut self) -> R<String> {
        let at = self.pos;
        let r = self.raw()?;
        let mut out = String::new();
        let mut it = r.chars().peekable();
        while let Some(c) = it.next() {
            match c {
                '\\' => match it.next() {
                    Some(',') | Some(' ') | Some(';') => out.push(' '),
                    Some(c) if "%&$#_{}".contains(c) => out.push(c),
                    Some(c) if c.is_ascii_alphabetic() => {
                        return Err(MathError {
                            message: "commands do not work inside \\text".into(),
                            span: at..self.pos,
                            help: Some("close the text first: \\text{for } \\alpha \\text{ only}".into()),
                        })
                    }
                    _ => {}
                },
                '~' => out.push('\u{a0}'),
                '{' | '}' => {}
                c => out.push(c),
            }
        }
        Ok(out)
    }

    fn digit(&self, c: char) -> Node {
        match self.variant {
            Variant::Normal | Variant::Upright | Variant::Italic => Node::Num(c.to_string()),
            v => Node::Sym { text: styled(c, v).0.to_string(), class: Class::Ord, upright: true },
        }
    }

    fn letter(&self, c: char) -> Node {
        let (ch, upright) = styled(c, self.variant);
        Node::Sym { text: ch.to_string(), class: Class::Ord, upright }
    }

    fn atom(&mut self) -> R<Node> {
        self.ws();
        let at = self.pos;
        let Some(c) = self.peek() else { return Err(self.err_here("the formula ends too early".into())) };
        match c {
            '{' => self.group(),
            '\\' => self.command(),
            '0'..='9' if matches!(self.variant, Variant::Normal | Variant::Upright | Variant::Italic) => {
                let mut t = String::new();
                while let Some(c) = self.peek() {
                    let next_digit = self.s[self.pos + c.len_utf8()..].starts_with(|d: char| d.is_ascii_digit());
                    if c.is_ascii_digit() || (c == '.' || c == ',') && next_digit && !self.comma_is_list(c) {
                        t.push(c);
                        self.bump();
                    } else {
                        break;
                    }
                }
                Ok(Node::Num(t))
            }
            '0'..='9' => {
                self.bump();
                Ok(self.digit(c))
            }
            '-' => {
                self.bump();
                Ok(Node::Sym { text: "−".into(), class: Class::Bin, upright: true })
            }
            '~' => {
                self.bump();
                Ok(Node::Space(0.25))
            }
            '|' => {
                self.bump();
                Ok(Node::Sym { text: "|".into(), class: Class::Ord, upright: true })
            }
            '#' | '$' => Err(self.err(at..at + 1, format!("`{c}` has no meaning inside a formula"))),
            c if c.is_alphabetic() => {
                self.bump();
                Ok(self.letter(c))
            }
            c if c.is_control() => Err(self.err(at..at + c.len_utf8(), "control character in formula")),
            c => {
                self.bump();
                Ok(Node::Sym { text: c.to_string(), class: symbols::char_class(c), upright: true })
            }
        }
    }

    /// `1,000` is a number, `f(1,2)` is a list.
    fn comma_is_list(&self, c: char) -> bool {
        if c != ',' {
            return false;
        }
        let rest = &self.s[self.pos + 1..];
        let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
        digits != 3
    }

    fn with_variant(&mut self, v: Variant) -> R<Node> {
        let saved = std::mem::replace(&mut self.variant, v);
        let r = self.arg();
        self.variant = saved;
        r
    }

    fn delim(&mut self) -> R<String> {
        self.ws();
        let at = self.pos;
        if let Some(cmd) = self.take_cmd() {
            return match cmd {
                "{" | "lbrace" => Ok("{".into()),
                "}" | "rbrace" => Ok("}".into()),
                "|" => Ok("‖".into()),
                c => match symbols::symbol(c) {
                    Some((t, Class::Open | Class::Close | Class::Ord)) => Ok(t.into()),
                    Some((t, Class::Rel)) if c.ends_with("arrow") => Ok(t.into()),
                    _ => Err(self.err(at..self.pos, format!("`\\{c}` is not a delimiter"))),
                },
            };
        }
        match self.bump() {
            Some('.') => Ok(String::new()),
            Some(c) if "()[]|/".contains(c) => Ok(c.to_string()),
            Some('<') => Ok("⟨".into()),
            Some('>') => Ok("⟩".into()),
            _ => Err(self.err(at..self.pos, "expected a delimiter such as ( [ \\{ or |")),
        }
    }

    fn command(&mut self) -> R<Node> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.err_here(format!("formula is nested more than {MAX_DEPTH} levels deep")));
        }
        let n = self.command_inner()?;
        self.depth -= 1;
        Ok(n)
    }

    fn command_inner(&mut self) -> R<Node> {
        let at = self.pos;
        let Some(cmd) = self.take_cmd() else {
            return Err(self.err(at..at + 1, "a lone backslash at the end of the formula"));
        };
        let accent = |k| Some(k);
        let acc = match cmd {
            "hat" | "widehat" => accent(AccentKind::Hat),
            "tilde" | "widetilde" => accent(AccentKind::Tilde),
            "bar" => accent(AccentKind::Bar),
            "vec" => accent(AccentKind::Vec),
            "dot" => accent(AccentKind::Dot),
            "ddot" => accent(AccentKind::Ddot),
            "breve" => accent(AccentKind::Breve),
            "check" => accent(AccentKind::Check),
            "acute" => accent(AccentKind::Acute),
            "grave" => accent(AccentKind::Grave),
            _ => None,
        };
        if let Some(kind) = acc {
            return Ok(Node::Accent { kind, body: Box::new(self.arg()?) });
        }
        if let Some((t, class)) = symbols::symbol(cmd) {
            let c = t.chars().next().unwrap();
            let greek = ('Α'..='ω').contains(&c);
            let upright = class != Class::Ord || ('Α'..='Ω').contains(&c) || !c.is_alphabetic();
            if greek && matches!(self.variant, Variant::Bold | Variant::BoldItalic) {
                let (ch, up) = styled(c, self.variant);
                return Ok(Node::Sym { text: ch.to_string(), class, upright: up });
            }
            return Ok(Node::Sym { text: t.into(), class, upright });
        }
        if let Some((name, limits)) = symbols::func(cmd) {
            return Ok(Node::Func { name: name.into(), limits });
        }
        let space = match cmd {
            "," | "thinspace" => Some(1.0 / 6.0),
            ":" | ">" | "medspace" => Some(2.0 / 9.0),
            ";" | "thickspace" => Some(5.0 / 18.0),
            "!" => Some(-1.0 / 6.0),
            " " => Some(0.25),
            "quad" => Some(1.0),
            "qquad" => Some(2.0),
            _ => None,
        };
        if let Some(w) = space {
            return Ok(Node::Space(w));
        }
        Ok(match cmd {
            "frac" | "dfrac" | "tfrac" => {
                let num = Box::new(self.arg()?);
                let den = Box::new(self.arg()?);
                let style = match cmd {
                    "dfrac" => FracStyle::Display,
                    "tfrac" => FracStyle::Inline,
                    _ => FracStyle::Auto,
                };
                Node::Frac { num, den, style, bar: true }
            }
            "binom" => {
                let num = Box::new(self.arg()?);
                let den = Box::new(self.arg()?);
                let f = Node::Frac { num, den, style: FracStyle::Auto, bar: false };
                Node::Fence { open: "(".into(), close: ")".into(), body: Box::new(f) }
            }
            "sqrt" => {
                let index = match self.option()? {
                    Some(r) => Some(Box::new(self.part(r, "the root index")?)),
                    None => None,
                };
                Node::Root { index, body: Box::new(self.arg()?) }
            }
            "left" => {
                let open = self.delim()?;
                let mut body = vec![self.row(true)?];
                loop {
                    match self.peek_cmd() {
                        Some("middle") => {
                            self.take_cmd();
                            let d = self.delim()?;
                            body.push(Node::Sym { text: d, class: Class::Rel, upright: true });
                            body.push(self.row(true)?);
                        }
                        Some("right") => {
                            self.take_cmd();
                            let close = self.delim()?;
                            let body = if body.len() == 1 { body.pop().unwrap() } else { Node::Row(body) };
                            break Node::Fence { open, close, body: Box::new(body) };
                        }
                        _ => return Err(self.err(at..at + 5, "`\\left` without a matching `\\right`")),
                    }
                }
            }
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl" | "biggr" | "Biggl"
            | "Biggr" => {
                let size = if cmd.starts_with("bigg") {
                    3
                } else if cmd.starts_with("Bigg") {
                    4
                } else if cmd.starts_with("Big") {
                    2
                } else {
                    1
                };
                let ch = self.delim()?;
                let class = match (cmd.chars().last(), ch.as_str()) {
                    (Some('l'), _) | (_, "(" | "[" | "{" | "⟨" | "⌊" | "⌈") => Class::Open,
                    (Some('r'), _) | (_, ")" | "]" | "}" | "⟩" | "⌋" | "⌉") => Class::Close,
                    _ => Class::Ord,
                };
                Node::Big { ch, size, class }
            }
            "text" | "textrm" | "mbox" | "textbf" | "textit" => Node::Text(self.plain_text()?),
            "operatorname" => {
                let star = self.s[self.pos..].starts_with('*');
                if star {
                    self.bump();
                }
                let raw = self.raw()?;
                let name = raw.replace("\\,", "\u{2009}").replace("\\ ", " ").replace(['{', '}'], "");
                if name.contains('\\') {
                    return Err(self.err(at..self.pos, "an operator name is plain text"));
                }
                Node::Func { name, limits: star }
            }
            "mathrm" => {
                // A word set upright reads as one unit.
                let save = self.pos;
                if let Ok(t) = self.raw() {
                    if t.len() > 1 && t.chars().all(|c| c.is_ascii_alphabetic()) {
                        return Ok(Node::Text(t));
                    }
                }
                self.pos = save;
                self.with_variant(Variant::Upright)?
            }
            "mathbf" => self.with_variant(Variant::Bold)?,
            "boldsymbol" | "bm" => self.with_variant(Variant::BoldItalic)?,
            "mathit" => self.with_variant(Variant::Italic)?,
            "mathbb" => self.with_variant(Variant::Bb)?,
            "mathcal" | "mathscr" => self.with_variant(Variant::Cal)?,
            "mathfrak" => self.with_variant(Variant::Frak)?,
            "mathsf" => self.with_variant(Variant::Sans)?,
            "mathtt" => self.with_variant(Variant::Mono)?,
            "overline" | "underline" => Node::Line { over: cmd == "overline", body: Box::new(self.arg()?) },
            "overbrace" | "underbrace" => {
                Node::Brace { over: cmd == "overbrace", body: Box::new(self.arg()?), label: None }
            }
            "overset" | "stackrel" => {
                let over = Some(Box::new(self.arg()?));
                Node::Stack { base: Box::new(self.raw_arg()?), over, under: None }
            }
            "underset" => {
                let under = Some(Box::new(self.arg()?));
                Node::Stack { base: Box::new(self.raw_arg()?), over: None, under }
            }
            "xrightarrow" | "xleftarrow" | "xleftrightarrow" | "xRightarrow" | "xLeftarrow" | "xLeftrightarrow"
            | "xhookrightarrow" | "xhookleftarrow" | "xmapsto" => {
                let under = match self.option()? {
                    Some(r) => Some(Box::new(self.part(r, "the label under the arrow")?)).filter(|n| !is_empty(n)),
                    None => None,
                };
                let over = Some(Box::new(self.arg()?)).filter(|n| !is_empty(n));
                Node::Arrow { ch: symbols::symbol(&cmd[1..]).unwrap().0, over, under }
            }
            "mathrel" => classed(Class::Rel, self.arg()?),
            "mathbin" => classed(Class::Bin, self.arg()?),
            "mathop" => classed(Class::Op, self.arg()?),
            "mathord" => classed(Class::Ord, self.arg()?),
            "mathopen" => classed(Class::Open, self.arg()?),
            "mathclose" => classed(Class::Close, self.arg()?),
            "mathpunct" => classed(Class::Punct, self.arg()?),
            // Common in pasted macros. Both matter only outside math.
            "ensuremath" => self.raw_arg()?,
            "xspace" => Node::Row(vec![]),
            "inferrule" => self.inferrule()?,
            "substack" => {
                self.ws();
                if self.peek() != Some('{') {
                    return Err(self.err_here("expected `{`".into()));
                }
                self.bump();
                let mut rows = vec![];
                loop {
                    rows.push(vec![self.row(false)?]);
                    if self.peek_cmd() == Some("\\") {
                        self.take_cmd();
                    } else {
                        break;
                    }
                }
                if self.peek() != Some('}') {
                    return Err(self.err(at..self.pos, "this `{` is never closed"));
                }
                self.bump();
                Node::Matrix { rows, open: String::new(), close: String::new(), kind: MatrixKind::Gathered }
            }
            "boxed" => Node::Boxed(Box::new(self.arg()?)),
            "key" => {
                let name = self.raw()?;
                let ok = !name.is_empty()
                    && name.len() <= 40
                    && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
                if !ok {
                    return Err(self.err(at..self.pos, "a key is a short name made of letters, digits, - and _"));
                }
                Node::Key { name, body: Box::new(self.arg()?) }
            }
            "not" => {
                let n = self.atom()?;
                match n {
                    Node::Sym { text, class, upright } => {
                        let t = match text.as_str() {
                            t => match symbols::negated(t) {
                                Some(n) => n,
                                None => return Err(MathError {
                                    message: format!("there is no crossed-out form of `{t}`"),
                                    span: at..self.pos,
                                    help: Some("write \\neg and parentheses instead, as in \\neg(a \\mathrel{R} b)".into()),
                                }),
                            },
                        };
                        Node::Sym { text: t.into(), class, upright }
                    }
                    _ => return Err(self.err(at..self.pos, "`\\not` needs a relation after it")),
                }
            }
            "pmod" => {
                let a = self.arg()?;
                Node::Row(vec![
                    Node::Space(1.0),
                    Node::Sym { text: "(".into(), class: Class::Open, upright: true },
                    Node::Func { name: "mod".into(), limits: false },
                    a,
                    Node::Sym { text: ")".into(), class: Class::Close, upright: true },
                ])
            }
            "bmod" => Node::Text(" mod ".into()),
            "begin" => self.environment(at)?,
            "{" => Node::Sym { text: "{".into(), class: Class::Open, upright: true },
            "}" => Node::Sym { text: "}".into(), class: Class::Close, upright: true },
            "|" => Node::Sym { text: "‖".into(), class: Class::Ord, upright: true },
            "%" | "&" | "$" | "#" | "_" => Node::Sym { text: cmd.into(), class: Class::Ord, upright: true },
            other => {
                let names = symbols::SYMBOLS
                    .iter()
                    .map(|s| s.0)
                    .chain(symbols::FUNCS.iter().map(|f| f.0))
                    .chain(symbols::STRUCTURE.iter().copied());
                let help = match other {
                    "newcommand" | "renewcommand" | "providecommand" | "def" | "let" | "DeclareMathOperator" => {
                        Some("define commands in the front matter, under macros:".to_string())
                    }
                    "input" | "include" | "write" | "usepackage" => {
                        Some("Amatl typesets math and does not run TeX commands".to_string())
                    }
                    _ => suggest(other, names).map(|s| format!("did you mean \\{s}?")),
                };
                let mut message = format!("{UNSUPPORTED}\\{other}`");
                let mut help = help;
                if let Some((_, near)) = symbols::NO_GLYPH.iter().find(|g| g.0 == other) {
                    message += ": the math font has no such sign";
                    help = Some(match *near {
                        "" => "build it from other signs under macros: in the front matter".into(),
                        n => format!("the nearest sign is {n}"),
                    });
                }
                return Err(MathError {
                    message,
                    span: at..self.pos,
                    help,
                });
            }
        })
    }

    /// `\inferrule[label]{A \\ B}{C}`, from the mathpartir package.
    fn inferrule(&mut self) -> R<Node> {
        let star = self.s[self.pos..].starts_with('*');
        if star {
            self.bump();
        }
        let mut left = false;
        let label = match self.option()? {
            None => None,
            Some(mut r) => {
                if star {
                    let t = &self.s[r.clone()];
                    let Some(side) = ["left=", "right="].into_iter().find(|k| t.trim_start().starts_with(k)) else {
                        return Err(MathError {
                            message: "`\\inferrule*` takes left= or right=".into(),
                            span: r,
                            help: Some("for example \\inferrule*[left=Cut]{A \\\\ B}{C}".into()),
                        });
                    };
                    left = side == "left=";
                    r.start += t.len() - t.trim_start().len() + side.len();
                }
                // A plain name is text. Anything with a command is math.
                let t = self.s[r.clone()].trim();
                Some(Box::new(if t.contains(['\\', '_', '^', '{']) {
                    label_math(self.part(r, "the rule's label")?)
                } else {
                    Node::Text(t.to_string())
                }))
            }
        };
        self.ws();
        let open = self.pos;
        if self.peek() != Some('{') {
            return Err(self.err_here("expected the premises, as in `\\inferrule{A \\\\ B}{C}`".into()));
        }
        self.bump();
        let mut premises = vec![];
        let mut gap = None;
        loop {
            let n = self.row(false)?;
            let blank = is_empty(&n);
            if let (false, Some(span)) = (blank, gap.take()) {
                return Err(MathError {
                    message: "an empty premise".into(),
                    span,
                    help: Some("put one \\\\ between premises".into()),
                });
            }
            if !blank {
                premises.push(n);
            } else if self.peek_cmd() == Some("\\") {
                gap = Some(self.pos..self.pos + 2);
            }
            if self.peek_cmd() != Some("\\") {
                break;
            }
            self.take_cmd();
            if premises.len() > 100 {
                return Err(self.err(open..open + 1, "more than 100 premises"));
            }
        }
        match self.peek() {
            Some('}') => self.bump(),
            Some('&') => return Err(self.err_here("separate premises with `\\\\`, not `&`".into())),
            _ => return Err(self.err(open..open + 1, "this `{` is never closed")),
        };
        Ok(Node::Rule { premises, conclusion: Box::new(self.arg()?), label, left })
    }

    fn environment(&mut self, at: usize) -> R<Node> {
        let name = self.raw()?;
        let base = name.trim_end_matches('*').to_string();
        let (open, close, kind) = match base.as_str() {
            "matrix" | "smallmatrix" => ("", "", MatrixKind::Matrix),
            "pmatrix" => ("(", ")", MatrixKind::Matrix),
            "bmatrix" => ("[", "]", MatrixKind::Matrix),
            "Bmatrix" => ("{", "}", MatrixKind::Matrix),
            "vmatrix" => ("|", "|", MatrixKind::Matrix),
            "Vmatrix" => ("‖", "‖", MatrixKind::Matrix),
            "cases" => ("{", "", MatrixKind::Cases),
            "aligned" | "align" | "split" => ("", "", MatrixKind::Aligned),
            "gathered" | "gather" => ("", "", MatrixKind::Gathered),
            "array" => {
                self.raw()?;
                ("", "", MatrixKind::Matrix)
            }
            "tikzcd" => {
                return Err(MathError {
                    message: "a tikzcd diagram must be the whole formula".into(),
                    span: at..self.pos,
                    help: Some("give the diagram its own $$ ... $$".into()),
                })
            }
            _ => {
                return Err(MathError {
                    message: format!("unsupported math environment `{name}`"),
                    span: at..self.pos,
                    help: Some(
                        "supported: matrix, pmatrix, bmatrix, vmatrix, cases, aligned, split, gathered, array".into(),
                    ),
                })
            }
        };
        let mut rows = vec![vec![]];
        loop {
            let cell = self.row(false)?;
            rows.last_mut().unwrap().push(cell);
            self.ws();
            if self.peek() == Some('&') {
                self.bump();
                continue;
            }
            match self.peek_cmd() {
                Some("\\") => {
                    self.take_cmd();
                    self.skip_row_gap();
                    rows.push(vec![]);
                }
                Some("end") => {
                    self.take_cmd();
                    let end_at = self.pos;
                    let e = self.raw()?;
                    if e != name {
                        return Err(
                            self.err(end_at..self.pos, format!("`\\begin{{{name}}}` ends with `\\end{{{e}}}`"))
                        );
                    }
                    break;
                }
                _ => return Err(self.err(at..at + 6, format!("`\\begin{{{name}}}` is never ended"))),
            }
            if rows.len() > 200 {
                return Err(self.err(at..at + 6, "more than 200 rows"));
            }
        }
        if rows.len() > 1 && rows.last().is_some_and(|r| r.iter().all(is_empty)) {
            rows.pop();
        }
        Ok(Node::Matrix { rows, open: open.into(), close: close.into(), kind })
    }
}

/// Punctuation, operators and relations lose their spacing when they stand
/// alone in a group or an argument.
fn lone_is_ordinary(mut n: Node) -> Node {
    let lone = match &mut n {
        Node::Row(v) if v.len() == 1 => v.first_mut(),
        other => Some(other),
    };
    if let Some(Node::Sym { class, .. }) = lone {
        if matches!(class, Class::Punct | Class::Bin | Class::Rel) {
            *class = Class::Ord;
        }
    }
    n
}

/// A rule's label is a name such as →I, so its signs take no space.
fn label_math(mut n: Node) -> Node {
    if let Node::Row(v) = &mut n {
        for c in v {
            *c = lone_is_ordinary(std::mem::replace(c, Node::Space(0.0)));
        }
    }
    lone_is_ordinary(n)
}

/// `\mathrel{...}` and its family.
fn classed(class: Class, body: Node) -> Node {
    match body {
        Node::Sym { text, upright, .. } if !text.chars().any(char::is_alphabetic) => Node::Sym { text, class, upright },
        body => Node::Classed { class, body: Box::new(body) },
    }
}

/// Start of the message for a command the parser does not know.
const UNSUPPORTED: &str = "unsupported math command `";

/// The command an error calls unknown.
pub(super) fn unknown_command(e: &MathError) -> Option<&str> {
    e.message.strip_prefix(UNSUPPORTED)?.strip_prefix('\\')?.split('`').next()
}

/// True when the parser gives `\name` a meaning of its own.
pub(super) fn built_in(name: &str) -> bool {
    !matches!(parse(&format!("\\{name}")), Err(e) if unknown_command(&e).is_some())
}

/// The formula without space around it, except a space that a backslash
/// before it makes part of the formula.
fn trim(tex: &str) -> &str {
    let t = tex.trim_start();
    let end = t.trim_end().len();
    let slashes = t[..end].bytes().rev().take_while(|b| *b == b'\\').count();
    if slashes % 2 == 1 && end < t.len() {
        &t[..end + t[end..].chars().next().unwrap().len_utf8()]
    } else {
        &t[..end]
    }
}

fn is_empty(n: &Node) -> bool {
    matches!(n, Node::Row(v) if v.is_empty())
}


/// TeX's rule for signs: a binary operator with nothing to its left, or
/// after an opener, relation, punctuation, large operator or another binary
/// operator, is a sign and spaces as an ordinary symbol. A key's body
/// continues the row it sits in; groups, fractions and scripts start fresh.
fn unary(n: &mut Node, prev: &mut Option<Class>) {
    match n {
        Node::Row(v) => v.iter_mut().for_each(|c| atom(c, prev)),
        _ => atom(n, prev),
    }
}

fn atom(n: &mut Node, prev: &mut Option<Class>) {
    match n {
        Node::Sym { class, .. } => {
            if *class == Class::Bin && matches!(prev, None | Some(Class::Bin | Class::Rel | Class::Open | Class::Punct | Class::Op)) {
                *class = Class::Ord;
            }
            *prev = Some(*class);
        }
        Node::Big { class, .. } => *prev = Some(*class),
        Node::Space(_) => {}
        Node::Func { .. } => *prev = Some(Class::Op),
        Node::Key { body, .. } | Node::Display(_, body) => unary(body, prev),
        Node::Row(_) => {
            unary(n, &mut None);
            *prev = Some(Class::Ord);
        }
        Node::Fence { body, .. } => {
            unary(body, &mut None);
            *prev = Some(Class::Close);
        }
        Node::Matrix { rows, .. } => {
            rows.iter_mut().flatten().for_each(|c| unary(c, &mut None));
            *prev = Some(Class::Ord);
        }
        Node::Script { base, sub, sup, .. } => {
            let op = matches!(**base, Node::Func { .. } | Node::Sym { class: Class::Op, .. });
            unary(base, &mut None);
            for b in [sub, sup].into_iter().flatten() {
                unary(b, &mut None);
            }
            *prev = Some(if op { Class::Op } else { Class::Ord });
        }
        Node::Frac { num, den, .. } => {
            unary(num, &mut None);
            unary(den, &mut None);
            *prev = Some(Class::Ord);
        }
        Node::Root { index, body } => {
            if let Some(i) = index {
                unary(i, &mut None);
            }
            unary(body, &mut None);
            *prev = Some(Class::Ord);
        }
        Node::Accent { body, .. } | Node::Line { body, .. } | Node::Boxed(body) => {
            unary(body, &mut None);
            *prev = Some(Class::Ord);
        }
        Node::Brace { body, label, .. } => {
            unary(body, &mut None);
            if let Some(l) = label {
                unary(l, &mut None);
            }
            *prev = Some(Class::Ord);
        }
        Node::Stack { base, over, under } => {
            *prev = Some(match &mut **base {
                base @ Node::Sym { .. } => {
                    atom(base, prev);
                    prev.unwrap_or(Class::Ord)
                }
                base => {
                    unary(base, &mut None);
                    Class::Ord
                }
            });
            for b in [over, under].into_iter().flatten() {
                unary(b, &mut None);
            }
        }
        Node::Arrow { over, under, .. } => {
            for b in [over, under].into_iter().flatten() {
                unary(b, &mut None);
            }
            *prev = Some(Class::Rel);
        }
        Node::Classed { class, body } => {
            unary(body, &mut None);
            *prev = Some(*class);
        }
        Node::Rule { premises, conclusion, label, .. } => {
            for b in premises.iter_mut().chain([&mut **conclusion]).chain(label.iter_mut().map(|l| &mut **l)) {
                unary(b, &mut None);
            }
            *prev = Some(Class::Ord);
        }
        Node::Num(_) | Node::Text(_) | Node::Cd(_) => *prev = Some(Class::Ord),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_bayes() {
        let m = parse(r"p(\theta \mid y) = \frac{p(y \mid \theta)p(\theta)}{p(y)}").unwrap();
        assert_eq!(m.plain(), "p(θ ∣ y) = (p(y ∣ θ)p(θ))/(p(y))");
    }

    #[test]
    fn signs_are_unary_and_operators_inside_keys_are_not() {
        let classes = |tex: &str| {
            let mut v = vec![];
            fn walk(n: &Node, v: &mut Vec<Class>) {
                if let Node::Sym { text, class, .. } = n {
                    if text == "−" {
                        v.push(*class);
                    }
                }
                n.children().into_iter().for_each(|c| walk(c, v));
            }
            walk(&parse(tex).unwrap().node, &mut v);
            v
        };
        assert_eq!(classes("-x"), vec![Class::Ord]);
        assert_eq!(classes("(-6)"), vec![Class::Ord]);
        assert_eq!(classes("a = -b"), vec![Class::Ord]);
        assert_eq!(classes("a - b"), vec![Class::Bin]);
        assert_eq!(classes(r"w_{t+1} \key{k}{- 3}"), vec![Class::Bin]);
        assert_eq!(classes(r"\sin -x"), vec![Class::Ord]);
    }

    #[test]
    fn braced_comma_is_ordinary() {
        let m = parse(r"100{,}000").unwrap();
        assert_eq!(m.plain(), "100,000");
        assert_eq!(parse(r"a, b").unwrap().plain(), "a, b");
    }

    #[test]
    fn unsupported_commands_are_errors() {
        let e = parse(r"\aplha + 1").unwrap_err();
        assert_eq!(e.help.as_deref(), Some("did you mean \\alpha?"));
        assert!(parse(r"\newcommand{\x}{1}").is_err());
        assert!(parse(r"\input{/etc/passwd}").is_err());
    }

    #[test]
    fn unbalanced_input_is_an_error_not_a_panic() {
        for t in ["{", "}", r"\left(", r"\right)", r"\frac", r"\begin{cases}", "x^", "a_b_c", "\\", r"\sqrt[", "$", r"\text{"] {
            assert!(parse(t).is_err(), "{t}");
        }
    }

    #[test]
    fn symbols_have_names_once_and_classes_that_space_them() {
        let mut names: Vec<_> = symbols::SYMBOLS.iter().map(|s| s.0).collect();
        names.sort();
        assert!(names.windows(2).all(|w| w[0] != w[1]));
        for (tex, want) in [
            (r"\Box p \to \Diamond p", "□p → ◇p"),
            (r"p \Vdash q \nleq r \sqsubseteq s", "p ⊩ q ≰ r ⊑ s"),
            (r"A \twoheadrightarrow B \rightrightarrows C", "A ↠ B ⇉ C"),
            (r"a \not\vdash b \not\sqsubseteq c \not= d \not\to e", "a ⊬ b ⋢ c ≠ d ↛ e"),
            (r"f \mathrel{R} g, A \xrightarrow[g]{f} B", "f R g, A →^f_g B"),
        ] {
            assert_eq!(parse(tex).unwrap().plain(), want, "{tex}");
        }
        let e = parse(r"a \nleqslant b").unwrap_err();
        assert!(e.message.contains("no such sign") && e.help.unwrap().contains("\\nleq"));
        assert!(parse(r"a \not\heartsuit b").unwrap_err().message.contains("no crossed-out form"));
        assert!(parse(r"\newcommand{\x}{1}").unwrap_err().help.unwrap().contains("macros:"));
    }

    #[test]
    fn rules_nest_and_take_labels() {
        let m = parse(r"\inferrule[\to I]{\inferrule*[left=Cut]{A \\ B}{C} \\ D}{E}").unwrap();
        let Node::Rule { premises, label, left: false, .. } = &m.node else { panic!("{m:?}") };
        assert_eq!(premises.len(), 2);
        assert!(matches!(&premises[0], Node::Rule { left: true, label: Some(l), .. } if **l == Node::Text("Cut".into())));
        assert!(matches!(&**label.as_ref().unwrap(), Node::Row(v) if matches!(v[0], Node::Sym { class: Class::Ord, .. })));
        assert_eq!(m.plain(), "((A; B)/C [Cut]; D)/E [→I]");
        assert!(matches!(parse(r"\inferrule{ }{A}").unwrap().node, Node::Rule { premises, .. } if premises.is_empty()));
        for (t, want) in [
            (r"\inferrule{A \\ \\ B}{C}", "empty premise"),
            (r"\inferrule{A & B}{C}", "separate premises"),
            (r"\inferrule{A}", "expected something"),
            (r"\inferrule A B", "expected the premises"),
            (r"\inferrule*[lab=x]{A}{B}", "left= or right="),
            (r"\inferrule[x{A}{B}", "never closed"),
        ] {
            let e = parse(t).unwrap_err();
            assert!(e.message.contains(want), "{t}: {e:?}");
        }
        assert!(parse(&r"\inferrule{".repeat(3000)).is_err());
    }

    #[test]
    fn deep_nesting_is_bounded() {
        assert!(parse(&"{".repeat(5000)).is_err());
        assert!(parse(&r"\frac{".repeat(2000)).is_err());
        assert!(parse(&r"\hat".repeat(2000)).is_err());
        assert!(parse(&r"\sqrt".repeat(2000)).is_err());
    }

    #[test]
    fn thousands_and_lists() {
        assert_eq!(parse("1,000").unwrap().node, Node::Num("1,000".into()));
        assert!(matches!(parse("f(1,2)").unwrap().node, Node::Row(v) if v.len() == 6));
    }

    #[test]
    fn braces_take_labels() {
        assert!(matches!(parse(r"\underbrace{x}_{\text{prior}}").unwrap().node, Node::Brace { label: Some(_), .. }));
    }
}
