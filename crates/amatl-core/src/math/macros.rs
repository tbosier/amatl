//! The author's own math commands. Definitions come from `macros:` in the
//! front matter. A formula is expanded before it is parsed, token by token,
//! so a macro works wherever math does. Every token remembers the place in
//! the document it came from, so an error points there.
//!
//! Nothing here runs code: a macro is replaced by its text, and both the
//! work and the size of the result are bounded.

use super::parse::{built_in, parse, unknown_command, MathError, MAX_LEN};
use super::{Math, Node};
use crate::diag::{suggest, Span};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// Bytes of macro text that one formula, and one document, may put through
/// expansion.
const FORMULA_WORK: usize = 256 * 1024;
const DOCUMENT_WORK: usize = 4 * 1024 * 1024;

/// Commands that the structure of a formula hangs on.
const FIXED: &[&str] = &["begin", "end", "left", "right", "middle"];

#[derive(Debug, Clone, PartialEq)]
enum Piece {
    Tok(String),
    Arg(usize),
}

#[derive(Debug, Clone)]
struct Macro {
    args: usize,
    /// Value of a first argument in square brackets, when it is left out.
    default: Option<Vec<Piece>>,
    body: Vec<Piece>,
}

#[derive(Debug, Clone, Default)]
pub struct Macros {
    map: BTreeMap<String, Macro>,
    /// Names whose definition was an error, so their uses stay quiet.
    broken: BTreeSet<String>,
    /// No definition could be read, so any unknown name may be one of them.
    unread: bool,
    spent: Cell<usize>,
}

/// A problem with a definition, with its place in the source file.
#[derive(Debug)]
pub struct Problem {
    pub message: String,
    pub span: Span,
    pub help: Option<String>,
}

fn problem(message: impl Into<String>, span: Span, help: &str) -> Problem {
    Problem { message: message.into(), span, help: (!help.is_empty()).then(|| help.to_string()) }
}

/// Parse a formula that may use the author's macros.
pub fn parse_with(tex: &str, macros: &Macros) -> Result<Math, MathError> {
    if tex.len() > MAX_LEN || macros.map.is_empty() && macros.broken.is_empty() && !macros.unread {
        return parse(tex);
    }
    let toks: Vec<_> = lex(tex).collect();
    let uses = |names: &dyn Fn(&str) -> bool| toks.iter().any(|(_, t)| t.strip_prefix('\\').is_some_and(names));
    // The definition has its own error, and the build stops there.
    let quiet = || Ok(Math { tex: tex.trim().to_string(), node: Node::Text(tex.trim().to_string()) });
    if uses(&|n| macros.broken.contains(n)) {
        return quiet();
    }
    let r = if uses(&|n| macros.map.contains_key(n)) {
        let x = macros.expand(toks)?;
        parse(&x.text).map_err(|e| x.locate(e))
    } else {
        parse(tex)
    };
    if macros.unread && matches!(&r, Err(e) if unknown_command(e).is_some()) {
        return quiet();
    }
    r.map_err(|mut e| {
        let near = unknown_command(&e).and_then(|c| suggest(c, macros.map.keys().map(String::as_str)));
        if let Some(n) = near {
            e.help = Some(format!("did you mean \\{n}, from macros: in the front matter?"));
        }
        e
    })
}

/// Splits into control sequences, runs of space and single characters.
/// Comments are dropped, and so is the space after a command word, as in
/// TeX. Inside `\text{...}` a `%` is just a percent sign.
struct Lex<'a> {
    s: &'a str,
    at: usize,
    /// Brace depth inside a \text group; None outside.
    text: Option<usize>,
}

impl<'a> Iterator for Lex<'a> {
    type Item = (usize, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        while self.text.is_none() && self.s[self.at..].starts_with('%') {
            self.at += self.s[self.at..].find('\n').map_or(self.s.len() - self.at, |i| i + 1);
        }
        let at = self.at;
        let rest = &self.s[at..];
        let c = rest.chars().next()?;
        let mut n = c.len_utf8();
        if c == '\\' {
            let word = rest[1..].find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len() - 1);
            n += if word > 0 { word } else { rest[1..].chars().next().map_or(0, char::len_utf8) };
            self.at += n;
            if word > 0 {
                let after = self.s[self.at..].trim_start();
                self.at = self.s.len() - after.len();
                if self.text.is_none() && TEXT.contains(&&rest[1..n]) && after.starts_with('{') {
                    self.text = Some(0);
                }
            }
            return Some((at, &rest[..n]));
        }
        if c.is_whitespace() {
            n = rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len());
        }
        match (c, &mut self.text) {
            ('{', Some(d)) => *d += 1,
            ('}', Some(d)) => {
                *d = d.saturating_sub(1);
                if *d == 0 {
                    self.text = None;
                }
            }
            _ => {}
        }
        self.at += n;
        Some((at, &rest[..n]))
    }
}

fn lex(s: &str) -> Lex<'_> {
    Lex { s, at: 0, text: None }
}

pub(super) const TEXT: &[&str] = &["text", "textrm", "textbf", "textit", "mbox"];

