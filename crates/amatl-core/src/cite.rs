//! Citations through hayagriva and its bundled CSL styles. No network.

use crate::ir::{BibItem, Inline};
use hayagriva::citationberg::{taxonomy::Locator, FontStyle, FontVariant, FontWeight, LocaleCode, VerticalAlign};
use hayagriva::{
    archive::{locales, ArchivedStyle},
    BibliographyDriver, BibliographyRequest, CitationItem, CitationRequest, CitePurpose, ElemChild, ElemChildren, Library,
    LocatorPayload, SpecificLocator,
};

/// Style names authors write, and the CSL style each one uses.
pub const STYLES: &[(&str, &str)] = &[
    ("author-date", "chicago-author-date"),
    ("chicago-author-date", "chicago-author-date"),
    ("apa", "apa"),
    ("numeric", "ieee"),
    ("ieee", "ieee"),
    ("nature", "nature"),
    ("mla", "modern-language-association"),
    ("american-physics-society", "american-physics-society"),
];

/// One cited work inside a bracket.
#[derive(Debug, Clone, PartialEq)]
pub struct Cited {
    pub key: String,
    /// Kind and value, such as ("page", "4").
    pub locator: Option<(String, String)>,
    /// `-@key`: the year without the author.
    pub suppress_author: bool,
}

pub fn load(text: &str) -> Result<Library, String> {
    hayagriva::io::from_biblatex_str(text).map_err(|errs| {
        let at = match &errs[0] {
            hayagriva::io::BibLaTeXError::Parse(p) => format!(" near byte {}", p.span.start),
            hayagriva::io::BibLaTeXError::Type(t) => format!(" near byte {}", t.span.start),
        };
        format!("the bibliography has a mistake{at}: {}", errs[0])
    })
}

/// Split a locator such as `p. 4` or `ch. 3`.
pub fn locator(s: &str) -> Option<(String, String)> {
    let s = s.trim();
    for (pre, kind) in [
        ("pp.", "page"),
        ("p.", "page"),
        ("ch.", "chapter"),
        ("sec.", "section"),
        ("§", "section"),
        ("fig.", "figure"),
        ("eq.", "equation"),
        ("para.", "paragraph"),
        ("vol.", "volume"),
        ("l.", "line"),
    ] {
        if let Some(v) = s.strip_prefix(pre) {
            let v = v.trim();
            if !v.is_empty() {
                return Some((kind.to_string(), v.to_string()));
            }
        }
    }
    None
}

fn loc_kind(k: &str) -> Locator {
    match k {
        "chapter" => Locator::Chapter,
        "section" => Locator::Section,
        "figure" => Locator::Figure,
        "equation" => Locator::Equation,
        "paragraph" => Locator::Paragraph,
        "volume" => Locator::Volume,
        "line" => Locator::Line,
        _ => Locator::Page,
    }
}

pub struct Output {
    pub citations: Vec<Vec<Inline>>,
    pub bibliography: Vec<BibItem>,
    pub numeric: bool,
}

/// Render every citation in document order, then the bibliography of the
/// works cited. Keys must already be checked against the library.
pub fn render(lib: &Library, style: &str, language: &str, groups: &[Vec<Cited>]) -> Result<Output, String> {
    let csl = STYLES.iter().find(|s| s.0 == style).map_or("chicago-author-date", |s| s.1);
    let archived = ArchivedStyle::by_name(csl).ok_or("missing style")?;
    let hayagriva::citationberg::Style::Independent(ind) = archived.get() else {
        return Err("style is not independent".into());
    };
    let locales = locales();
    let locale = Some(LocaleCode(language.to_string()));
    let mut driver = BibliographyDriver::new();
    for g in groups {
        let items = g
            .iter()
            .map(|c| {
                let entry = lib.get(&c.key).expect("checked");
                let loc = c.locator.as_ref().map(|(k, v)| SpecificLocator(loc_kind(k), LocatorPayload::Str(v)));
                let purpose = c.suppress_author.then_some(CitePurpose::Year);
                CitationItem::new(entry, loc, None, false, purpose)
            })
            .collect();
        driver.citation(CitationRequest::new(items, &ind, locale.clone(), &locales, None));
    }
    let r = driver.finish(BibliographyRequest::new(&ind, locale, &locales));
    let citations = r
        .citations
        .iter()
        .zip(groups)
        .map(|(c, g)| {
            let mut v = inlines(&c.citation);
            // A year-only citation drops its locator in hayagriva; put it
            // back so `[-@key, p. 4]` reads "2013, 4".
            if let [Cited { suppress_author: true, locator: Some((kind, at)), .. }] = g.as_slice() {
                let at = match kind.as_str() {
                    "page" => at.clone(),
                    "chapter" => format!("chap. {at}"),
                    "section" => format!("sec. {at}"),
                    "figure" => format!("fig. {at}"),
                    k => format!("{k} {at}"),
                };
                v.push(Inline::Text(format!(", {at}")));
            }
            v
        })
        .collect();
    let (bibliography, numeric) = match r.bibliography {
        Some(b) => (
            b.items
                .iter()
                .map(|i| BibItem {
                    key: i.key.clone(),
                    first_field: i.first_field.as_ref().map(|f| inlines(&ElemChildren(vec![f.clone()]))).unwrap_or_default(),
                    content: tidy(inlines(&i.content), language),
                })
                .collect(),
            b.second_field_align.is_some(),
        ),
        None => (vec![], false),
    };
    Ok(Output { citations, bibliography, numeric })
}

