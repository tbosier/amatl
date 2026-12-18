//! Commutative diagrams: a subset of the tikz-cd language. This file reads
//! the source; `cdraw.rs` lays the diagram out.

use super::{Math, MathError, Node};
use crate::diag::suggest;
use std::ops::Range;

const MAX_ROWS: usize = 30;
const MAX_COLS: usize = 30;
const MAX_ARROWS: usize = 200;
const MAX_LABELS: usize = 400;
/// Longest separation a length may ask for, in em.
const MAX_SEP: f64 = 40.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Cd {
    /// Every row has the same number of cells; `None` is an empty cell.
    pub rows: Vec<Vec<Option<Math>>>,
    pub arrows: Vec<Arrow>,
    pub col_sep: f64,
    pub row_sep: f64,
    /// Extra space after each row, from `\\[1em]`.
    pub extra: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tip {
    None,
    Arrow,
    /// Two heads, as in ↠.
    Two,
    /// The feathers of ↣.
    Tail,
    Hook { swap: bool },
    /// The bar of ↦.
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dash {
    Solid,
    Dashed,
    Dotted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    /// On the arrow, which is interrupted to make room.
    Over,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopSide {
    Above,
    Below,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arrow {
    /// Row and column, from zero.
    pub from: (usize, usize),
    pub to: (usize, usize),
    pub start: Tip,
    pub end: Tip,
    pub double: bool,
    pub dash: Dash,
    /// Degrees; positive bends to the left of the direction of travel.
    pub bend: f64,
    /// Steps to the left of the direction of travel.
    pub shift: f64,
    pub loop_side: Option<LoopSide>,
    pub phantom: bool,
    pub crossing: bool,
    pub labels: Vec<Label>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub body: LabelBody,
    pub side: Side,
    /// Along the arrow, 0 to 1.
    pub pos: f64,
    /// Set at the size of the objects, as on a phantom arrow, and not in
    /// script size.
    pub full: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LabelBody {
    Math(Math),
    /// The corner that marks a pullback or pushout, drawn to size. Signs of
    /// x and y say where the angle points.
    Corner(i8, i8),
}

type R<T> = Result<T, MathError>;
type ParseMath<'a> = &'a dyn Fn(&str) -> R<Math>;

pub(super) const BEGIN: &str = "\\begin{tikzcd}";
pub(super) const END: &str = "\\end{tikzcd}";

const OPTIONS: &[&str] = &[
    "dashed", "dotted", "hook", "hook'", "two heads", "tail", "equal", "equals", "Rightarrow", "Leftarrow",
    "Leftrightarrow", "rightarrow", "leftarrow", "leftrightarrow", "hookrightarrow", "twoheadrightarrow",
    "rightarrowtail", "maps to", "mapsto", "no head", "dash", "bend left", "bend right", "shift left", "shift right",
    "loop", "loop above", "loop below", "loop left", "loop right", "phantom", "draw=none", "crossing over",
    "description", "swap", "near start", "near end", "very near start", "very near end", "midway", "at start",
    "at end", "pos", "from", "to",
];

const LABEL_OPTIONS: &[&str] = &[
    "description", "swap", "near start", "near end", "very near start", "very near end", "midway", "at start",
    "at end", "pos", "anchor=center",
];

fn err<T>(span: Range<usize>, m: impl Into<String>, help: &str) -> R<T> {
    Err(MathError { message: m.into(), span, help: (!help.is_empty()).then(|| help.to_string()) })
}

/// Where a whole formula starts, after blank space and comments.
fn lead(tex: &str) -> usize {
    let mut i = 0;
    loop {
        let rest = &tex[i..];
        let t = rest.trim_start();
        i += rest.len() - t.len();
        if !t.starts_with('%') {
            return i;
        }
        i += t.find('\n').unwrap_or(t.len());
    }
}

/// Read `tex` when the whole formula is a diagram; `None` when it is not
/// one. `math` reads the math in cells and labels.
pub fn parse(tex: &str, math: ParseMath) -> Option<R<Math>> {
    let at = lead(tex);
    tex[at..].starts_with(BEGIN).then(|| {
        let mut p = P { s: tex, pos: at + BEGIN.len(), open: at..at + BEGIN.len(), math };
        let cd = p.diagram()?;
        Ok(Math { tex: tex.trim().to_string(), node: Node::Cd(Box::new(cd)) })
    })
}

struct P<'a> {
    s: &'a str,
    pos: usize,
    open: Range<usize>,
    math: ParseMath<'a>,
}

/// An arrow as written, before the size of the grid is known.
struct Raw {
    arrow: Arrow,
    span: Range<usize>,
}

impl<'a> P<'a> {
    fn rest(&self) -> &'a str {
        &self.s[self.pos..]
    }
    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }
    fn ws(&mut self) {
        self.pos += lead(self.rest());
    }

    /// Text up to the bracket that closes the one at `pos`, which is
    /// consumed. Quotes and braces inside are stepped over.
    fn bracket(&mut self) -> R<Range<usize>> {
        let open = self.pos;
        let (mut brace, mut quote) = (0usize, None);
        let mut it = self.s[open + 1..].char_indices();
        while let Some((i, c)) = it.next() {
            match c {
                '\\' => {
                    it.next();
                }
                '{' => brace += 1,
                '}' if brace > 0 => brace -= 1,
                '}' => break,
                '"' if brace == 0 => quote = if quote.is_some() { None } else { Some(open + 1 + i) },
                ']' if brace == 0 && quote.is_none() => {
                    self.pos = open + 1 + i + 1;
                    return Ok(open + 1..open + 1 + i);
                }
                _ => {}
            }
        }
        match quote {
            Some(q) => err(q..q + 1, "this label is never closed", "end it with \""),
            None => err(open..open + 1, "this `[` is never closed", ""),
        }
    }

    /// Split a range at commas outside quotes and braces, dropping blanks.
    fn split(&self, r: Range<usize>) -> Vec<Range<usize>> {
        let (mut brace, mut quote, mut start) = (0usize, false, r.start);
        let mut out = vec![];
        let mut it = self.s[r.clone()].char_indices();
        while let Some((i, c)) = it.next() {
            match c {
                '\\' => {
                    it.next();
                }
                '{' => brace += 1,
                '}' => brace = brace.saturating_sub(1),
                '"' if brace == 0 => quote = !quote,
                ',' if brace == 0 && !quote => {
                    out.push(start..r.start + i);
                    start = r.start + i + 1;
                }
                _ => {}
            }
        }
        out.push(start..r.end);
        out.into_iter().map(|x| self.trim(x)).filter(|x| !x.is_empty()).collect()
    }

    fn trim(&self, r: Range<usize>) -> Range<usize> {
        let t = &self.s[r.clone()];
        let a = r.start + t.len() - t.trim_start().len();
        a..a + t.trim().len()
    }

    fn math_at(&self, r: Range<usize>) -> R<Math> {
        (self.math)(&self.s[r.clone()]).map_err(|e| shifted(e, r.start))
    }

    fn diagram(&mut self) -> R<Cd> {
        let (mut col_sep, mut row_sep) = (2.4, 1.8);
        self.ws();
        if self.peek() == Some('[') {
            let r = self.bracket()?;
            for o in self.split(r) {
                let t = &self.s[o.clone()];
                let (k, v) = t.split_once('=').map_or((t, ""), |(k, v)| (k.trim(), v.trim()));
                match squeeze(k).as_str() {
                    "column sep" => col_sep = self.sep(v, 2.4, &o)?,
                    "row sep" => row_sep = self.sep(v, 1.8, &o)?,
                    "sep" => {
                        col_sep = self.sep(v, 2.4, &o)?;
                        row_sep = self.sep(v, 1.8, &o)?;
                    }
                    _ => return err(o, format!("unsupported tikzcd option `{t}`"), "supported: column sep, row sep and sep"),
                }
            }
        }
        // One pass over the body. Arrows are cut out of the cell's math and
        // replaced by spaces, so positions in errors stay right.
        let mut rows: Vec<Vec<Option<Math>>> = vec![vec![]];
        let mut extra = vec![0.0];
        let mut raws: Vec<Raw> = vec![];
        let mut cell = self.pos;
        let mut cuts: Vec<Range<usize>> = vec![];
        let (mut brace, mut env) = (0usize, 0usize);
        // The brace depth outside a `\text{...}` group, while inside one,
        // where `%` is a percent sign and not a comment.
        let mut text: Option<usize> = None;
        let mut ended = false;
        while let Some(c) = self.peek() {
            let top = brace == 0 && env == 0;
            let at = self.pos;
            match c {
                '%' if text.is_none() => {
                    self.pos += self.rest().find('\n').unwrap_or(self.rest().len());
                    continue;
                }
                '{' => brace += 1,
                '}' => {
                    brace = brace.saturating_sub(1);
                    if text == Some(brace) {
                        text = None;
                    }
                }
                '&' if top => {
                    let m = self.cell(cell..at, &mut cuts)?;
                    let row = rows.last_mut().unwrap();
                    row.push(m);
                    if row.len() >= MAX_COLS {
                        return err(at..at + 1, format!("a diagram has at most {MAX_COLS} columns"), "");
                    }
                    cell = at + 1;
                }
                '\\' => {
                    let rest = &self.s[at + 1..];
                    let n = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
                    if n == 0 {
                        let Some(c) = rest.chars().next() else { break };
                        self.pos = at + 1 + c.len_utf8();
                        if c == '\\' && top {
                            let m = self.cell(cell..at, &mut cuts)?;
                            rows.last_mut().unwrap().push(m);
                            let mark = self.pos;
                            self.ws();
                            if self.peek() == Some('[') {
                                let r = self.bracket()?;
                                let o = self.trim(r);
                                *extra.last_mut().unwrap() = self.sep(&self.s[o.clone()], f64::NAN, &o)?;
                            } else {
                                self.pos = mark;
                            }
                            rows.push(vec![]);
                            extra.push(0.0);
                            if rows.len() > MAX_ROWS + 1 {
                                return err(at..at + 2, format!("a diagram has at most {MAX_ROWS} rows"), "");
                            }
                            cell = self.pos;
                        }
                        continue;
                    }
                    let cmd = &rest[..n];
                    self.pos = at + 1 + n;
                    let after = self.rest();
                    if text.is_none() && super::macros::TEXT.contains(&cmd) && after.trim_start().starts_with('{') {
                        text = Some(brace);
                    }
                    if cmd == "begin" {
                        if self.s[at..].starts_with(BEGIN) {
                            return err(at..at + BEGIN.len(), "a tikzcd diagram cannot hold another one", "");
                        }
                        env += 1;
                    } else if cmd == "end" {
                        if env == 0 {
                            if after.starts_with("{tikzcd}") && brace == 0 {
                                let m = self.cell(cell..at, &mut cuts)?;
                                rows.last_mut().unwrap().push(m);
                                self.pos = at + END.len();
                                ended = true;
                                break;
                            }
                            let e = at + 4 + after.find('}').map_or(0, |i| i + 1);
                            return err(at..e, "`\\end` without a matching `\\begin` inside the diagram", "");
                        }
                        env -= 1;
                    } else if let Some(dir) = arrow_command(cmd) {
                        if !top {
                            return err(at..self.pos, format!("`\\{cmd}` goes next to the cell's math, not inside braces"), "");
                        }
                        if raws.len() >= MAX_ARROWS {
                            return err(at..self.pos, format!("a diagram has at most {MAX_ARROWS} arrows"), "");
                        }
                        let here = (rows.len() - 1, rows.last().unwrap().len());
                        let raw = self.arrow(at, dir, here)?;
                        raws.push(raw);
                        cuts.push(at..self.pos);
                    }
                    continue;
                }
                _ => {}
            }
            self.pos += c.len_utf8();
        }
        if !ended {
            return err(self.open.clone(), "`\\begin{tikzcd}` is never ended", "end it with \\end{tikzcd}");
        }
        self.ws();
        if self.pos < self.s.len() {
            let e = self.pos + self.rest().trim_end().len();
            return err(
                self.pos..e,
                "a diagram takes the whole formula, and this text follows it",
                "put only \\begin{tikzcd} ... \\end{tikzcd} between the $$ marks",
            );
        }
        // A final `\\` starts no row.
        let last = rows.len() - 1;
        if rows.len() > 1 && rows[last] == [None] && raws.iter().all(|r| r.arrow.from.0 != last && r.arrow.to.0 != last) {
            rows.pop();
            extra.pop();
        }
        if rows.len() > MAX_ROWS {
            return err(self.open.clone(), format!("a diagram has at most {MAX_ROWS} rows"), "");
        }
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        rows.iter_mut().for_each(|r| r.resize(cols, None));
        if rows.iter().flatten().all(Option::is_none) {
            return err(self.open.clone(), "this diagram has no objects", "write cells such as A & B");
        }
        if raws.iter().map(|r| r.arrow.labels.len()).sum::<usize>() > MAX_LABELS {
            return err(self.open.clone(), format!("a diagram has at most {MAX_LABELS} labels"), "");
        }
        let mut arrows = vec![];
        for r in raws {
            for (row, col) in [r.arrow.from, r.arrow.to] {
                if row >= rows.len() || col >= cols {
                    return err(
                        r.span,
                        "this arrow points outside the diagram",
                        &format!("the diagram has {} and {}", count(rows.len(), "row"), count(cols, "column")),
                    );
                }
            }
            arrows.push(r.arrow);
        }
        Ok(Cd { rows, arrows, col_sep, row_sep, extra })
    }

    fn cell(&self, r: Range<usize>, cuts: &mut Vec<Range<usize>>) -> R<Option<Math>> {
        let mut t = self.s[r.clone()].to_string();
        for c in cuts.drain(..) {
            t.replace_range(c.start - r.start..c.end - r.start, &" ".repeat(c.len()));
        }
        if lead(&t) == t.len() {
            return Ok(None);
        }
        (self.math)(&t).map(Some).map_err(|e| shifted(e, r.start))
    }

    /// A named size or a length. `normal` scales the names.
    fn sep(&self, v: &str, normal: f64, span: &Range<usize>) -> R<f64> {
        let named = match v {
            "tiny" => 0.25,
            "small" => 0.5,
            "scriptsize" => 0.75,
            "normal" => 1.0,
            "large" => 1.5,
            "huge" => 2.0,
            _ => f64::NAN,
        } * normal;
        if named.is_finite() {
            return Ok(named);
        }
        let n = v.find(|c: char| !(c.is_ascii_digit() || ".-+".contains(c))).unwrap_or(v.len());
        let unit = match v[n..].trim() {
            "em" => 1.0,
            "ex" => 0.45,
            "pt" => 0.1,
            "mm" => 0.2845,
            "cm" => 2.845,
            _ => f64::NAN,
        };
        match v[..n].parse::<f64>() {
            Ok(x) if (x * unit).is_finite() && (0.0..=MAX_SEP).contains(&(x * unit)) => Ok(x * unit),
            _ => err(
                span.clone(),
                format!("`{v}` is not a separation"),
                "use tiny, small, scriptsize, normal, large, huge, or a length from 0 to 40em such as 3em",
            ),
        }
    }

    fn arrow(&mut self, at: usize, dir: &str, here: (usize, usize)) -> R<Raw> {
        let name = at..self.pos;
        let mark = self.pos;
        self.ws();
        let opts = if self.peek() == Some('[') {
            let r = self.bracket()?;
            let after = lead(self.rest());
            if self.rest()[after..].starts_with('{') {
                let e = self.pos + after;
                return err(e..e + 1, "braces after an arrow are the old tikz-cd syntax", "write labels as \\arrow[r, \"f\"], and put a cell's math before its arrows");
            }
            self.split(r)
        } else {
            if dir.is_empty() || self.peek() == Some('{') {
                return err(name, "an arrow takes its options in square brackets", "write \\arrow[r, \"f\"]");
            }
            self.pos = mark;
            vec![]
        };
        let mut a = Arrow {
            from: here,
            to: here,
            start: Tip::None,
            end: Tip::Arrow,
            double: false,
            dash: Dash::Solid,
            bend: 0.0,
            shift: 0.0,
            loop_side: None,
            phantom: false,
            crossing: false,
            labels: vec![],
        };
        let mut moves = (!dir.is_empty()).then(|| dir.to_string());
        let (mut from, mut to) = (None, None);
        // Side and position set on the arrow reach every label that does not
        // set its own.
        let (mut over, mut flip, mut pos, mut centered) = (false, false, None, false);
        let mut own: Vec<((bool, bool), Option<f64>)> = vec![];
        for o in opts {
            let t = &self.s[o.clone()];
            if t.starts_with('"') {
                let (l, s, p) = self.label(o)?;
                a.labels.push(l);
                own.push((s, p));
                continue;
            }
            if t.chars().all(|c| "rlud".contains(c)) {
                if moves.is_some() {
                    return err(o, "an arrow takes one direction", "");
                }
                moves = Some(t.to_string());
                continue;
            }
            let (k, v) = t.split_once('=').map_or((t, None), |(k, v)| (k, Some(v.trim())));
            let k = squeeze(k);
            let num = |lo: f64, hi: f64, what: &str| match v.unwrap_or("").parse::<f64>() {
                Ok(x) if (lo..=hi).contains(&x) => Ok(x),
                _ => err(o.clone(), format!("`{k}` takes {what}"), ""),
            };
            match (k.as_str(), v) {
                ("dashed" | "dashrightarrow", None) => a.dash = Dash::Dashed,
                ("dotted", None) => a.dash = Dash::Dotted,
                ("hook" | "hookrightarrow", None) => a.start = Tip::Hook { swap: false },
                ("hook'", None) => a.start = Tip::Hook { swap: true },
                ("two heads" | "twoheadrightarrow", None) => a.end = Tip::Two,
                ("tail" | "rightarrowtail", None) => a.start = Tip::Tail,
                ("maps to" | "mapsto", None) => a.start = Tip::Bar,
                ("equal" | "equals", None) => {
                    a.double = true;
                    a.start = Tip::None;
                    a.end = Tip::None;
                }
                // As in tikz-cd, these set the line and both tips.
                ("Rightarrow" | "rightarrow" | "Leftarrow" | "leftarrow" | "Leftrightarrow" | "leftrightarrow", None) => {
                    a.double = k.starts_with(|c: char| c.is_ascii_uppercase());
                    a.start = if k.to_lowercase().starts_with("left") { Tip::Arrow } else { Tip::None };
                    a.end = if k.to_lowercase().ends_with("leftarrow") { Tip::None } else { Tip::Arrow };
                }
                ("no head", None) => a.end = Tip::None,
                ("dash", None) => {
                    a.start = Tip::None;
                    a.end = Tip::None;
                }
                ("bend left" | "bend right", _) => {
                    let b = if v.is_some() { num(0.0, 90.0, "an angle from 0 to 90 degrees")? } else { 30.0 };
                    a.bend = if k == "bend left" { b } else { -b };
                }
                ("shift left" | "shift right", _) => {
                    let n = if v.is_some() { num(0.0, 20.0, "a number of steps from 0 to 20, such as 2")? } else { 1.0 };
                    a.shift += if k == "shift left" { n } else { -n };
                }
                ("loop" | "loop above", None) => a.loop_side = Some(LoopSide::Above),
                ("loop below", None) => a.loop_side = Some(LoopSide::Below),
                ("loop left", None) => a.loop_side = Some(LoopSide::Left),
                ("loop right", None) => a.loop_side = Some(LoopSide::Right),
                // A phantom arrow centers its labels at full size. With
                // draw=none they stay where they would be.
                ("phantom", None) => {
                    a.phantom = true;
                    centered = true;
                }
                ("draw", Some("none")) => a.phantom = true,
                ("crossing over", None) => a.crossing = true,
                ("description", None) => over = true,
                ("swap", None) => flip = !flip,
                ("from" | "to", Some(v)) => {
                    let Some(c) = coords(v).or_else(|| step(here, v)) else {
                        return err(o, format!("`{k}` takes a row and a column, counted from 1, or a direction inside the diagram"), "for example from=1-1, to=2-3");
                    };
                    *(if k == "from" { &mut from } else { &mut to }) = Some(c);
                }
                ("pos", Some(_)) => pos = Some(num(0.0, 1.0, "a number from 0 to 1")?),
                _ => match position(&k).filter(|_| v.is_none()) {
                    Some(p) => pos = Some(p),
                    None => return self.unknown("arrow", o, OPTIONS),
                },
            }
        }
        for (l, ((o, f), p)) in a.labels.iter_mut().zip(own) {
            l.side = if o || over {
                Side::Over
            } else if f != flip {
                Side::Right
            } else {
                Side::Left
            };
            l.pos = p.or(pos).unwrap_or(0.5);
            if centered {
                l.side = Side::Over;
                l.full = true;
            }
        }
        let span = at..self.pos;
        if let Some(f) = from {
            a.from = f;
        }
        if let Some(d) = moves {
            if to.is_some() {
                return err(span, "this arrow has both a direction and `to`", "keep one of them");
            }
            match step(here, &d) {
                Some(t) => a.to = t,
                None => return err(span, "this arrow points outside the diagram", ""),
            }
        }
        if let Some(t) = to {
            a.to = t;
        }
        if a.loop_side.is_some() {
            // A loop given only `from` stays there.
            if to.is_none() && a.to == here {
                a.to = a.from;
            }
            if a.from != a.to {
                return err(span, "a loop starts and ends at the same object", "leave out the direction");
            }
            if a.bend != 0.0 || a.shift != 0.0 {
                return err(span, "a loop does not take bend or shift", "");
            }
        } else if a.from == a.to {
            return err(span, "this arrow has no direction", "use the letters r, l, u and d, as in \\arrow[dr, \"f\"]");
        }
        Ok(Raw { arrow: a, span })
    }

    fn unknown<T>(&self, what: &str, o: Range<usize>, known: &[&str]) -> R<T> {
        let t = &self.s[o.clone()];
        let key = squeeze(t.split('=').next().unwrap_or(t));
        let help = match suggest(&key, known.iter().copied()) {
            Some(s) if s != key => format!("did you mean `{s}`?"),
            _ => format!("docs/language.md lists the {what} options that Amatl supports"),
        };
        err(o, format!("unsupported {what} option `{t}`"), &help)
    }

    /// `"f"`, then `'` and label options with or without braces.
    fn label(&self, o: Range<usize>) -> R<(Label, (bool, bool), Option<f64>)> {
        let t = &self.s[o.clone()];
        let mut brace = 0usize;
        let mut close = None;
        let mut it = t[1..].char_indices();
        while let Some((i, c)) = it.next() {
            match c {
                '\\' => {
                    it.next();
                }
                '{' => brace += 1,
                '}' => brace = brace.saturating_sub(1),
                '"' if brace == 0 => {
                    close = Some(1 + i);
                    break;
                }
                _ => {}
            }
        }
        let Some(close) = close else { return err(o.start..o.start + 1, "this label is never closed", "end it with \"") };
        let r = o.start + 1..o.start + close;
        // Braces around the whole label protect its commas.
        let tex = &self.s[r.clone()];
        if let Some(i) = tex.find(BEGIN) {
            return err(r.start + i..r.start + i + BEGIN.len(), "a tikzcd diagram cannot hold another one", "");
        }
        let bare = tex.trim().trim_start_matches('{').trim_end_matches('}').trim();
        let body = match bare {
            "\\lrcorner" => LabelBody::Corner(1, 1),
            "\\llcorner" => LabelBody::Corner(-1, 1),
            "\\urcorner" => LabelBody::Corner(1, -1),
            "\\ulcorner" => LabelBody::Corner(-1, -1),
            _ => LabelBody::Math(self.math_at(r)?),
        };
        // Each swap, and each `'`, moves the label to the other side.
        let (mut over, mut flip, mut pos) = (false, false, None);
        let mut rest = self.trim(o.start + close + 1..o.end);
        if self.s[rest.clone()].starts_with('\'') {
            flip = !flip;
            rest = self.trim(rest.start + 1..rest.end);
        }
        let inner = &self.s[rest.clone()];
        if inner.starts_with('{') && inner.ends_with('}') {
            rest = rest.start + 1..rest.end - 1;
        }
        for x in self.split(rest) {
            let t = &self.s[x.clone()];
            let (k, v) = t.split_once('=').map_or((t, None), |(k, v)| (k, Some(v.trim())));
            match (squeeze(k).as_str(), v) {
                ("description", None) | ("anchor", Some("center")) => over = true,
                ("swap" | "'", None) => flip = !flip,
                ("pos", Some(v)) => match v.parse::<f64>() {
                    Ok(p) if (0.0..=1.0).contains(&p) => pos = Some(p),
                    _ => return err(x, "`pos` takes a number from 0 to 1", ""),
                },
                (k, None) if position(k).is_some() => pos = position(k),
                _ => return self.unknown("label", x, LABEL_OPTIONS),
            }
        }
        Ok((Label { body, side: Side::Left, pos: 0.5, full: false }, (over, flip), pos))
    }
}

fn shifted(mut e: MathError, by: usize) -> MathError {
    e.span = e.span.start + by..e.span.end + by;
    e
}

fn squeeze(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `arrow` and `ar` have no direction of their own; `rar`, `drar` do.
pub(super) fn arrow_command(cmd: &str) -> Option<&str> {
    if cmd == "arrow" {
        return Some("");
    }
    cmd.strip_suffix("ar").filter(|d| d.chars().all(|c| "rlud".contains(c)))
}

fn position(k: &str) -> Option<f64> {
    Some(match k {
        "at start" => 0.0,
        "very near start" => 0.125,
        "near start" => 0.25,
        "midway" => 0.5,
        "near end" => 0.75,
        "very near end" => 0.875,
        "at end" => 1.0,
        _ => return None,
    })
}

/// The cell some steps of r, l, u and d away.
fn step((row, col): (usize, usize), d: &str) -> Option<(usize, usize)> {
    let n = |c: char| d.matches(c).count();
    if d.is_empty() || !d.chars().all(|c| "rlud".contains(c)) {
        return None;
    }
    Some(((row + n('d')).checked_sub(n('u'))?, (col + n('r')).checked_sub(n('l'))?))
}

fn coords(v: &str) -> Option<(usize, usize)> {
    let (r, c) = v.split_once('-')?;
    let (r, c): (usize, usize) = (r.trim().parse().ok()?, c.trim().parse().ok()?);
    Some((r.checked_sub(1)?, c.checked_sub(1)?))
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

impl Cd {
    /// Math in cells and labels, for font checks.
    pub fn parts(&self) -> Vec<&Node> {
        let mut v: Vec<&Node> = self.rows.iter().flatten().flatten().map(|m| &m.node).collect();
        for l in self.arrows.iter().flat_map(|a| &a.labels) {
            if let LabelBody::Math(m) = &l.body {
                v.push(&m.node);
            }
        }
        v
    }

    fn place(&self, (r, c): (usize, usize)) -> String {
        match &self.rows[r][c] {
            // Long math is read once, in its row, and not for every arrow.
            Some(m) => Some(m.plain()).filter(|t| t.len() <= 80).unwrap_or_else(|| format!("the object at row {}, column {}", r + 1, c + 1)),
            None => format!("the empty cell at row {}, column {}", r + 1, c + 1),
        }
    }

    /// The diagram in words, for screen readers and alt text.
    pub fn describe(&self) -> String {
        let mut s = format!(
            "Diagram with {} and {}.",
            count(self.rows.len(), "row"),
            count(self.rows.first().map_or(0, Vec::len), "column")
        );
        for (i, r) in self.rows.iter().enumerate() {
            let cells: Vec<String> = r.iter().flatten().map(|m| m.plain()).collect();
            if !cells.is_empty() {
                s += &format!(" Row {}: {}.", i + 1, cells.join(", "));
            }
        }
        let parts: Vec<String> = self.arrows.iter().filter_map(|a| self.describe_arrow(a)).collect();
        if !parts.is_empty() {
            s += &format!(" Arrows: {}.", parts.join("; "));
        }
        s
    }

    fn describe_arrow(&self, a: &Arrow) -> Option<String> {
        let (from, to) = (self.place(a.from), self.place(a.to));
        let names: Vec<String> = a
            .labels
            .iter()
            .filter_map(|l| match &l.body {
                LabelBody::Math(m) => Some(m.plain()),
                LabelBody::Corner(..) => None,
            })
            .filter(|t| !t.is_empty())
            .collect();
        let names = names.join(", ");
        if a.phantom {
            let corner = a.labels.iter().any(|l| matches!(l.body, LabelBody::Corner(..)));
            return match (corner, names.is_empty()) {
                (true, _) => {
                    let near_end = a.labels.iter().any(|l| l.pos > 0.5);
                    Some(format!("corner mark at {}", if near_end { to } else { from }))
                }
                (false, false) => Some(format!("{names} between {from} and {to}")),
                (false, true) => None,
            };
        }
        let mut how = vec![];
        match a.dash {
            Dash::Dashed => how.push("dashed"),
            Dash::Dotted => how.push("dotted"),
            Dash::Solid => {}
        }
        match a.start {
            Tip::Hook { .. } => how.push("hooked"),
            Tip::Tail => how.push("with a tail"),
            Tip::Bar => how.push("maps to"),
            _ => {}
        }
        match a.end {
            Tip::Two => how.push("two-headed"),
            Tip::None if a.start != Tip::Arrow && !a.double => how.push("without a head"),
            _ => {}
        }
        if a.double && a.end == Tip::None && a.start != Tip::Arrow {
            let how = if names.is_empty() { String::new() } else { format!(", labeled {names}") };
            return Some(format!("{from} equals {to}{how}"));
        }
        if a.double {
            how.push("double");
        }
        let name = if names.is_empty() { "arrow".to_string() } else { names };
        let how = if how.is_empty() { String::new() } else { format!(" ({})", how.join(", ")) };
        Some(match (a.start == Tip::Arrow, a.end == Tip::None) {
            _ if a.from == a.to => format!("{name}{how} from {from} to itself"),
            (true, true) => format!("{name}{how} from {to} to {from}"),
            (true, false) => format!("{name}{how} both ways between {from} and {to}"),
            _ => format!("{name}{how} from {from} to {to}"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math;

    fn cd(body: &str) -> Cd {
        match math::parse(&format!("\\begin{{tikzcd}}{body}\\end{{tikzcd}}")).unwrap().node {
            Node::Cd(c) => *c,
            n => panic!("{n:?}"),
        }
    }
    fn fails(body: &str) -> (MathError, String) {
        let t = format!("\\begin{{tikzcd}}{body}\\end{{tikzcd}}");
        let e = math::parse(&t).unwrap_err();
        let at = t[e.span.clone()].to_string();
        (e, at)
    }

    #[test]
    fn options_mean_what_they_mean_in_tikz_cd() {
        let c = cd(r#"A \rar[no head, Rightarrow] \arrow[d, hook, equal] \arrow[dr, Rightarrow, leftarrow] & B \\ C & D"#);
        let tips = |a: &Arrow| (a.double, a.start, a.end);
        assert_eq!(tips(&c.arrows[0]), (true, Tip::None, Tip::Arrow));
        assert_eq!(tips(&c.arrows[1]), (true, Tip::None, Tip::None));
        assert_eq!(tips(&c.arrows[2]), (false, Tip::Arrow, Tip::None));
        // Each swap and each quote moves a label to the other side.
        let c = cd(r#"A \rar[swap, "f", "g"', "h"' swap] \dar["k" description, "q"'] & B \\ C"#);
        let sides: Vec<Side> = c.arrows.iter().flat_map(|a| &a.labels).map(|l| l.side).collect();
        assert_eq!(sides, [Side::Right, Side::Left, Side::Right, Side::Over, Side::Right]);
        // A phantom arrow centers its label at full size; draw=none does not.
        let c = cd(r#"A \rar[phantom, "\subset"] \dar[draw=none, "f"] & B \\ C"#);
        let l = (&c.arrows[0].labels[0], &c.arrows[1].labels[0]);
        assert_eq!((l.0.side, l.0.full, l.1.side, l.1.full), (Side::Over, true, Side::Left, false));
    }

    #[test]
    fn an_empty_last_row_with_cells_stays() {
        let c = cd(r#"A \dar & B \\ &"#);
        assert_eq!((c.rows.len(), c.arrows[0].to), (2, (1, 0)));
        assert_eq!(cd(r#"A & B \\"#).rows.len(), 1);
    }

    #[test]
    fn reads_the_square() {
        let c = cd("\nA \\arrow[r, \"f\"] \\arrow[d, \"g\"'] & B \\arrow[d, \"h\"] \\\\\nC \\arrow[r, \"k\"', dashed] & D\n");
        assert_eq!((c.rows.len(), c.rows[0].len(), c.arrows.len()), (2, 2, 4));
        assert_eq!((c.arrows[2].from, c.arrows[2].to), ((0, 1), (1, 1)));
        assert_eq!(c.arrows[1].labels[0].side, Side::Right);
        assert_eq!(c.arrows[3].dash, Dash::Dashed);
        assert_eq!(
            c.describe(),
            "Diagram with 2 rows and 2 columns. Row 1: A, B. Row 2: C, D. Arrows: f from A to B; g from A to C; h from B to D; k (dashed) from C to D."
        );
    }

    #[test]
    fn short_forms_and_options() {
        let c = cd(r#"P \drar[phantom, "\lrcorner", very near start] \ar[r, hook, "i" description, "j"' near end] \dar & X \\ Y \rar[two heads, bend left=40, shift right=2] & Z \lar["{(a,b)}"{swap, pos=0.3}] \uar[equal]"#);
        let a = &c.arrows;
        assert!(a[0].phantom && a[0].labels[0].body == LabelBody::Corner(1, 1) && a[0].labels[0].pos == 0.125);
        assert_eq!((a[1].start, a[1].labels[0].side, a[1].labels[1].side, a[1].labels[1].pos), (Tip::Hook { swap: false }, Side::Over, Side::Right, 0.75));
        assert_eq!((a[2].from, a[2].to), ((0, 0), (1, 0)));
        assert_eq!((a[3].end, a[3].bend, a[3].shift), (Tip::Two, 40.0, -2.0));
        assert_eq!((a[4].to, a[4].labels[0].side, a[4].labels[0].pos), ((1, 0), Side::Right, 0.3));
        assert!(a[5].double && a[5].end == Tip::None);
    }

    #[test]
    fn arrows_by_cell_number_and_row_gaps() {
        let c = cd(r#"[column sep=large, row sep=3em] A & B \\[1em] C & D \arrow["f", from=1-1, to=2-2] \\"#);
        assert_eq!((c.rows.len(), c.col_sep, c.row_sep, c.extra.clone()), (2, 3.5999999999999996, 3.0, vec![1.0, 0.0]));
        assert_eq!((c.arrows[0].from, c.arrows[0].to), ((0, 0), (1, 1)));
        let c = cd(r#"A & B \\ C & D \arrow[from=u] \arrow[loop, from=1-1]"#);
        assert_eq!((c.arrows[0].from, c.arrows[0].to, c.arrows[1].to), ((0, 1), (1, 1), (0, 0)));
    }

    #[test]
    fn cells_keep_their_own_environments() {
        let c = cd(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix} \arrow[r] & {X \times_{S} Y}");
        assert_eq!((c.rows.len(), c.rows[0].len()), (1, 2));
    }

    #[test]
    fn errors_name_the_problem_and_the_place() {
        for (body, msg, at) in [
            (r#"A \arrow[r, squiggly] & B"#, "`squiggly`", "squiggly"),
            (r#"A \arrow[r, "f" sloped] & B"#, "`sloped`", "sloped"),
            (r#"A \arrow[rr] & B"#, "outside", "\\arrow[rr]"),
            (r#"A \arrow[l] & B"#, "outside", "\\arrow[l]"),
            (r#"A \arrow["f"] & B"#, "no direction", "\\arrow[\"f\"]"),
            (r#"A \arrow[r, "\foo"] & B"#, "\\foo", "\\foo"),
            (r#"A \arrow[r] & \foo B"#, "\\foo", "\\foo"),
            (r#"A \arrow{r}{f} & B"#, "square brackets", "\\arrow"),
            (r#"A \arrow[r]{f} & B"#, "old tikz-cd", "{"),
            (r#"A \rar{f} & B"#, "square brackets", "\\rar"),
            (r#"A \arrow[r, bend left=x] & B"#, "angle", "bend left=x"),
            (r#"[cramped] A & B"#, "`cramped`", "cramped"),
            (r#"[sep=9999em] A & B"#, "9999em", "sep=9999em"),
            (r#"A \arrow[r, "f] & B"#, "label is never closed", "\""),
            (r#"A \arrow[r, "f" & B"#, "`[` is never closed", "["),
            (r#"A & \begin{tikzcd} B \end{tikzcd}"#, "another", "\\begin{tikzcd}"),
            (r#" & "#, "no objects", "\\begin{tikzcd}"),
        ] {
            let (e, got) = fails(body);
            assert!(e.message.contains(msg), "{body}: {}", e.message);
            assert_eq!(got, at, "{body}");
        }
        let (e, _) = fails(r#"A \arrow[r, dashd] & B"#);
        assert_eq!(e.help.as_deref(), Some("did you mean `dashed`?"));
    }

    #[test]
    fn a_diagram_is_the_whole_formula() {
        for t in [r"x = \begin{tikzcd} A \end{tikzcd}", r"\begin{tikzcd} A \end{tikzcd}.", r"\begin{tikzcd} A", r"\frac{\begin{tikzcd} A \end{tikzcd}}{2}"] {
            assert!(math::parse(t).is_err(), "{t}");
        }
        assert!(math::parse("% a square\n \\begin{tikzcd} A \\end{tikzcd} % done\n").is_ok());
    }

    #[test]
    fn hostile_input_ends_quickly() {
        for t in ["\\begin{tikzcd}".repeat(1000), format!("\\begin{{tikzcd}}{}", "&".repeat(16000)), format!("\\begin{{tikzcd}}{}", "\\\\".repeat(8000)), format!("\\begin{{tikzcd}}{}", "\\rar[".repeat(2600)), format!("\\begin{{tikzcd}}{}\\end{{tikzcd}}", "A \\ar[r,\"é\"'{é}] &".repeat(20)), "\\begin{tikzcd}\\".into(), "\\begin{tikzcd}A\\ar[\"\\".into(), "\\begin{tikzcd}[\\é".into()] {
            assert!(math::parse(&t).is_err());
        }
    }
}