/// How many arguments a built-in command takes. A macro that stands where
/// one is expected is put in braces, so `\frac\N 2` and `x_\N` work.
fn arity(cmd: &str) -> usize {
    match cmd {
        "frac" | "dfrac" | "tfrac" | "binom" | "overset" | "underset" | "stackrel" | "inferrule" | "key" => 2,
        "sqrt" | "hat" | "widehat" | "tilde" | "widetilde" | "bar" | "vec" | "dot" | "ddot" | "breve" | "check" | "acute"
        | "grave" | "overline" | "underline" | "overbrace" | "underbrace" | "boxed" | "text" | "textrm" | "textbf"
        | "textit" | "mbox" | "operatorname" | "pmod" | "boldsymbol" | "bm" | "ensuremath" | "substack" => 1,
        c if c.starts_with("math") || takes_option(c) => 1,
        _ => 0,
    }
}

/// True when the text so far has opened a diagram and not closed it.
/// A label in quotes is ordinary math, where the macro is the author's.
fn in_diagram(text: &str) -> bool {
    let Some(open) = text.rfind(super::cd::BEGIN) else { return false };
    if text.rfind(super::cd::END).is_some_and(|end| end > open) {
        return false;
    }
    // Only a quote outside braces opens or closes a label, as in the
    // diagram reader: the one in \text{12"} is an inch mark.
    let b = text[open..].as_bytes();
    let (mut depth, mut quotes) = (0usize, 0usize);
    for i in 0..b.len() {
        let escaped = i > 0 && b[i - 1] == b'\\';
        match b[i] {
            b'{' if !escaped => depth += 1,
            b'}' if !escaped => depth = depth.saturating_sub(1),
            b'"' if !escaped && depth == 0 => quotes += 1,
            _ => {}
        }
    }
    quotes % 2 == 0
}

fn takes_option(cmd: &str) -> bool {
    cmd == "sqrt" || cmd == "inferrule" || cmd.starts_with('x') && cmd.ends_with("arrow") || cmd == "xmapsto"
}

/// One token on its way to the parser.
#[derive(Debug, Clone, Copy)]
struct Tok<'a> {
    text: &'a str,
    /// Where it was written, or where the macro that made it was used.
    at: (usize, usize),
    /// The macro used in the document, and the one whose text this is.
    via: Option<(&'a str, &'a str)>,
}

impl<'a> Tok<'a> {
    fn name(&self) -> Option<&'a str> {
        self.text.strip_prefix('\\').filter(|n| n.starts_with(|c: char| c.is_ascii_alphabetic()))
    }
    fn blank(&self) -> bool {
        self.text.starts_with(char::is_whitespace)
    }
    fn note(&self) -> String {
        match self.via {
            None => String::new(),
            Some((outer, inner)) if outer == inner => format!(", from the macro `\\{outer}`"),
            Some((outer, inner)) => format!(", from the macro `\\{inner}`, which `\\{outer}` uses"),
        }
    }
    fn err(&self, message: String, help: Option<String>) -> MathError {
        MathError { message: message + &self.note(), span: self.at.0..self.at.1, help }
    }
}

struct Expanded<'a> {
    text: String,
    /// Where each token starts in `text`.
    map: Vec<(usize, Tok<'a>)>,
}

impl Expanded<'_> {
    /// Move an error in the expanded text to its place in the document.
    fn locate(&self, mut e: MathError) -> MathError {
        let index = |at: usize| self.map.partition_point(|m| m.0 <= at).saturating_sub(1);
        let mut i = index(e.span.start);
        let Some((_, mut first)) = self.map.get(i).copied() else { return e };
        // When something is missing, the parser stops at the token after the
        // gap. If a macro ends just before, the gap is in the macro.
        let ended = e.span.start >= self.text.len();
        let missing = e.message.starts_with("expected") || e.message.contains("ends too early");
        if missing && (ended || first.via.is_none()) && matches!(self.text.as_bytes().get(e.span.start), None | Some(b'}' | b'&')) {
            let before = if ended { i + 1 } else { i };
            if let Some(m) = self.map[..before].iter().rposition(|m| !m.1.blank()).filter(|m| self.map[*m].1.via.is_some()) {
                first = self.map[m].1;
                i = usize::MAX;
            }
        }
        let last = if i == usize::MAX { first } else { self.map[index(e.span.end.saturating_sub(1)).max(i)].1 };
        e.span = if ended && first.via.is_none() { first.at.1..first.at.1 + 1 } else { first.at.0..last.at.1.max(first.at.1) };
        e.message += &first.note();
        e
    }
}

impl Macros {
    /// For a document whose `macros:` could not be read at all.
    pub fn unread() -> Macros {
        Macros { unread: true, ..Default::default() }
    }