fn inlines(c: &ElemChildren) -> Vec<Inline> {
    let mut out = vec![];
    for ch in &c.0 {
        match ch {
            ElemChild::Text(f) => {
                let mut v = Inline::Text(f.text.clone());
                let fm = f.formatting;
                if fm.font_style == FontStyle::Italic {
                    v = Inline::Emph(vec![v]);
                }
                if fm.font_weight == FontWeight::Bold {
                    v = Inline::Strong(vec![v]);
                }
                if fm.font_variant == FontVariant::SmallCaps {
                    v = Inline::SmallCaps(vec![v]);
                }
                if fm.vertical_align == VerticalAlign::Sup {
                    v = Inline::Sup(vec![v]);
                }
                out.push(v);
            }
            ElemChild::Elem(e) => out.extend(inlines(&e.children)),
            ElemChild::Markup(s) => out.push(Inline::Text(s.clone())),
            ElemChild::Link { text, url } => {
                let body = vec![Inline::Text(text.text.clone())];
                match crate::esc::safe_href(url) {
                    Some(href) => out.push(Inline::Link { href, body }),
                    None => out.extend(body),
                }
            }
            ElemChild::Transparent { .. } => {}
        }
    }
    // Merge adjacent text for tidy output.
    let mut merged: Vec<Inline> = vec![];
    for i in out {
        match (merged.last_mut(), i) {
            (Some(Inline::Text(a)), Inline::Text(b)) => a.push_str(&b),
            (_, i) => merged.push(i),
        }
    }
    merged
}

/// hayagriva 0.10 leaves a space before the colon that joins a volume to
/// its pages ("53 : 370"). English typesetting has no space there; French
/// does, so French is left alone.
fn tidy(mut v: Vec<Inline>, language: &str) -> Vec<Inline> {
    if language.starts_with("fr") {
        return v;
    }
    for i in &mut v {
        if let Inline::Text(t) = i {
            while t.contains("  ") {
                *t = t.replace("  ", " ");
            }
            *t = t.replace(" : ", ": ");
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::plain;

    const BIB: &str = r#"@article{gelman2013,
  author = {Gelman, Andrew and Carlin, John},
  title = {Bayesian Data Analysis},
  journal = {Journal of Examples},
  year = {2013},
  volume = {4},
  pages = {1--20}
}
@book{mackay2003,
  author = {MacKay, David J. C.},
  title = {Information Theory, Inference, and Learning Algorithms},
  publisher = {Cambridge University Press},
  year = {2003}
}"#;

    #[test]
    fn every_style_renders() {
        let lib = load(BIB).unwrap();
        let g = vec![
            vec![Cited { key: "gelman2013".into(), locator: Some(("page".into(), "4".into())), suppress_author: false }],
            vec![Cited { key: "mackay2003".into(), locator: None, suppress_author: true }],
        ];
        for (name, _) in STYLES {
            let o = render(&lib, name, "en", &g).unwrap();
            assert_eq!(o.citations.len(), 2, "{name}");
            assert_eq!(o.bibliography.len(), 2, "{name}");
            assert!(!plain(&o.citations[0]).is_empty(), "{name}");
        }
        let o = render(&lib, "author-date", "en", &g).unwrap();
        assert!(plain(&o.citations[0]).contains("Gelman"), "{:?}", o.citations[0]);
        assert!(!plain(&o.citations[1]).contains("MacKay"), "{:?}", o.citations[1]);
        assert!(render(&lib, "numeric", "en", &g).unwrap().numeric);
    }

    #[test]
    fn volume_and_pages_join_without_a_space() {
        let lib = load("@article{b, author = {Bayes, Thomas}, title = {An Essay}, journal = {Phil. Trans.}, volume = {53}, pages = {370--418}, year = {1763}}").unwrap();
        let g = vec![vec![Cited { key: "b".into(), locator: None, suppress_author: false }]];
        let o = render(&lib, "chicago-author-date", "en", &g).unwrap();
        let t = plain(&o.bibliography[0].content);
        assert!(t.contains("53: 370"), "{t:?}");
    }

    #[test]
    fn year_only_citations_keep_their_locator() {
        let lib = load(BIB).unwrap();
        let g = vec![
            vec![Cited { key: "gelman2013".into(), locator: Some(("page".into(), "4".into())), suppress_author: true }],
            vec![Cited { key: "gelman2013".into(), locator: Some(("chapter".into(), "7".into())), suppress_author: true }],
        ];
        let o = render(&lib, "author-date", "en", &g).unwrap();
        assert_eq!(plain(&o.citations[0]), "2013, 4");
        assert_eq!(plain(&o.citations[1]), "2013, chap. 7");
    }

    #[test]
    fn bad_bibtex_is_an_error() {
        assert!(load("@article{x, title = {unclosed").is_err());
    }

    #[test]
    fn locators() {
        assert_eq!(locator("p. 4"), Some(("page".into(), "4".into())));
        assert_eq!(locator("ch. 3"), Some(("chapter".into(), "3".into())));
        assert_eq!(locator("whatever"), None);
    }
}
