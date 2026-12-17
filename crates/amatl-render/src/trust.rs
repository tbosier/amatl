//! What the files give away, and what they must not lose. Each test goes from
//! source text to the finished output.

use crate::tests::unzip;
use amatl_core::assets::Loader;
use amatl_core::{Diagnostic, Diags, Document};
use std::path::Path;

struct Files(&'static [(&'static str, &'static str)]);

impl Loader for Files {
    fn read(&self, p: &Path) -> Result<Vec<u8>, String> {
        self.0.iter().find(|f| Path::new(f.0) == p).map(|f| f.1.as_bytes().to_vec()).ok_or("not found".into())
    }
}

fn compile(t: &str, files: &'static [(&'static str, &'static str)]) -> (Document, Vec<Diagnostic>) {
    let d = Diags::default();
    let doc = amatl_core::compile(t, &Files(files), None, &d);
    (doc, d.take())
}

fn clean(t: &str, files: &'static [(&'static str, &'static str)]) -> Document {
    let (doc, diags) = compile(t, files);
    assert!(diags.is_empty(), "{diags:?}");
    doc
}

/// Everything that goes into each output, uncompressed: the page, the parts
/// of the PowerPoint package, and the source and files the PDF is set from.
fn outputs(doc: &Document) -> Vec<(String, String)> {
    let mut out = vec![("html".to_string(), crate::html::render(doc))];
    let (src, files, _) = crate::pdf::source(doc);
    out.push(("pdf".into(), src));
    out.extend(files.into_iter().map(|(n, b)| (format!("pdf{n}"), String::from_utf8_lossy(&b).into_owned())));
    if doc.meta.kind == amatl_core::meta::Kind::Deck {
        let (bytes, _) = crate::pptx::pptx(doc).unwrap();
        out.extend(unzip(&bytes).into_iter().map(|(n, b)| (format!("pptx/{n}"), b)));
    }
    out
}

fn holding(doc: &Document, needle: &str) -> Vec<String> {
    outputs(doc).into_iter().filter(|(_, b)| b.contains(needle)).map(|(n, _)| n).collect()
}

#[test]
fn columns_a_chart_does_not_use_stay_out_of_every_output() {
    const LONG: &str = "day,SECRETCOL,group,rate,lo,hi\n1,SECRETVAL,A,2,1,3\n2,SECRETVAL,A,4,3,5\n1,SECRETVAL,B,3,2,4\n2,SECRETVAL,B,5,4,6\n";
    const WIDE: &str = "k,SECRETCOL,v\na,SECRETVAL,11\nb,SECRETVAL,13\n";
    let files: &[(&str, &str)] = &[("long.csv", LONG), ("wide.csv", WIDE)];
    let deck = "---\nkind: deck\n---\n\n# One\n\n::: chart {type=line data=long.csv x=day y=rate series=group low=lo high=hi}\n:::\n\n---\n\n# Two\n\n::: chart {type=bar data=wide.csv x=k y=v}\n:::\n\n---\n\n# Three\n\n::: chart {type=scatter x=a y=b}\n| a | SECRETCOL | b |\n|---|---|---|\n| 1 | SECRETVAL | 2 |\n| 2 | SECRETVAL | 3 |\n:::\n";
    for t in [deck.to_string(), deck.replace("kind: deck", "kind: paper")] {
        let doc = clean(&t, files);
        for secret in ["SECRETCOL", "SECRETVAL"] {
            assert_eq!(holding(&doc, secret), Vec::<String>::new());
        }
        // The plotted columns are all still in the data table.
        let h = crate::html::render(&doc);
        for c in ["day", "group", "rate", "lo", "hi", "k", "v"] {
            assert!(h.contains(&format!(">{c}</th>")), "{c}");
        }
    }
}

/// A heatmap or a chart with series= plots one column even when y= is left
/// out; the others were never drawn.
#[test]
fn columns_dropped_by_default_stay_out_too() {
    let files: &[(&str, &str)] = &[("d.csv", "x,s,v,SECRETCOL\n1,a,2,7\n2,a,3,8\n")];
    let doc = clean("---\nkind: deck\n---\n\n# One\n\n::: chart {data=d.csv x=x series=s}\n:::\n", files);
    assert_eq!(holding(&doc, "SECRETCOL"), Vec::<String>::new());
}

const TALK: &str = "---\nkind: deck\ntitle: T\nbibliography: refs.bib\n---\n\n# One\n\nShown.\n\n::: notes\nSECRETNOTE with a source [@mackay2003].\n\n- SECRETITEM\n:::\n\n---\n\n# Two\n\n:::: note\n::: reveal\nLater.\n:::\n::: notes\nSECRETNESTED\n:::\n::::\n";
const BIB: &[(&str, &str)] = &[("refs.bib", "@book{mackay2003, author={MacKay, David}, title={Information Theory}, year={2003}, publisher={CUP}}")];

#[test]
fn notes_travel_in_the_files_unless_turned_off() {
    let on = clean(TALK, BIB);
    for s in ["SECRETNOTE", "SECRETITEM", "SECRETNESTED"] {
        let at = holding(&on, s);
        assert!(at.contains(&"html".to_string()), "{s}: {at:?}");
        // In PowerPoint they are in the notes, and nowhere on a slide.
        assert!(at.iter().all(|n| n == "html" || n.starts_with("pptx/ppt/notesSlides/")) && at.len() > 1, "{s}: {at:?}");
    }
    let off = clean(&TALK.replace("kind: deck", "kind: deck\nnotes: false"), BIB);
    for s in ["SECRET", "MacKay"] {
        assert_eq!(holding(&off, s), Vec::<String>::new());
    }
    let (pptx, _) = crate::pptx::pptx(&off).unwrap();
    assert!(unzip(&pptx).keys().all(|k| !k.contains("notes")));
    let h = crate::html::render(&off);
    for part in ["<template class=\"slide-notes-src\"", "<details class=\"slide-notes\"", "class=\"notes-panel\"", "class=\"shownotes\""] {
        assert!(!h.contains(part), "{part}");
        assert!(crate::html::render(&on).contains(part), "{part}");
    }
}