    fn expand<'a>(&'a self, toks: Vec<(usize, &'a str)>) -> Result<Expanded<'a>, MathError> {
        // What is still to be read, last token first.
        let mut input: Vec<Tok> =
            toks.into_iter().rev().map(|(i, t)| Tok { text: t, at: (i, i + t.len()), via: None }).collect();
        let mut out = Out::default();
        let mut work = 0;
        while let Some(t) = input.pop() {
            // Inside a diagram its arrow commands keep their meaning, as in
            // LaTeX, where tikzcd defines them for the diagram only.
            let arrow = t.name().is_some_and(|n| super::cd::arrow_command(n).is_some()) && in_diagram(&out.text);
            let Some((name, m)) = t.name().filter(|_| !arrow).and_then(|n| self.map.get_key_value(n)) else {
                out.push(t);
                if out.text.len() > MAX_LEN {
                    return Err(t.err("the macros expand this formula past 16 KB".into(), None));
                }
                continue;
            };
            let mut args: Vec<Vec<Tok>> = vec![];
            let via = Some((t.via.map_or(name.as_str(), |v| v.0), name.as_str()));
            let own = |p: &'a Piece| match p {
                Piece::Tok(text) => Some(Tok { text, at: t.at, via }),
                Piece::Arg(_) => None,
            };
            if let Some(d) = &m.default {
                args.push(match option(&mut input) {
                    Ok(Some(a)) => a,
                    Ok(None) => d.iter().filter_map(own).collect(),
                    Err(open) => return Err(open.err("this `[` is never closed".into(), None)),
                });
            }
            while args.len() < m.args {
                let got = args.len();
                args.push(argument(&mut input).map_err(|e| {
                    let n = m.args;
                    let s = if n == 1 { "" } else { "s" };
                    match e {
                        Some(open) => open.err("this `{` is never closed".into(), None),
                        None => t.err(
                            format!("`\\{name}` takes {n} argument{s}, and only {got} came after it"),
                            Some(format!("write \\{name}{}", "{...}".repeat(n))),
                        ),
                    }
                })?);
            }
            // Count before copying, so a short formula cannot ask for a lot.
            let size = |v: &[Tok]| v.iter().map(|t| t.text.len()).sum::<usize>();
            let sizes: Vec<usize> = args.iter().map(|a| size(a)).collect();
            let cost: usize = 1 + m.body.iter().map(|p| match p {
                Piece::Tok(t) => t.len(),
                Piece::Arg(n) => sizes[*n].max(1),
            }).sum::<usize>() + sizes.iter().sum::<usize>();
            work += cost;
            let spent = self.spent.get().saturating_add(cost);
            self.spent.set(spent);
            if work > FORMULA_WORK {
                let help = format!("check whether an argument hands `\\{name}` back to itself");
                return Err(t.err(format!("`\\{name}` never finishes expanding, or expands too far"), Some(help)));
            }
            if spent > DOCUMENT_WORK {
                return Err(t.err("the macros in this document expand past 4 MB".into(), None));
            }
            let unit = out.wants_one();
            if unit {
                input.push(Tok { text: "}", at: t.at, via });
            }
            for p in m.body.iter().rev() {
                match p {
                    Piece::Arg(n) => input.extend(args[*n].iter().rev()),
                    p => input.extend(own(p)),
                }
            }
            if unit {
                input.push(Tok { text: "{", at: t.at, via });
            }
        }
        Ok(Expanded { text: out.text, map: out.map })
    }

    fn add(&mut self, name: &str, args: usize, default: Option<&str>, body: &str) -> Result<(), String> {
        let m = pieces(body, args).and_then(|body| {
            let default = default.map(|d| pieces(d, 0)).transpose()?;
            Ok(Macro { args, default, body })
        });
        match m {
            Ok(m) => {
                self.map.insert(name.to_string(), m);
                Ok(())
            }
            Err(e) => {
                self.broken.insert(name.to_string());
                Err(e)
            }
        }
    }

    /// Take out macros that reach themselves, and report each once.
    fn drop_loops(&mut self, at: &BTreeMap<String, Span>, problems: &mut Vec<Problem>) {
        let calls = |m: &Macro| -> Vec<String> {
            let d = m.default.iter().flatten();
            m.body.iter().chain(d).filter_map(|p| match p {
                Piece::Tok(t) => t.strip_prefix('\\').filter(|n| self.map.contains_key(*n)).map(str::to_string),
                Piece::Arg(_) => None,
            }).collect()
        };
        let graph: BTreeMap<&String, Vec<String>> = self.map.iter().map(|(k, m)| (k, calls(m))).collect();
        // Take away macros whose calls are all taken away, until only loops,
        // and what leads to them, remain.
        let mut left: BTreeSet<String> = self.map.keys().cloned().collect();
        let mut waits: BTreeMap<&String, usize> = graph.iter().map(|(k, c)| (*k, c.len())).collect();
        let mut callers: BTreeMap<&String, Vec<&String>> = BTreeMap::new();
        graph.iter().for_each(|(k, calls)| calls.iter().for_each(|c| callers.entry(c).or_default().push(k)));
        let mut done: Vec<&String> = waits.iter().filter(|w| *w.1 == 0).map(|w| *w.0).collect();
        while let Some(n) = done.pop() {
            left.remove(n);
            for c in callers.get(n).into_iter().flatten() {
                let w = waits.get_mut(c).unwrap();
                *w -= 1;
                if *w == 0 {
                    done.push(c);
                }
            }
        }
        let mut seen = BTreeSet::new();
        for start in &left {
            // Follow the first call that stays in the rest. It must repeat.
            let mut path: Vec<&String> = vec![];
            let mut n = start;
            while !seen.contains(n) {
                seen.insert(n);
                path.push(n);
                n = graph[n].iter().find(|c| left.contains(*c)).unwrap();
            }
            let Some(i) = path.iter().position(|p| *p == n) else { continue };
            let names: Vec<String> = path[i..].iter().chain([&n]).map(|p| format!("`\\{p}`")).collect();
            let message = if names.len() == 2 {
                format!("the macro {} uses itself", names[0])
            } else {
                format!("these macros use each other without end: {}", names.join(" uses "))
            };
            let span = at.get(n).cloned().unwrap_or(0..1);
            problems.push(problem(message, span, "a macro cannot contain itself; give the new command its own name"));
        }
        for n in left {
            self.map.remove(&n);
            self.broken.insert(n);
        }
    }
}

