//! Front matter: plain data, strictly checked.

use crate::diag::{suggest, Diagnostic, Diags};
use crate::math::macros::{self, Macros};
use crate::theme::{self, Ink};
use serde_yaml_ng::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Paper,
    Report,
    Book,
    Notes,
    Deck,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Author {
    pub name: String,
    pub affiliation: String,
    pub email: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    A4,
    Letter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Numbering {
    /// Headings unnumbered, everything else 1, 2, 3.
    None,
    /// Headings numbered, everything else 1, 2, 3.
    Global,
    /// Headings numbered, equations and figures 2.1, 2.2.
    Section,
}

#[derive(Debug, Clone)]
pub struct Meta {
    pub title: String,
    pub subtitle: String,
    pub authors: Vec<Author>,
    pub date: String,
    pub language: String,
    pub kind: Kind,
    pub theme: String,
    pub ink: Ink,
    pub page: Page,
    pub numbering: Numbering,
    pub toc: bool,
    pub cover: bool,
    pub title_slide: bool,
    pub bibliography: Option<String>,
    /// Where `bibliography:` is written, for problems with the file.
    pub bibliography_span: Option<crate::diag::Span>,
    pub citation_style: String,
    pub four_by_three: bool,
    pub pptx_safe_fonts: bool,
    /// False leaves speaker notes out of every output.
    pub notes: bool,
    pub keywords: Vec<String>,
    /// The author's own math commands.
    pub macros: Macros,
}

impl Meta {
    /// The footer number of the first authored slide: 2 when a title slide
    /// comes before it.
    pub fn first_slide_number(&self) -> usize {
        1 + usize::from(self.title_slide && !self.title.is_empty())
    }
}

impl Default for Meta {
    fn default() -> Self {
        Meta {
            title: String::new(),
            subtitle: String::new(),
            authors: vec![],
            date: String::new(),
            language: "en".into(),
            kind: Kind::Paper,
            theme: "monograph".into(),
            ink: theme::ink("texotli").unwrap(),
            page: Page::A4,
            numbering: Numbering::Global,
            toc: false,
            cover: false,
            title_slide: true,
            bibliography: None,
            bibliography_span: None,
            citation_style: "author-date".into(),
            four_by_three: false,
            pptx_safe_fonts: false,
            notes: true,
            keywords: vec![],
            macros: Macros::default(),
        }
    }
}

const KEYS: &[&str] = &[
    "title", "subtitle", "author", "date", "language", "kind", "theme", "ink", "page", "numbering", "toc", "cover",
    "title-slide", "bibliography", "citation-style", "aspect", "pptx-fonts", "notes", "keywords", "macros",
];

/// Split `---` front matter from the body. Returns (yaml range, body offset).
pub fn split(text: &str) -> Option<(std::ops::Range<usize>, usize)> {
    let start = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let rest = &text[start..];
    let first = rest.lines().next()?;
    if first.trim_end() != "---" {
        return None;
    }
    let body = start + rest.find('\n')? + 1;
    let mut pos = body;
    for line in text[body..].split_inclusive('\n') {
        if line.trim_end() == "---" {
            return Some((body..pos, pos + line.len()));
        }
        pos += line.len();
    }
    None
}

pub fn parse(text: &str, range: std::ops::Range<usize>, theme_override: Option<&str>, diags: &Diags) -> Meta {
    let mut m = Meta::default();
    let yaml = &text[range.clone()];
    let locate = |key: &str| -> std::ops::Range<usize> {
        let mut pos = range.start;
        for line in yaml.split_inclusive('\n') {
            let t = line.trim_start();
            let k = t.strip_prefix(['"', '\'']).unwrap_or(t);
            if k.strip_prefix(key).is_some_and(|r| r.trim_start_matches(['"', '\'']).trim_start().starts_with(':')) {
                let lead = line.len() - line.trim_start().len();
                return pos + lead..pos + line.trim_end().len();
            }
            pos += line.len();
        }
        range.start..range.start + 1
    };
    if yaml.len() > 64 * 1024 {
        diags.push(Diagnostic::error("N201", "front matter is larger than 64 KB").at(range.start..range.start + 3));
        return m;
    }
    let region = block(text, &range, "macros");
    let preamble = region.as_ref().filter(|r| r.0.starts_with(['|', '>'])).map(|r| r.1.clone());
    // Anchors, aliases and tags have no place in plain metadata.
    let mut pos = range.start;
    for line in yaml.split_inclusive('\n') {
        if preamble.as_ref().is_some_and(|r| r.contains(&pos)) {
            pos += line.len();
            continue;
        }
        let body = line.trim();
        let value = body.split_once(':').map_or(body, |x| x.1).trim().trim_start_matches("- ");
        if value.starts_with(['&', '*', '!']) {
            diags.push(
                Diagnostic::error("N202", "front matter is plain data: YAML anchors, aliases and tags are not allowed")
                    .at(pos..pos + line.trim_end().len())
                    .help("if the value starts with one of these characters, put it in quotes"),
            );
            m.macros = if region.is_some() { Macros::unread() } else { Macros::default() };
            return m;
        }
        pos += line.len();
    }
    let value: Value = match serde_yaml_ng::from_str(yaml) {
        Ok(v) => v,
        Err(e) => {
            let at = e.location().map_or(0, |l| l.index().min(yaml.len()));
            if region.is_some() {
                m.macros = Macros::unread();
            }
            diags.push(
                Diagnostic::error("N203", format!("front matter is not valid YAML: {e}"))
                    .at(range.start + at..range.start + at + 1)
                    .help(if e.to_string().contains("duplicate") {
                        "give each key once"
                    } else if region.is_some_and(|r| (r.1.start..=r.1.end).contains(&(range.start + at))) {
                        macros::QUOTE
                    } else {
                        "values that contain a colon need quotes, for example  title: \"Part 1: Results\""
                    }),
            );
            return m;
        }
    };
    let map = match value {
        Value::Mapping(map) => map,
        Value::Null => Default::default(),
        _ => {
            diags.push(Diagnostic::error("N203", "front matter must be a list of key: value lines").at(range));
            return m;
        }
    };
    let mut theme_set = false;
    let mut ink_set = false;
    for (k, v) in &map {
        let Some(key) = k.as_str() else {
            diags.push(Diagnostic::error("N204", "front matter keys must be words").at(range.clone()));
            continue;
        };
        let span = locate(key);
        let bad = |want: &str| {
            diags.push(
                Diagnostic::error("N205", format!("`{key}` should be {want}")).at(span.clone()),
            );
        };
        macro_rules! text {
            () => {
                match scalar(v) {
                    Some(s) => s,
                    None => {
                        bad("text");
                        continue;
                    }
                }
            };
        }
        macro_rules! flag {
            () => {
                match v {
                    Value::Bool(b) => *b,
                    _ => {
                        bad("true or false");
                        continue;
                    }
                }
            };
        }
        // Read from the source: in double quotes, YAML itself takes the
        // backslash of `\alpha` for an escape.
        let raw = text.get(span.clone()).and_then(|l| l.split_once(':')).map_or("", |l| l.1);
        // A comment is not part of the value, unless the value is quoted.
        let raw = if raw.contains(['"', '\'']) { raw } else { raw.split(" #").next().unwrap_or("") };
        let math = || crate::parse::has_math(raw) || v.as_str().is_some_and(crate::parse::has_math);
        if matches!(key, "title" | "subtitle") && math() {
            diags.push(
                Diagnostic::warning("N125", format!("math in `{key}` prints as typed"))
                    .at(span.clone())
                    .help("this is plain text; write \u{3b1} for $\\alpha$"),
            );
        }
        match key {
            "title" => m.title = text!(),
            "subtitle" => m.subtitle = text!(),
            "date" => m.date = text!(),
            "language" => m.language = text!(),
            "author" => m.authors = authors(v, &bad),
            "kind" => {
                m.kind = match text!().as_str() {
                    "paper" => Kind::Paper,
                    "report" => Kind::Report,
                    "book" => Kind::Book,
                    "notes" => Kind::Notes,
                    "deck" => Kind::Deck,
                    _ => {
                        bad("one of paper, report, book, notes or deck");
                        continue;
                    }
                }
            }
            "theme" => {
                let t = text!();
                if theme::exists(&t) {
                    m.theme = t;
                    theme_set = true;
                } else {
                    bad(&format!("one of {}", theme::NAMES.join(", ")));
                }
            }
            "ink" => {
                let t = text!();
                match theme::ink(&t) {
                    Ok(i) => {
                        m.ink = i;
                        ink_set = true;
                    }
                    Err(e) => bad(&e),
                }
            }
            "page" => {
                m.page = match text!().as_str() {
                    "a4" => Page::A4,
                    "letter" => Page::Letter,
                    _ => {
                        bad("a4 or letter");
                        continue;
                    }
                }
            }
            "numbering" => {
                m.numbering = match text!().as_str() {
                    "none" => Numbering::None,
                    "global" => Numbering::Global,
                    "section" => Numbering::Section,
                    _ => {
                        bad("none, global or section");
                        continue;
                    }
                }
            }
            "toc" => m.toc = flag!(),
            "cover" => m.cover = flag!(),
            "title-slide" => m.title_slide = flag!(),
            "notes" => m.notes = flag!(),
            "bibliography" => {
                m.bibliography = Some(text!());
                m.bibliography_span = Some(span.clone());
            }
            "citation-style" => {
                let t = text!();
                if crate::cite::STYLES.iter().any(|(n, _)| *n == t) {
                    m.citation_style = t;
                } else {
                    let names: Vec<_> = crate::cite::STYLES.iter().map(|s| s.0).collect();
                    bad(&format!("one of {}", names.join(", ")));
                }
            }
            "aspect" => {
                m.four_by_three = match text!().as_str() {
                    "16:9" => false,
                    "4:3" => true,
                    _ => {
                        bad("\"16:9\" or \"4:3\" (with quotes)");
                        continue;
                    }
                }
            }
            "pptx-fonts" => {
                m.pptx_safe_fonts = match text!().as_str() {
                    "theme" => false,
                    "safe" => true,
                    _ => {
                        bad("theme or safe");
                        continue;
                    }
                }
            }
            "keywords" => match v {
                Value::Sequence(s) => m.keywords = s.iter().filter_map(scalar).collect(),
                _ => m.keywords = text!().split(',').map(|s| s.trim().to_string()).collect(),
            },
            "macros" => {
                let (head, region) = region.clone().unwrap_or((String::new(), span.clone()));
                let (found, problems) = match v {
                    Value::String(_) if preamble.is_some() => macros::from_preamble(text, region),
                    Value::Mapping(map) if head.is_empty() || head.starts_with('#') => {
                        let entries: Vec<_> = map
                            .iter()
                            .map(|(k, v)| (k.as_str().map_or_else(|| scalar(k).unwrap_or_default(), str::to_string), v.as_str().map(str::to_string)))
                            .collect();
                        macros::from_map(&entries, text, region)
                    }
                    Value::Null => continue,
                    _ => {
                        m.macros = Macros::unread();
                        diags.push(
                            Diagnostic::error("N207", "`macros` should be a list of definitions, one to a line").at(span).help(
                                "write  \\N: \\mathbb{N}  on an indented line under macros:, or  macros: |  with \\newcommand lines under it",
                            ),
                        );
                        continue;
                    }
                };
                m.macros = found;
                for p in problems {
                    let d = Diagnostic::error("N207", p.message).at(p.span);
                    diags.push(match p.help {
                        Some(h) => d.help(h),
                        None => d,
                    });
                }
            }
            _ => {
                let mut d = Diagnostic::warning("N206", format!("unknown front matter key `{key}`")).at(span);
                if let Some(s) = suggest(key, KEYS.iter().copied()) {
                    d = d.help(format!("did you mean `{s}`?"));
                }
                diags.push(d);
            }
        }
    }
    if let Some(t) = theme_override {
        m.theme = t.to_string();
        theme_set = true;
    }
    if !theme_set {
        m.theme = theme::default_for(m.kind).into();
    }
    if !ink_set {
        m.ink = theme::default_ink(&m.theme);
    }
    if !map.contains_key("cover") {
        m.cover = matches!(m.kind, Kind::Report | Kind::Book);
    }
    if !map.contains_key("toc") {
        m.toc = matches!(m.kind, Kind::Report | Kind::Book);
    }
    m
}

/// The indented lines under a top-level key: what follows the colon on the
/// key's own line, and where the lines are.
fn block(text: &str, range: &std::ops::Range<usize>, key: &str) -> Option<(String, std::ops::Range<usize>)> {
    let mut pos = range.start;
    let mut found: Option<(String, std::ops::Range<usize>)> = None;
    for line in text[range.clone()].split_inclusive('\n') {
        let start = pos;
        pos += line.len();
        match &mut found {
            // YAML lets a comment sit at the margin inside the block.
            Some(_) if !line.trim().is_empty() && !line.starts_with([' ', '\t', '#']) => break,
            Some((_, r)) => r.end = pos,
            None => {
                if let Some(head) = line.strip_prefix(key).and_then(|l| l.trim_start().strip_prefix(':')) {
                    found = Some((head.trim().to_string(), start + line.len()..pos));
                }
            }
        }
    }
    found
}

fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn authors(v: &Value, bad: &dyn Fn(&str)) -> Vec<Author> {
    let one = |v: &Value| -> Option<Author> {
        match v {
            Value::Mapping(m) => {
                let mut a = Author::default();
                for (k, v) in m {
                    match (k.as_str(), scalar(v)) {
                        (Some("name"), Some(s)) => a.name = s,
                        (Some("affiliation"), Some(s)) => a.affiliation = s,
                        (Some("email"), Some(s)) => a.email = s,
                        _ => bad("made of name, affiliation and email"),
                    }
                }
                Some(a)
            }
            v => scalar(v).map(|name| Author { name, ..Default::default() }),
        }
    };
    match v {
        Value::Sequence(s) => s.iter().filter_map(one).collect(),
        v => one(v).into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(y: &str) -> (Meta, Vec<Diagnostic>) {
        let d = Diags::default();
        let t = format!("---\n{y}\n---\nbody");
        let (r, _) = split(&t).unwrap();
        let m = parse(&t, r, None, &d);
        (m, d.take())
    }

    #[test]
    fn scalar_author_is_enough() {
        let (m, d) = p("title: Hi\nauthor: Ada Lovelace");
        assert!(d.is_empty());
        assert_eq!(m.authors[0].name, "Ada Lovelace");
        assert_eq!(m.theme, "monograph");
    }

    #[test]
    fn deck_defaults_to_lecture() {
        assert_eq!(p("kind: deck").0.theme, "lecture");
    }

    #[test]
    fn rejects_tags_aliases_and_duplicates() {
        for y in ["title: !!python/object x", "title: &a x", "title: *a", "title: a\ntitle: b"] {
            assert!(p(y).1.iter().any(|d| d.severity == crate::diag::Severity::Error), "{y}");
        }
    }

    #[test]
    fn unknown_key_suggests() {
        let (_, d) = p("titel: x");
        assert_eq!(d[0].help.as_deref(), Some("did you mean `title`?"));
    }

    /// What YAML really does to a definition, form by form.
    #[test]
    fn macros_in_every_kind_of_yaml_text() {
        for (line, tex, want) in [
            (r"\N: \mathbb{N}", r"\N", "ℕ"),
            (r"\N: \mathbb{N}  # the naturals", r"\N", "ℕ"),
            ("# a comment at the margin\n  \\N: \\mathbb{N}", r"\N", "ℕ"),
            (r"\norm: \|#1\|", r"\norm{x}", "‖x‖"),
            (r"\set: '\{ #1 \}'", r"\set{x}", "{x}"),
            (r#"\set: "\\{ #1 \\}""#, r"\set{x}", "{x}"),
            (r"\abs: '|#1|'", r"\abs{x}", "|x|"),
            (r"\defeq: \mathrel{:=}", r"a \defeq b", "a := b"),
            (r"\D: '#1'''", r"\D{f}", "f^′"),
            // The highest argument says how many; a lower one may go unused.
            (r"\second: '#2'", r"\second{a}{b} c", "bc"),
        ] {
            let (m, d) = p(&format!("macros:\n  {line}\ntitle: T"));
            assert!(d.is_empty(), "{line}: {d:?}");
            assert_eq!(m.title, "T");
            assert_eq!(crate::math::parse_with(tex, &m.macros).unwrap().plain(), want, "{line}");
        }
        for (line, want) in [
            (r"\set: \{ #1 \}", "comment"),
            ("# notation\n  \\no: \"\\neg\"", "escape"),
            (r"\id: #1", "comment"),
            (r"\abs: |#1|", "sign of its own"),
            (r#"\N: "\mathbb{N}""#, "not valid YAML"),
            (r#"\t: "\theta""#, "escape"),
            (r#""\N": \mathbb{N}"#, "escape"),
            (r"\x: {\mathbb N}", "not plain text"),
            (r"\two: 2", "not plain text"),
            (r"\x:", "not plain text"),
            (r"\N: \\mathbb{N}", "line break"),
            (r"N: \mathbb{N}", "start with a backslash"),
            (r"\set{#1}: x", "not a macro name"),
            (r"\alpha: x", "already a command"),
            (r"\f: \f x", "uses itself"),
        ] {
            // A use of the macro adds no second error.
            let key = line.split(':').next().unwrap().trim_matches('"');
            let name: String = key.trim_start_matches('\\').chars().take_while(char::is_ascii_alphabetic).collect();
            let t = format!("---\nmacros:\n  {line}\n---\n$\\{name} x$\n");
            let errs = crate::compile_errors(&t);
            assert_eq!(errs.len(), 1, "{line}: {errs:?}");
            let d = &errs[0];
            assert!(d.message.contains(want), "{line}: {d:?}");
            let help = d.help.as_deref().unwrap_or("");
            assert!(d.code == "N207" || help.contains("single quotes"), "{line}: {d:?}");
            let at = d.span.clone().unwrap();
            assert!(t[..at.start].lines().count() <= 4 && at.start >= 12, "{line}: {d:?}");
        }
        assert_eq!(crate::compile_errors("---\nmacros: {\\a: x}\n---\n$\\a$\n").len(), 1);
    }

    #[test]
    fn macros_as_preamble_lines() {
        let t = "macros: |\n  % notation: *, & and !\n  \\newcommand{\\N}{\\mathbb{N}} % naturals\n  \\DeclareMathOperator{\\cl}{cl}\n\n  \\renewcommand{\\phi}{\\varphi}\n  \\newcommand{\\st}{\\colon *}\nkind: notes";
        let (m, d) = p(t);
        assert!(d.is_empty(), "{d:?}");
        assert_eq!(m.kind, Kind::Notes);
        assert_eq!(crate::math::parse_with(r"\cl\N \phi", &m.macros).unwrap().plain(), "cl ℕφ");
        let (_, d) = p("title: x\nmacros: |\n  \\newcommand{\\N}{\\mathbb{N}}\n  \\usepackage{tikz}\n");
        assert_eq!(d.len(), 1);
        let at = d[0].span.clone().unwrap();
        assert_eq!(&format!("---\n{}", "title: x\nmacros: |\n  \\newcommand{\\N}{\\mathbb{N}}\n  \\usepackage{tikz}\n")[at], r"\usepackage{tikz}");
    }

    #[test]
    fn no_front_matter_is_fine() {
        assert!(split("# Hello\n").is_none());
        assert!(split("---\nnever closed\n").is_none());
    }
}
