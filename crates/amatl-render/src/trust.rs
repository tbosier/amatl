//! What the files give away, and what they must not lose. Each test goes from
//! source text to the finished output.

use crate::tests::unzip;
use amatl_core::assets::Loader;
use amatl_core::{Diagnostic, Diags, Document};
use std::path::Path;

struct Files(&'static [(&'static str, &'static str)]);

impl Loader for Files {
    fn read(&self, p: &Path) -> Result<Vec<u8>, amatl_core::assets::AssetError> {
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
    let (src, files, _, _) = crate::pdf::source(doc);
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

/// Text of the main part of the page, without tags. Formulas keep the TeX
/// that travels with them.
fn page_text(doc: &Document) -> String {
    let h = crate::html::render(doc);
    let main = &h[h.find("<main").unwrap()..h.find("</main>").unwrap()];
    let mut out = String::new();
    let mut tag = false;
    for c in main.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out
}

/// The slice of source each diagnostic points at.
fn pointed<'a>(t: &'a str, diags: &[Diagnostic]) -> Vec<(&'static str, &'a str)> {
    diags.iter().map(|d| (d.code, d.span.clone().map_or("", |s| &t[s]))).collect()
}

#[test]
fn quoted_options_keep_their_backslashes() {
    let t = "::: theorem {title=\"é \\\"On\\\" $\\alpha$ and $\\begin{pmatrix} 1 \\\\ 2 \\end{pmatrix}$ and $5\\% + x_{\\alpha}$\"}\nT\n:::\n\n::: note {title=\"1. C:\\dir, 50\\% and \\ end\"}\nT\n:::\n\n::: chart {x=k y=v caption=\"At $\\beta$\" alt=\"a\\b \\\\ \\\"c\\\"\"}\n| k | v |\n|---|---|\n| 1 | 2 |\n:::\n";
    let doc = clean(t, &[]);
    let p = page_text(&doc);
    for want in ["é “On” ", "α", "\\begin{pmatrix} 1 \\\\ 2 \\end{pmatrix}", "1. C:\\dir, 50% and \\ end", "β", "a\\b \\\\ \"c\""] {
        assert!(p.contains(want), "{want}: {p}");
    }
    assert!(!p.contains("alpha$") && !p.contains(" alpha"), "{p}");
    let (pdf, _, _, _) = crate::pdf::source(&doc);
    assert!(pdf.contains("alpha") || pdf.contains('α') || pdf.contains('𝛼'), "{pdf}");
}

#[test]
fn bad_math_in_a_title_is_an_error_at_its_place() {
    let t = "::: theorem {title=\"é \\\"q\\\" $x + \\nope$\"}\nT\n:::\n\n::: chart {x=k y=v caption=\"a \\\"b\\\" $\\nope$\"}\n| k | v |\n|---|---|\n| 1 | 2 |\n:::\n\nA.[^n]\n\n[^n]: One\n    two $\\nope$\n";
    let (_, diags) = compile(t, &[]);
    assert_eq!(pointed(t, &diags), vec![("N302", "\\nope"); 3]);
}

#[test]
fn math_in_plain_text_is_called_out() {
    let t = "---\ntitle: \"On $\\alpha$\"\n---\n\n::: chart {x=k y=v title=\"Cost ($) and price ($)\" y-label=\"$\\alpha$\"}\n| k | v |\n|---|---|\n| 1 | 2 |\n:::\n\n::: diagram\n\"A \\alpha\" -> \"B \\\"b\\\" $x^2$\"\n:::\n";
    let (doc, diags) = compile(t, &[]);
    let codes: Vec<_> = diags.iter().map(|d| d.code).collect();
    assert_eq!(codes, vec!["N125"; 3], "{diags:?}");
    assert!(page_text(&doc).contains("A \\alpha leads to B \"b\" $x^2$"));
}

const ITEMS: &str = "1. First, $a$.\n2. Second:\n   $$\n   x\n\n   + y\n   - z\n   $$ {#eq:two}\n   and on.\n3. $$ c = d $$ {#eq:three}\n\n   - nested\n\n     $$ e = f $$ {#eq:nested}\n4. Last, by [@eq:two], [@eq:three] and [@eq:nested].\n";

#[test]
fn display_math_stays_in_its_list_item() {
    for head in ["", "---\nkind: deck\n---\n\n# S\n\n"] {
        for (open, close) in [("", ""), ("::: theorem\n", ":::\n")] {
            let doc = clean(&format!("{head}{open}{ITEMS}{close}"), &[]);
            let h = crate::html::render(&doc);
            assert_eq!(h.matches("<ol>").count(), 1, "one list");
            assert!(!h.contains("<ol start"), "the list must not restart");
            let list = &h[h.find("<ol>").unwrap()..h.find("</ol>").unwrap()];
            // Each equation sits in its own item, after that item's text.
            let items: Vec<&str> = list.split("<li>").collect();
            assert!(items[2].starts_with("<p>Second:</p>\n<div class=\"eq\" id=\"eq:two\">"), "{}", items[2]);
            assert!(items[3].starts_with("<div class=\"eq\" id=\"eq:three\">"), "{}", items[3]);
            assert!(items[4].contains("<p>nested</p>\n<div class=\"eq\" id=\"eq:nested\">"), "{}", items[4]);
            assert!(page_text(&doc).contains("by Equation (1), Equation (2) and Equation (3)."));
            let (pdf, _, _, _) = crate::pdf::source(&doc);
            assert_eq!(pdf.matches("#enum(").count(), 1, "{pdf}");
            let list = &pdf[pdf.find("#enum(").unwrap()..];
            assert!(list.contains("[\\(1\\)]") && list.contains("[\\(3\\)]"), "{pdf}");
            crate::pdf::pdf(&doc).unwrap();
            if !head.is_empty() {
                let (bytes, w) = crate::pptx::pptx(&doc).unwrap();
                assert!(w.iter().all(|d| d.code == "N402"), "{w:?}");
                let s = &unzip(&bytes)["ppt/slides/slide1.xml"];
                for n in 1..=4 {
                    assert!(s.contains(&format!("type=\"arabicPeriod\" startAt=\"{n}\"")), "item {n}");
                }
                assert!(!s.contains('\u{e000}') && s.matches("<m:oMathPara").count() >= 3);
                assert!(s.split("<a:p>").all(|p| !(p.contains("algn=\"ctr\"") && p.contains("buAutoNum"))), "a number moved to the middle");
                // The theorem's name stands before the list, not in item 1.
                if !open.is_empty() {
                    let p = s.split("<a:p>").find(|p| p.contains("Theorem 1")).unwrap();
                    assert!(p.contains("<a:buNone/>"), "{p}");
                }
            }
        }
    }
}

/// Dollars that are code, a sentence, or outside the list are left alone.
#[test]
fn only_real_list_math_is_held() {
    let t = "1. Code\n\n   ```\n   $$ a $$\n   ```\n2. - ```\n     $$ b $$\n     ```\n3. With $$ c = d $$ in a sentence.\n\nAfter.\n\n  $$ e = f $$\n\n> 1. Quoted\n>    $$ g = h $$ {#eq:q}\n\n[@eq:q]\n";
    let doc = clean(t, &[]);
    let h = crate::html::render(&doc);
    assert!(h.contains("<code>$$ a $$</code>") && h.contains("<code>$$ b $$</code>"));
    assert!(h.contains("</ol>\n<p>After.</p>\n<div class=\"eq\">"));
    let quote = &h[h.find("<blockquote>").unwrap()..h.find("</blockquote>").unwrap()];
    assert!(quote.contains("<ol><li><p>Quoted</p>\n<div class=\"eq\" id=\"eq:q\">"), "{quote}");
    assert!(page_text(&doc).contains("Equation (1)"));
    // A formula that never closes is never printed without a word.
    let (_, diags) = compile("1. a $$ b\n   + c\n", &[]);
    assert_eq!(diags.iter().map(|d| d.code).collect::<Vec<_>>(), ["N301"]);
    // Nor is bad TeX in an item, and the error points into it.
    let t = "1. a\n   $$\n   x + \\nope\n   $$\n";
    let (_, diags) = compile(t, &[]);
    assert_eq!(pointed(t, &diags), [("N302", "\\nope")]);
}

#[test]
fn list_math_survives_hostile_input() {
    let many = "- a\n\nb\n\n".to_string() + &"        $$ x $$\n\n".repeat(2000);
    let deep = (0..200).map(|k| format!("{}- a\n", " ".repeat(2 * k))).collect::<String>() + &" ".repeat(400) + "$$ x $$\n";
    for t in [
        "1. $$".to_string(),
        "1. $$\n2. $$\n3. $$ x".into(),
        "- $$ x $$ {#".into(),
        "- $$ x $$ {#eq:a} {#eq:b}\n".into(),
        "- a\n\t$$ \u{e000} $$\n\u{e000}\n".into(),
        "- | a |\n  |---|\n  $$ x $$\n".into(),
        "- *a\n  $$ x $$\n  b*\n".into(),
        "- a\n  $$ x $$\n  ---\n".into(),
        "- <div>\n  $$ x $$\n".into(),
        "- a\n  $$\n  ::: note\n  $$\n".into(),
        "- ```\n  $$\n".into(),
        many.clone(),
        deep,
    ] {
        let (doc, _) = compile(&t, &[]);
// The stand-in character never shows unless the author typed it.
        assert!(t.contains('\u{e000}') || !crate::html::render(&doc).contains('\u{e000}'), "{t:?}");
    }
    assert_eq!(crate::html::render(&compile(&many, &[]).0).matches("class=\"eq\"").count(), 2000);
}

#[test]
fn words_after_a_reference_print_in_every_output() {
    let t = "---\nkind: deck\n---\n\n# S\n\n::: theorem {#thm:a}\nT\n:::\n\n::: lemma {#lem:b title=\"From [@thm:a, (9)]\"}\nL\n:::\n\nA [@thm:a, (2)]; B [@thm:a, part (b)]; C Lemma [@lem:b, (1)--(3)]; D [@thm:a, left; @lem:b; @thm:a,\nthe end].\n";
    let doc = clean(t, &[]);
    let want = ["(From Theorem 1 (9))", "A Theorem 1 (2); B Theorem 1 part (b); C Lemma 2 (1)–(3); D Theorem 1 left, Lemma 2 and Theorem 1 the end."];
    let pdf = crate::pdf::source(&doc).0.replace('\\', "");
    let (bytes, _) = crate::pptx::pptx(&doc).unwrap();
    let slide = unzip(&bytes)["ppt/slides/slide1.xml"].clone();
    let strip = |s: &str, open: &str| s.split(open).map(|p| p.split_once(['>', ']']).map_or(p, |x| x.1)).collect::<String>();
    let slide = strip(&slide, "<");
    for w in want {
        assert!(page_text(&doc).contains(w), "{}", page_text(&doc));
        assert!(slide.contains(w), "{slide}");
    }
    for w in ["[Theorem 1] (2);", "[Theorem 1] part (b);", "[2] (1)–(3);", "[Theorem 1] left, ", "[Theorem 1] the end."] {
        assert!(pdf.contains(w), "{w}: {pdf}");
    }
}

#[test]
fn references_that_cannot_print_in_full_are_errors() {
    for bad in ["[@thm:a,]", "[@thm:a, $n$]", "[@thm:a, *x*]", "[@thm:a, (1; 2)]", "[-@thm:a]", "[@thm:a, [2]]", "[@thm:a, (2)](http://x.example)"] {
        let (_, diags) = compile(&format!("::: theorem {{#thm:a}}\nT\n:::\n\nSee {bad}.\n"), &[]);
        assert!(diags.iter().any(|d| d.code == "N104" && d.severity == amatl_core::Severity::Error), "{bad}: {diags:?}");
    }
    let (_, diags) = compile("::: theorem {#thm:a}\nT\n:::\n\nSo [see @thm:a].\n", &[]);
    assert_eq!(diags.iter().map(|d| d.code).collect::<Vec<_>>(), ["N123"]);
}

/// Notes are found wherever they are read as notes, and where Markdown reads
/// them as text, the author is told.
#[test]
fn notes_never_slip_out_unannounced() {
    let head = "---\nkind: deck\nnotes: false\n---\n\n# S\n\n";
    for before in ["", "- a\n\n", "- ```\n  code\n\n", "-     ```\n\n", "1. ```\n   code\n\n", "- a\n\n  ```\n  code\n\n", "- a\n\nAfter\n\n    ```\n\n"] {
        let t = format!("{head}{before} ::: notes\n SENTINEL\n :::\n");
        let found = holding(&compile(&t, &[]).0, "SENTINEL");
        assert!(found.is_empty(), "{before:?}: {found:?}");
    }
    for (open, rest) in [("    ", "    "), ("> ", "> "), ("- a\n\n      ", "      "), ("> - ", ">   ")] {
        let t = format!("{head}{open}::: notes\n{rest}SENTINEL\n{rest}:::\n");
        let (_, diags) = compile(&t, &[]);
        assert_eq!(pointed(&t, &diags), [("N126", "::: notes")], "{open:?}");
    }
    // Amatl source shown in a code block is fine, and so are plain colons.
    clean(&format!("{head}```\n::: notes\n```\n\n- ```\n  ::: notes\n  ```\n- a ::: notes\n\n ```\nx\n::: notes\n ```\n"), &[]);
}

#[test]
fn front_matter_math_is_found_past_odd_keys() {
    for t in ["---\n\u{e9}: 1\n\"title\": $x^2$\n---\n\nA\n", "---\n\u{65e5}: 1\ntitle: |\n  \u{65e5} $x^2$\n---\n\nA\n"] {
        let (_, diags) = compile(t, &[]);
        assert!(diags.iter().any(|d| d.code == "N125"), "{diags:?}");
        for d in &diags {
            d.render("a.md", t);
        }
    }
}

/// What a hostile reader of this branch found, kept found.
#[test]
fn review_cases_stay_fixed() {
    // Five spaces is code too, and notes in it are shown.
    for t in ["---\nkind: deck\nnotes: false\n---\n\n# S\n\n     ::: notes\n     PRIVATE\n     :::\n", "---\nkind: deck\n---\n\n# S\n\n    code\n    ::: notes\n"] {
        let (_, diags) = compile(t, &[]);
        assert_eq!(pointed(t, &diags), [("N126", "::: notes")], "{t}");
    }
    // In a quoted value TeX reads as anywhere else.
    let doc = clean("::: theorem {title=\"Rate $5\\% + x_{\\alpha}$\"}\nT\n:::\n", &[]);
    let h = crate::html::render(&doc);
    assert!(h.contains("<mo>%</mo>") || h.contains(">%<"), "{h}");
    assert!(h.contains("\u{3b1}"));
    // Code with a fence indented inside it stays code.
    clean("- Example\n\n  ```text\n      ```\n  ::: note\n  $$ \\nope $$\n  ```\n", &[]);
    // A label on an item with nothing after its marker.
    let doc = clean("1.\n   $$ x $$ {#eq:x}\n2. See [@eq:x].\n", &[]);
    let h = crate::html::render(&doc);
    assert_eq!(h.matches("<ol>").count(), 1);
    // Notes inside notes keep their order.
    let doc = clean("---\nkind: deck\n---\n\n# S\n\n:::: notes\nFirst.\n::: notes\nSecond.\n:::\nThird.\n::::\n", &[]);
    let n = format!("{:?}", doc.slides[0].notes);
    let at = |w: &str| n.find(w).unwrap();
    assert!(at("First") < at("Second") && at("Second") < at("Third"), "{n}");
    // Two groups in a row, and a group after a star, are errors.
    for t in ["[@thm:a, (1)][@thm:a, (2)]", "[Words][@thm:a, (3)]", "**[@thm:a, [4]]**"] {
        let (_, diags) = compile(&format!("::: theorem {{#thm:a}}\nT\n:::\n\n{t}\n"), &[]);
        assert!(diags.iter().any(|d| d.code == "N104"), "{t}: {diags:?}");
    }
    // Errors in quoted math point at the command.
    let t = "A.[^n]\n\n[^n]: > $$\n    > \\nope\n    > $$\n\n> $$\n> x + \\bad\n> $$\n";
    let (_, diags) = compile(t, &[]);
    assert_eq!(pointed(t, &diags), [("N302", "\\nope"), ("N302", "\\bad")]);
    // Front matter: the right line, and comments are not values.
    let t = "---\nkind: deck\ntitle-slide: false\ntitle: $x^2$\n---\n\n# S\n\nA\n";
    let (_, diags) = compile(t, &[]);
    assert_eq!(pointed(t, &diags), [("N125", "title: $x^2$")]);
    clean("---\ntitle: Good # $x^2$\n---\n\nA\n", &[]);
}

/// `\\` was once the way to keep a backslash in quotes. Now it is a TeX row
/// break, and where it cannot be one the author hears about it.
#[test]
fn doubled_backslashes_from_before_are_called_out() {
    let t = "::: theorem {title=\"Rate $5\\\\% + x_{\\\\alpha}$\"}\nT\n:::\n\n::: note {title=\"$\\inferrule{A \\\\ B}{C}$\"}\nN\n:::\n";
    let (_, diags) = compile(t, &[]);
    assert_eq!(pointed(t, &diags).into_iter().filter(|d| d.0 == "N127").collect::<Vec<_>>(), [("N127", "\\\\%"), ("N127", "\\\\alpha")], "{diags:?}");
    // A doubled spacing command or escaped symbol changed meaning too.
    for sym in ["!", ",", ";", ":", ">", "|"] {
        let t = format!("::: theorem {{title=\"Cost $x\\\\{sym}y$\"}}\nT\n:::\n");
        let (_, diags) = compile(&t, &[]);
        assert_eq!(pointed(&t, &diags), [("N127", format!("\\\\{sym}").as_str())], "{t}: {diags:?}");
    }
    let t = "::: note {title=\"$\\\\{x\\\\}$\"}\nN\n:::\n";
    let (_, diags) = compile(t, &[]);
    assert_eq!(pointed(t, &diags).into_iter().filter(|d| d.0 == "N127").collect::<Vec<_>>(), [("N127", "\\\\{"), ("N127", "\\\\}")], "{diags:?}");
    // In a code span it is text, and quiet.
    clean("::: note {title=\"Example `\\\\,` and `\\\\alpha`\"}\nN\n:::\n", &[]);
    // A row break before a space or a length is the new meaning, and quiet.
    clean("::: note {title=\"$\\begin{aligned} a \\\\ b \\\\[2pt] c\\end{aligned}$\"}\nN\n:::\n", &[]);
}

/// A macro named like a diagram command applies outside diagrams only, as in
/// LaTeX: inside one, `\ar` and `\rar` still draw arrows.
#[test]
fn macros_do_not_replace_diagram_arrows() {
    let cd = "$$\n\\begin{tikzcd}A \\ar[r] & B \\rar & C\\end{tikzcd}\n$$\n";
    let plain = clean(cd, &[]);
    for front in ["macros: |\n  \\providecommand{\\ar}{\\alpha}\n  \\providecommand{\\rar}{\\to}", "macros:\n  \\ar: \\alpha\n  \\rar: \\to"] {
        let doc = clean(&format!("---\n{front}\n---\n\n{cd}"), &[]);
        assert_eq!(crate::html::render(&doc), crate::html::render(&plain), "{front}");
        assert_eq!(crate::pdf::source(&doc).0, crate::pdf::source(&plain).0, "{front}");
        // Outside a diagram the macro is the author's.
        let doc = clean(&format!("---\n{front}\n---\n\n$\\ar$\n"), &[]);
        assert!(crate::html::render(&doc).contains("\u{3b1}"), "{front}");
        // A quote mark inside braces is not a label.
        let inch = clean(&format!("---\n{front}\n---\n\n$$\n\\begin{{tikzcd}}\\text{{12\"}} \\rar & B\\end{{tikzcd}}\n$$\n"), &[]);
        let plain_inch = clean("$$\n\\begin{tikzcd}\\text{12\"} \\rar & B\\end{tikzcd}\n$$\n", &[]);
        assert_eq!(crate::pdf::source(&inch).0, crate::pdf::source(&plain_inch).0, "{front}");
        // So is a label in quotes, which is ordinary math.
        let doc = clean(&format!("---\n{front}\n---\n\n$$\n\\begin{{tikzcd}}A \\arrow[r, \"\\ar\"] & B\\end{{tikzcd}}\n$$\n"), &[]);
        assert!(crate::html::render(&doc).contains("\u{3b1}"), "{front}");
    }
}

/// Inside `\text{...}` a `%` is a percent sign, in a diagram cell, a label
/// and an optional argument as everywhere else. Outside it is a comment.
#[test]
fn percent_in_text_is_a_percent_sign() {
    for (t, want) in [
        ("$$\n\\begin{tikzcd}\\text{10%} \\arrow[r] & B\\end{tikzcd}\n$$\n", "10%"),
        ("$$\n\\begin{tikzcd}A \\arrow[r, \"\\text{5%}\"] & \\mbox{20% off}\\end{tikzcd}\n$$\n", "20% off"),
        ("$\\sqrt[\\text{3%}]{x}$ and $\\xrightarrow[\\text{4%}]{} y$\n", "4%"),
    ] {
        let doc = clean(t, &[]);
        assert!(crate::html::render(&doc).contains(want), "{t}");
    }
    // A comment in a diagram still hides what follows it on its line.
    let doc = clean("$$\n\\begin{tikzcd}A \\arrow[r] & B % & C\n\\end{tikzcd}\n$$\n", &[]);
    let h = crate::html::render(&doc);
    assert!(!h.contains(">C<"), "{h}");
}

/// A source cited only in the speaker notes stays out of the audience's
/// References, in every output; the notes still cite it.
#[test]
fn a_source_cited_only_in_notes_is_not_listed() {
    const BIB: &[(&str, &str)] = &[("refs.bib", "@article{bayes1763, author={Bayes, Thomas}, title={Secret Essay Title}, journal={Phil. Trans.}, year={1763}}\n@book{gelman2013, author={Gelman, Andrew}, title={Public Book Title}, publisher={CRC}, year={2013}}\n")];
    for style in ["author-date", "numeric"] {
        let head = format!("---\nkind: deck\nbibliography: refs.bib\ncitation-style: {style}\n---\n\n# First\n\n");
        let doc = clean(&format!("{head}Visible\n\n::: notes\nPrivate [@bayes1763].\n:::\n"), BIB);
        assert_eq!(doc.slides.len(), 1, "{style}");
        for (name, text) in outputs(&doc) {
            assert!(!text.contains("Secret Essay"), "{style} {name}");
        }
        // The notes still show the citation itself.
        let notes = format!("{:?}", doc.slides[0].notes);
        assert!(if style == "numeric" { notes.contains("[1]") } else { notes.contains("Bayes") }, "{style}: {notes}");
        // With a public citation the list holds only that one.
        let doc = clean(&format!("{head}See [@gelman2013].\n\n::: notes\nPrivate [@bayes1763].\n:::\n"), BIB);
        assert_eq!(doc.slides.len(), 2, "{style}");
        for (name, text) in outputs(&doc) {
            assert!(!text.contains("Secret Essay"), "{style} {name}");
        }
        assert!(outputs(&doc)[0].1.contains("Public Book"), "{style}");
        // The notes link only to entries the page holds.
        let html = crate::html::render(&doc);
        assert!(html.contains("href=\"#ref-gelman2013\"") && html.contains("id=\"ref-gelman2013\""), "{style}");
        assert!(!html.contains("#ref-bayes1763"), "{style}");
        // Numbers on the slides run 1, 2, ... in the order of the list, even
        // when the notes cite first.
        if style == "numeric" {
            let doc = clean(&format!("{head}A\n\n::: notes\nPrivate [@bayes1763].\n:::\n\n---\n\n# Second\n\nSee [@gelman2013].\n"), BIB);
            let public = format!("{:?}", doc.slides[1].blocks);
            assert!(public.contains("[1]"), "{public}");
            assert!(format!("{:?}", doc.slides[0].notes).contains("[2]"), "{:?}", doc.slides[0].notes);
        }
    }
}

/// A link to a network path would open another machine's share from a page
/// read as a file, so it is removed with a warning and its text kept.
#[test]
fn network_path_links_are_removed() {
    let t = "[z](\\\\evil\\share) and [y](//evil/share) and [ok](notes/a.html)\n";
    let (doc, diags) = compile(t, &[]);
    assert_eq!(diags.iter().filter(|d| d.code == "N164" && d.help.is_some()).count(), 2, "{diags:?}");
    let h = crate::html::render(&doc);
    assert!(!h.contains("evil\"") && !h.contains("href=\"\\") && !h.contains("href=\"//"), "{h}");
    assert!(h.contains("href=\"notes/a.html\"") && h.contains("z and y and"), "{h}");
}