/// The expanded text, and what the parser will expect next in it.
#[derive(Default)]
struct Out<'a> {
    text: String,
    map: Vec<(usize, Tok<'a>)>,
    /// Arguments still due to the command before this point.
    need: usize,
    /// True right after a command that may take `[...]`.
    option: bool,
    /// Open groups: the closing sign, and `need` outside the group.
    open: Vec<(char, usize)>,
    /// The last token was a command word, which a letter would run into.
    word: bool,
}

impl<'a> Out<'a> {
    fn wants_one(&self) -> bool {
        self.need > 0
    }
    fn push(&mut self, t: Tok<'a>) {
        if self.word && t.text.starts_with(|c: char| c.is_ascii_alphabetic()) {
            self.text.push(' ');
        }
        self.map.push((self.text.len(), t));
        self.text += t.text;
        self.word = t.name().is_some();
        if t.blank() {
            return;
        }
        let option = std::mem::take(&mut self.option);
        match t.text {
            "[" if option => {
                self.open.push((']', self.need));
                self.need = 0;
            }
            "*" if option => self.option = true,
            "{" => {
                self.open.push(('}', self.need.saturating_sub(1)));
                self.need = 0;
            }
            "}" | "]" if self.open.last().is_some_and(|o| t.text.starts_with(o.0)) => self.need = self.open.pop().unwrap().1,
            "_" | "^" => self.need = 1,
            _ => {
                self.need = self.need.saturating_sub(1);
                if let Some(n) = t.name() {
                    self.need += arity(n);
                    self.option = takes_option(n) || n == "operatorname";
                }
            }
        }
    }
}

/// The next argument: a group without its braces, or one token. An error
/// holds the brace that is never closed, or nothing when there is no argument.
fn argument<'a>(input: &mut Vec<Tok<'a>>) -> Result<Vec<Tok<'a>>, Option<Tok<'a>>> {
    while input.last().is_some_and(Tok::blank) {
        input.pop();
    }
    if input.last().is_none_or(|t| matches!(t.text, "}" | "&")) {
        return Err(None);
    }
    let t = input.pop().unwrap();
    if t.text != "{" {
        return Ok(vec![t]);
    }
    until(input, "}").ok_or(Some(t))
}

/// `[...]`, if it comes next.
fn option<'a>(input: &mut Vec<Tok<'a>>) -> Result<Option<Vec<Tok<'a>>>, Tok<'a>> {
    match input.iter().rposition(|t| !t.blank()) {
        Some(i) if input[i].text == "[" => {
            let open = input[i];
            input.truncate(i);
            until(input, "]").map(Some).ok_or(open)
        }
        _ => Ok(None),
    }
}

fn until<'a>(input: &mut Vec<Tok<'a>>, close: &str) -> Option<Vec<Tok<'a>>> {
    let mut v = vec![];
    let mut level = 0;
    while let Some(t) = input.pop() {
        match t.text {
            x if x == close && level == 0 => return Some(v),
            "{" => level += 1,
            "}" if level == 0 => return None,
            "}" => level -= 1,
            _ => {}
        }
        v.push(t);
    }
    None
}

/// Read a macro's text: balanced braces, and arguments up to `args`.
fn pieces(body: &str, args: usize) -> Result<Vec<Piece>, String> {
    let mut out = vec![];
    let mut level = 0usize;
    let mut toks = lex(body.trim());
    while let Some((_, t)) = toks.next() {
        match t {
            "#" => {
                let n = toks.next().and_then(|(_, d)| d.parse::<usize>().ok()).filter(|n| (1..=9).contains(n));
                match n {
                    Some(n) if n <= args => out.push(Piece::Arg(n - 1)),
                    Some(n) if args == 0 => return Err(format!("it uses #{n} but takes no arguments")),
                    Some(n) => return Err(format!("it uses #{n} but takes only {args}")),
                    None => return Err("`#` needs a digit from 1 to 9 after it; for the sign itself write \\#".into()),
                }
                continue;
            }
            "{" => level += 1,
            "}" => level = level.checked_sub(1).ok_or("it has a `}` without a `{`")?,
            "\\" => return Err("it ends with a lone backslash".into()),
            _ => {}
        }
        out.push(Piece::Tok(t.to_string()));
    }
    if level > 0 {
        return Err("it has a `{` that is never closed".into());
    }
    Ok(out)
}

/// The highest argument a macro's text uses, when the text says so itself.
fn count_args(body: &str) -> Result<usize, String> {
    let toks: Vec<_> = lex(body).collect();
    let used: BTreeSet<usize> =
        toks.windows(2).filter(|w| w[0].1 == "#").filter_map(|w| w[1].1.parse().ok()).filter(|n| *n > 0).collect();
    // The highest one says how many, as the reference says. A lower one may
    // go unused, as in TeX, where \newcommand{\second}[2]{#2} is fine.
    Ok(used.last().copied().unwrap_or(0))
}

pub const QUOTE: &str = "put the definition in single quotes, where YAML leaves backslashes, braces and # alone:  \\set: '\\{ #1 \\}'";

