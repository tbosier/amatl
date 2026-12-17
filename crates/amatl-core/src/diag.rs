//! Source-spanned diagnostics. Every message says what is wrong and, where
//! possible, how to fix it.

use std::cell::RefCell;
use std::ops::Range;

pub type Span = Range<usize>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub message: String,
    pub span: Option<Span>,
    pub label: String,
    pub help: Option<String>,
}

impl Diagnostic {
    pub fn error(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, severity: Severity::Error, message: message.into(), span: None, label: String::new(), help: None }
    }
    pub fn warning(code: &'static str, message: impl Into<String>) -> Self {
        Self { severity: Severity::Warning, ..Self::error(code, message) }
    }
    pub fn at(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Render in the `error[N104]: message --> file:line:col` style.
    pub fn render(&self, name: &str, text: &str) -> String {
        let sev = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let mut out = format!("{sev}[{}]: {}\n", self.code, self.message);
        if let Some(span) = &self.span {
            let start = floor_boundary(text, span.start.min(text.len()));
            let end = floor_boundary(text, span.end.clamp(start, text.len()));
            let line_no = text[..start].matches('\n').count() + 1;
            let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
            let line_end = text[start..].find('\n').map_or(text.len(), |i| start + i);
            let line = &text[line_start..line_end];
            let col = text[line_start..start].chars().count() + 1;
            let width = text[start..end.min(line_end).max(start)].chars().count().max(1);
            let gutter = line_no.to_string().len();
            let pad = " ".repeat(gutter);
            out += &format!("{pad}--> {name}:{line_no}:{col}\n{pad} |\n{line_no} | {line}\n{pad} | ");
            out += &" ".repeat(col - 1);
            out += &"^".repeat(width);
            if !self.label.is_empty() {
                out += &format!(" {}", self.label);
            }
            out += "\n";
            if let Some(h) = &self.help {
                out += &format!("{pad} |\n{pad} = {h}\n");
            }
        } else if let Some(h) = &self.help {
            out += &format!("  = {h}\n");
        }
        out
    }
}

fn floor_boundary(s: &str, mut i: usize) -> usize {
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Collects diagnostics during a build.
#[derive(Debug, Default)]
pub struct Diags {
    list: RefCell<Vec<Diagnostic>>,
    /// Diagnostics past the cap, counted so the report can say so.
    dropped: std::cell::Cell<usize>,
    /// True when one of the dropped ones was an error.
    dropped_error: std::cell::Cell<bool>,
    /// True once any error was pushed, kept or not.
    errored: std::cell::Cell<bool>,
}

/// Warnings beyond this many are counted, not kept. Errors are always kept
/// up to `MAX_ERRORS`, and an error past that still fails the build.
const MAX_WARNINGS: usize = 500;
const MAX_ERRORS: usize = 5000;

impl Diags {
    pub fn push(&self, d: Diagnostic) {
        let mut l = self.list.borrow_mut();
        let error = d.severity == Severity::Error;
        if error {
            self.errored.set(true);
        }
        let kept = l.iter().filter(|x| (x.severity == Severity::Error) == error).count();
        if kept < if error { MAX_ERRORS } else { MAX_WARNINGS } {
            l.push(d);
        } else {
            self.dropped.set(self.dropped.get() + 1);
            if error {
                self.dropped_error.set(true);
            }
        }
    }
    pub fn has_errors(&self) -> bool {
        self.errored.get()
    }
    pub fn take(&self) -> Vec<Diagnostic> {
        let mut v = std::mem::take(&mut *self.list.borrow_mut());
        v.sort_by_key(|d| d.span.as_ref().map_or(usize::MAX, |s| s.start));
        let n = self.dropped.replace(0);
        let dropped_error = self.dropped_error.replace(false);
        self.errored.set(false);
        if n > 0 {
            let msg = format!("{n} more problems are not shown");
            v.push(if dropped_error { Diagnostic::error("N199", msg) } else { Diagnostic::warning("N199", msg) });
        }
        v
    }
    pub fn snapshot(&self) -> Vec<Diagnostic> {
        self.list.borrow().clone()
    }
}

/// Closest candidate by edit distance, for "did you mean".
pub fn suggest<'a>(want: &str, options: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    // The distance takes time in proportion to both lengths, and no typo
    // worth fixing is this long.
    let short = |s: &str| s.len() <= 200;
    options
        .into_iter()
        .filter(|o| short(want) && short(o))
        .map(|o| (distance(want, o), o))
        .filter(|(d, o)| *d <= 1 + o.chars().count().max(want.chars().count()) / 4)
        .min_by_key(|(d, _)| *d)
        .map(|(_, o)| o)
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(cur + 1).min(row[j] + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_caret_under_the_reference() {
        let text = "a\nSee [@fig:forecats] now\n";
        let d = Diagnostic::error("N104", "unresolved figure reference")
            .at(6..20)
            .label("unknown figure")
            .help("did you mean [@fig:forecast]?");
        let r = d.render("report.amatl", text);
        assert!(r.contains("report.amatl:2:5"), "{r}");
        assert!(r.contains("^^^^^^^^^^^^^^ unknown figure"), "{r}");
    }

    #[test]
    fn spans_inside_multibyte_text_do_not_panic() {
        let d = Diagnostic::error("N1", "x").at(1..3);
        d.render("f", "éé");
        Diagnostic::error("N1", "x").at(900..950).render("f", "é");
    }

    #[test]
    fn suggests_near_misses_only() {
        assert_eq!(suggest("fig:forecats", ["fig:forecast", "fig:loss"]), Some("fig:forecast"));
        assert_eq!(suggest("zzzz", ["fig:forecast"]), None);
    }
}

#[cfg(test)]
mod cap {
    use super::*;

    #[test]
    fn an_error_after_many_warnings_is_kept() {
        let d = Diags::default();
        for _ in 0..800 {
            d.push(Diagnostic::warning("N900", "w"));
        }
        d.push(Diagnostic::error("N104", "no label"));
        assert!(d.has_errors());
        let v = d.take();
        assert!(v.iter().any(|x| x.code == "N104"));
        assert!(v.iter().any(|x| x.code == "N199" && x.message.starts_with("300 more")));
        // Taking starts over: the next build is judged on its own.
        assert!(!d.has_errors());
        d.push(Diagnostic::warning("N900", "w"));
        assert!(!d.has_errors() && d.take().len() == 1);
    }

    #[test]
    fn a_dropped_error_is_reported_as_an_error() {
        let d = Diags::default();
        for _ in 0..=MAX_ERRORS {
            d.push(Diagnostic::error("N104", "e"));
        }
        let v = d.take();
        assert!(v.iter().any(|x| x.code == "N199" && x.severity == Severity::Error));
    }
}