/// Read `macros:` written as a list of `\name: text`. `entries` are the pairs
/// YAML found (the text is None when it was not text). `region` is the range
/// of `source` that holds them.
pub fn from_map(entries: &[(String, Option<String>)], source: &str, region: Range<usize>) -> (Macros, Vec<Problem>) {
    let mut m = Macros::default();
    let mut problems = vec![];
    let mut at = BTreeMap::new();
    let lines = entry_lines(source, region.clone());
    for (i, (key, value)) in entries.iter().enumerate() {
        // A key with an escape in it does not match its line; go by order.
        let found = lines.iter().find(|l| l.key(source) == key.as_str()).or(lines.get(i).filter(|_| lines.len() == entries.len()));
        let span = found.map_or(region.start..region.start + 1, |l| l.span.clone());
        let raw = found.map_or("", |l| &source[l.value.clone()]);
        let name = key.strip_prefix('\\').unwrap_or("");
        let mut bad = |message: String, help: &str| problems.push(problem(message, span.clone(), help));
        let raw_name = found.map_or("", |l| source[l.name.clone()].trim());
        if raw_escape(raw) || raw_escape(raw_name) {
            let raw_name = raw_name.trim_matches(['"', '\'']);
            m.broken.insert(raw_name.trim_start_matches('\\').to_string());
            bad(format!("YAML reads a backslash in double quotes as an escape, so `{raw_name}` would lose part of its text"), QUOTE);
            continue;
        }
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphabetic()) {
            let letters: String = key.trim_start_matches('\\').chars().take_while(char::is_ascii_alphabetic).collect();
            m.broken.insert(letters.clone());
            if !key.starts_with('\\') && letters == *key {
                bad(format!("macro names start with a backslash, and `{key}` does not"), &format!("write \\{key}:"));
            } else {
                bad(
                    format!("`{key}` is not a macro name: use a backslash and letters"),
                    "leave out arguments here; #1 to #9 in the text say how many there are",
                );
            }
            continue;
        }
        at.insert(name.to_string(), span.clone());
        // `|#1|` is a YAML text block with a comment, and no text.
        if raw.starts_with(['|', '>']) && !raw.lines().next().unwrap_or("")[1..].trim_matches(|c: char| c.is_ascii_digit() || "+- ".contains(c)).is_empty() {
            m.broken.insert(name.to_string());
            bad(format!("YAML reads a `{}` at the start as a sign of its own, so `\\{name}` would lose its text", &raw[..1]), QUOTE);
            continue;
        }
        // ` #` starts a YAML comment, which would cut the text short.
        if !raw.starts_with(['"', '\'', '|', '>']) && comment_argument(raw) {
            m.broken.insert(name.to_string());
            bad(format!("YAML reads ` #` as the start of a comment, so `\\{name}` would lose its arguments"), QUOTE);
            continue;
        }
        let Some(body) = value else {
            m.broken.insert(name.to_string());
            bad(format!("the definition of `\\{name}` is not plain text to YAML"), QUOTE);
            continue;
        };
        if let Some(c) = doubled_backslash(body) {
            m.broken.insert(name.to_string());
            bad(
                format!("`\\\\{c}` is a line break and then the letters {c}"),
                &format!("outside double quotes one backslash is enough: \\{c}"),
            );
            continue;
        }
        if built_in(name) {
            let help = if FIXED.contains(&name) {
                "give your command another name".to_string()
            } else {
                format!("give your command another name, or write  macros: |  and under it  \\renewcommand{{\\{name}}}{{...}}")
            };
            bad(format!("`\\{name}` is already a command"), &help);
            continue;
        }
        if let Err(e) = count_args(body).and_then(|n| m.add(name, n, None, body)) {
            m.broken.insert(name.to_string());
            bad(format!("the macro `\\{name}` does not work: {e}"), "");
        }
    }
    m.drop_loops(&at, &mut problems);
    (m, problems)
}

struct Entry {
    span: Span,
    name: Span,
    value: Span,
}

impl Entry {
    fn key<'a>(&self, source: &'a str) -> &'a str {
        source[self.name.clone()].trim().trim_matches(['"', '\''])
    }
}

/// The `name: value` pairs in a block of YAML, found by their indent.
fn entry_lines(source: &str, region: Range<usize>) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    let mut indent = None;
    let mut pos = region.start;
    for line in source[region].split_inclusive('\n') {
        let start = pos;
        pos += line.len();
        let body = line.trim();
        if body.is_empty() || body.starts_with('#') {
            continue;
        }
        let lead = line.len() - line.trim_start().len();
        let end = start + line.trim_end().len();
        if *indent.get_or_insert(lead) == lead {
            if let Some(c) = line.find(':') {
                let after = start + c + 1;
                let value = after + source[after..end].len() - source[after..end].trim_start().len();
                out.push(Entry { span: start + lead..end, name: start + lead..start + c, value: value..end });
                continue;
            }
        }
        if let Some(e) = out.last_mut() {
            e.value.end = end;
        }
    }
    out
}

/// True when a double-quoted YAML value holds an escape other than `\\` and
/// `\"`: `"\theta"` is a tab and the letters heta.
fn raw_escape(raw: &str) -> bool {
    let Some(q) = raw.strip_prefix('"') else { return false };
    let mut it = q.chars();
    while let Some(c) = it.next() {
        match c {
            '"' => return false,
            '\\' if !matches!(it.next(), Some('\\' | '"')) => return true,
            _ => {}
        }
    }
    false
}

/// ` #1`: an argument that YAML takes for a comment.
fn comment_argument(raw: &str) -> bool {
    let b = raw.as_bytes();
    (0..b.len()).any(|i| {
        b[i] == b'#' && (i == 0 || b[i - 1].is_ascii_whitespace()) && b.get(i + 1).is_some_and(|d| (b'1'..=b'9').contains(d))
    })
}

/// `\\name`, where name is a command: backslashes doubled without need.
fn doubled_backslash(body: &str) -> Option<String> {
    lex(body).filter(|t| t.1 == "\\\\").find_map(|(i, _)| {
        let w: String = body[i + 2..].chars().take_while(char::is_ascii_alphabetic).collect();
        (w.len() > 1 && built_in(&w)).then_some(w)
    })
}

/// Read `macros: |` followed by LaTeX definitions, as in a preamble.
pub fn from_preamble(source: &str, region: Range<usize>) -> (Macros, Vec<Problem>) {
    let mut m = Macros::default();
    let mut problems = vec![];
    let mut at: BTreeMap<String, Span> = BTreeMap::new();
    let mut p = Lines { s: &source[..region.end], pos: region.start };
    while p.skip() {
        let start = p.pos;
        let r = p.definition(&mut m, &mut at);
        if let Err((message, help)) = r {
            let end = source[start..region.end].find('\n').map_or(region.end, |i| start + i);
            let end = start + source[start..end].trim_end().len();
            problems.push(problem(message, start..end, &help));
            // Go on with the next line that starts a command.
            p.pos = p.pos.max(end);
            while p.skip() && p.peek() != Some('\\') {
                p.line();
            }
        }
    }
    m.drop_loops(&at, &mut problems);
    (m, problems)
}

struct Lines<'a> {
    s: &'a str,
    pos: usize,
}

type Def<T> = Result<T, (String, String)>;

impl<'a> Lines<'a> {
    fn peek(&self) -> Option<char> {
        self.s[self.pos..].chars().next()
    }
    fn line(&mut self) {
        self.pos = self.s[self.pos..].find('\n').map_or(self.s.len(), |i| self.pos + i + 1);
    }
    /// Skip space and comments. False at the end.
    fn skip(&mut self) -> bool {
        loop {
            let rest = &self.s[self.pos..];
            self.pos += rest.len() - rest.trim_start().len();
            match self.peek() {
                Some('%') => self.line(),
                c => return c.is_some(),
            }
        }
    }
    fn command(&mut self) -> Option<&'a str> {
        let rest = self.s[self.pos..].strip_prefix('\\')?;
        let n = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        self.pos += 1 + n;
        (n > 0).then(|| &rest[..n])
    }
    /// The text between `open` and its partner, if `open` comes next.
    fn group(&mut self, open: char, close: char) -> Option<&'a str> {
        self.skip();
        if self.peek() != Some(open) {
            return None;
        }
        let rest = &self.s[self.pos + 1..];
        let mut level = 0usize;
        for (i, t) in lex(rest) {
            if t.starts_with(close) && level == 0 {
                self.pos += 1 + i + 1;
                return Some(&rest[..i]);
            }
            match t {
                "{" => level += 1,
                "}" => level = level.checked_sub(1)?,
                _ => {}
            }
        }
        None
    }

    fn definition(&mut self, m: &mut Macros, at: &mut BTreeMap<String, Span>) -> Def<()> {
        const FORMS: &str = "use \\newcommand{\\name}[1]{...}, \\renewcommand or \\DeclareMathOperator{\\name}{text}";
        let start = self.pos;
        let Some(how) = self.command() else {
            return Err(("this line does not define a macro".into(), FORMS.into()));
        };
        if !matches!(how, "newcommand" | "renewcommand" | "providecommand" | "def" | "DeclareMathOperator") {
            return Err((format!("`\\{how}` is not supported under macros:"), FORMS.into()));
        }
        let star = self.s[self.pos..].starts_with('*');
        self.pos += usize::from(star);
        self.skip();
        let name = if self.peek() == Some('{') {
            self.group('{', '}').and_then(|n| n.trim().strip_prefix('\\'))
        } else {
            self.command()
        };
        let Some(name) = name.filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphabetic())) else {
            return Err((format!("`\\{how}` needs a name made of a backslash and letters"), FORMS.into()));
        };
        let fail = |m: &mut Macros, e: String, help: &str| {
            m.broken.insert(name.to_string());
            Err((e, help.to_string()))
        };
        let (mut args, mut default) = (0, None);
        match how {
            "def" => {
                while self.peek() == Some('#') {
                    args += 1;
                    if !self.s[self.pos + 1..].starts_with(&args.to_string()) || args > 9 {
                        return fail(m, format!("the arguments of `\\{name}` are not #1, #2 and so on"), FORMS);
                    }
                    self.pos += 2;
                }
                // TeX reads `#1 #2` and `#1.` as arguments that end at that text.
                if self.peek() != Some('{') {
                    return fail(m, format!("`\\{name}` has an argument that ends at some text, which is not supported"), FORMS);
                }
            }
            "DeclareMathOperator" => {}
            _ => {
                if let Some(n) = self.group('[', ']') {
                    match n.trim().parse() {
                        Ok(n) if n <= 9 => args = n,
                        _ => return fail(m, format!("`\\{name}` can take 0 to 9 arguments, not {n}"), ""),
                    }
                    default = self.group('[', ']');
                    if args == 0 && default.is_some() {
                        return fail(m, format!("`\\{name}` has a default but takes no arguments"), "");
                    }
                }
            }
        }
        let Some(body) = self.group('{', '}') else {
            return fail(m, format!("the text of `\\{name}` should follow in braces, and each `{{` needs a `}}`"), FORMS);
        };
        let span = start..self.pos;
        let exists = m.map.contains_key(name) || m.broken.contains(name);
        match how {
            "providecommand" if exists || built_in(name) => return Ok(()),
            _ if FIXED.contains(&name) => {
                return Err((format!("`\\{name}` holds formulas together and cannot be redefined"), "give your command another name".into()))
            }
            "newcommand" | "DeclareMathOperator" if exists => {
                return Err((format!("`\\{name}` is defined twice"), "use \\renewcommand to replace the first one on purpose".into()))
            }
            "newcommand" | "DeclareMathOperator" | "def" if built_in(name) => {
                let help = "use \\renewcommand to replace it on purpose, or give your command another name";
                return Err((format!("`\\{name}` is already a command"), help.into()));
            }
            _ => {}
        }
        m.broken.remove(name);
        at.insert(name.to_string(), span);
        let operator = format!("\\operatorname{}{{{body}}}", if star { "*" } else { "" });
        let body = if how == "DeclareMathOperator" { &operator } else { body };
        m.add(name, args, default, body).map_err(|e| (format!("the macro `\\{name}` does not work: {e}"), String::new()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(defs: &str) -> Macros {
        let (m, p) = from_preamble(defs, 0..defs.len());
        assert!(p.is_empty(), "{p:?}");
        m
    }
    fn expand(defs: &str, tex: &str) -> String {
        parse_with(tex, &lines(defs)).unwrap_or_else(|e| panic!("{tex}: {e:?}")).tex
    }
    fn problems(defs: &str) -> String {
        from_preamble(defs, 0..defs.len()).1.iter().map(|p| p.message.clone()).collect::<Vec<_>>().join("\n")
    }

    const SET: &str = r"\newcommand{\N}{\mathbb{N}} \newcommand\al{\alpha} \newcommand{\set}[1]{\{ #1 \}}
        \DeclareMathOperator{\cl}{cl} % closure
        \newcommand{\kk}{k+1} \newcommand{\norm}[2][2]{\|#2\|_{#1}} \def\pair#1#2{\langle #1, #2\rangle}";

    #[test]
    fn expands_like_tex() {
        for (tex, want) in [
            (r"\cl U", r"\operatorname{cl}U"),
            (r"x_\N", r"x_{\mathbb{N}}"),
            (r"\frac\N 2", r"\frac{\mathbb{N}}2"),
            (r"\frac 1\N", r"\frac1{\mathbb{N}}"),
            // The letter after a macro never joins the command it ends with.
            (r"\al x", r"\alpha x"),
            (r"\al{}x", r"\alpha{}x"),
            (r"2^\kk", r"2^{k+1}"),
            (r"\kk^2", r"k+1^2"),
            (r"\sqrt[\kk]\kk", r"\sqrt[k+1]{k+1}"),
            (r"\set{x \in \N}", r"\{ x \in\mathbb{N} \}"),
            (r"\set x", r"\{ x \}"),
            (r"\norm{x}", r"\|x\|_{2}"),
            (r"\norm[\infty]{x}", r"\|x\|_{\infty}"),
            (r"\pair{a}{b}", r"\langle a, b\rangle"),
            (r"2^\key{n}\kk", r"2^\key{n}{k+1}"),
            (r"\set{\set{a}}", r"\{ \{ a \} \}"),
            (r"\text{100% \{\N\}}", r"\text{100% \{\mathbb{N}\}}"),
        ] {
            let m = lines(SET);
            let x = m.expand(lex(tex).collect()).unwrap();
            assert_eq!(x.text, want, "{tex}");
        }
        // Text that uses no macro is not touched.
        assert_eq!(expand(SET, "a  +  b % c"), "a  +  b % c");
    }

    /// `arity` has to agree with the parser, or a macro in an argument's
    /// place would lose all but its first symbol.
    #[test]
    fn arity_matches_the_parser() {
        for name in crate::math::symbols::STRUCTURE.iter().chain(["xspace", "quad", "alpha", "sin"].iter()) {
            let takes = (0..4).find(|n| parse(&format!("\\{name}{}", "{a}".repeat(*n))).is_ok());
            if let Some(n) = takes {
                assert_eq!(arity(name), n, "\\{name}");
            }
        }
    }

    #[test]
    fn the_result_parses_again_on_its_own() {
        for tex in [r"\set{x_\N \mid \cl x}", r"\al\al x", r"\norm[\N]{\frac\al\N}"] {
            let t = expand(SET, tex);
            assert_eq!(parse(&t).unwrap().node, parse_with(tex, &lines(SET)).unwrap().node, "{tex} {t}");
        }
    }

    #[test]
    fn errors_point_at_the_use_and_name_the_macro() {
        let defs = r"\newcommand{\bad}{\frac{1}} \newcommand{\odd}{x + \nosuch} \newcommand{\deep}{[\odd]} \newcommand{\set}[1]{\{#1\}}";
        let m = lines(defs);
        for (tex, at, msg) in [
            (r"a + \odd + b", 4..8, r"unsupported math command `\nosuch`, from the macro `\odd`"),
            (r"a + \deep", 4..9, r"from the macro `\odd`, which `\deep` uses"),
            (r"a + {\bad} c", 5..9, r"from the macro `\bad`"),
            (r"\bad", 0..4, r"from the macro `\bad`"),
            (r"a \set", 2..6, r"`\set` takes 1 argument"),
            (r"{\set}", 1..5, r"`\set` takes 1 argument"),
            // An argument is the author's text: point at it, not at the macro.
            (r"\set{a + \oops}", 9..14, r"unsupported math command `\oops`"),
            (r"\set{x} + \oops", 10..15, r"unsupported math command `\oops`"),
            (r"\set{x", 4..5, "never closed"),
        ] {
            let e = parse_with(tex, &m).unwrap_err();
            assert_eq!(e.span, at, "{tex}: {e:?}");
            assert!(e.message.contains(msg), "{tex}: {e:?}");
        }
        assert!(!parse_with(r"\set{\oops}", &m).unwrap_err().message.contains("macro"));
        assert!(parse_with(r"\sett{a}", &m).unwrap_err().help.unwrap().contains(r"\set,"));
    }

    #[test]
    fn loops_and_blowups_stop() {
        assert!(problems(r"\newcommand{\a}{x\a}").contains(r"`\a` uses itself"));
        let p = problems("\\newcommand{\\a}{\\b}\n\\newcommand{\\b}{\\c}\\newcommand{\\c}{\\a}\\newcommand{\\d}{\\a}");
        assert_eq!(p, r"these macros use each other without end: `\a` uses `\b` uses `\c` uses `\a`");
        // No definition contains itself here, but the argument loops.
        let m = lines(r"\newcommand{\w}[1]{#1{#1}}");
        assert!(parse_with(r"\w{\w}", &m).unwrap_err().message.contains("never finishes"));
        let mut d = String::from(r"\newcommand{\Qa}{xx}");
        for (a, b) in ('a'..='y').zip('b'..='z') {
            d += &format!(r"\newcommand{{\Q{b}}}{{\Q{a}\Q{a}}}");
        }
        let t = std::time::Instant::now();
        assert!(parse_with(r"\Qz", &lines(&d)).is_err());
        let wide = lines(&format!(r"\newcommand{{\y}}[1]{{{}}}", "#1".repeat(8000)));
        assert!(parse_with(&format!(r"\y{{{}}}", "x".repeat(16000)), &wide).is_err());
        assert!(parse_with(&r"\w{".repeat(5000), &m).is_err());
        assert!(t.elapsed().as_secs() < 5);
    }

    #[test]
    fn a_document_has_one_budget() {
        let m = lines(r"\newcommand{\y}[1]{}");
        let tex = format!(r"\y{{{}}}", "x".repeat(10_000));
        let n = (0..4000).take_while(|_| parse_with(&tex, &m).is_ok()).count();
        assert!((300..500).contains(&n), "{n}");
    }

    #[test]
    fn bad_definitions_are_named() {
        for (d, want) in [
            (r"\newcommand{\a}{#1}", "uses #1 but takes no arguments"),
            (r"\newcommand{\a}[1]{#2}", "uses #2 but takes only 1"),
            (r"\newcommand{\a}[1]{#x}", "needs a digit"),
            (r"\newcommand{\a}{{x}", "in braces"),
            (r"\newcommand{\alpha}{x}", "already a command"),
            (r"\newcommand{\frac}{x}", "already a command"),
            (r"\newcommand{\a}{x}\newcommand{\a}{y}", "defined twice"),
            (r"\renewcommand{\left}{x}", "cannot be redefined"),
            (r"\usepackage{tikz}", "not supported under macros:"),
            (r"\def\ratio#1 #2{\frac{#1}{#2}}", "ends at some text"),
            (r"\def\land{\lor}", "already a command"),
            (r"\let\a\b", "not supported under macros:"),
            ("hello", "does not define a macro"),
        ] {
            assert!(problems(d).contains(want), "{d}: {}", problems(d));
        }
        // One bad line does not hide the next.
        let d = "\\usepackage{x}\n\\newcommand{\\a}{1}\nword\n\\newcommand{\\b}{2}";
        let (m, p) = from_preamble(d, 0..d.len());
        assert_eq!((m.map.len(), p.len()), (2, 2), "{p:?}");
    }

    #[test]
    fn built_in_names_need_renewcommand() {
        assert_eq!(expand(r"\renewcommand{\phi}{\varphi}", r"\phi x"), r"\varphi x");
        assert_eq!(expand(r"\providecommand{\phi}{x}\providecommand{\q}{y}", r"\phi\q"), r"\phi y");
        assert_eq!(expand(r"\renewcommand{\vec}[1]{\mathbf{#1}}", r"\vec v"), r"\mathbf{v}");
        // A name we know but cannot draw is free to define.
        assert_eq!(expand(r"\newcommand{\nleqslant}{\nleq}", r"\nleqslant"), r"\nleq");
    }

    #[test]
    fn hostile_text_does_not_panic() {
        for d in ["\\", "\\newcommand", "\\newcommand{", "\\newcommand{\\a}[", "\\newcommand{\\a}[99999999999999999999]{}", "\\def\\a#", "\\def\\a#é{}", "\\newcommand{\\é}{}", "{", "}", "%", "\\newcommand{\\a}[1][}]{x}"] {
            let (m, _) = from_preamble(d, 0..d.len());
            for t in ["\\a", "\\a[", "\\a[}", "{\\a", "\\", "\\a\\", "é\\a é", "\\a{é"] {
                let _ = parse_with(t, &m);
            }
        }
    }
}
