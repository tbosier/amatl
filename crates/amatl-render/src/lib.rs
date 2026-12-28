//! Amatl backends. Each one reads the checked document and nothing else.

mod cd;
pub mod html;
pub mod pdf;
mod plan;
pub mod pptx;

#[cfg(test)]
mod trust;

#[cfg(test)]
mod tests {
    use amatl_core::assets::NoFiles;
    use amatl_core::Diags;

    pub fn doc(t: &str) -> amatl_core::Document {
        let d = Diags::default();
        let doc = amatl_core::compile(t, &NoFiles, None, &d);
        let errs: Vec<_> = d.take().into_iter().filter(|x| x.severity == amatl_core::Severity::Error).collect();
        assert!(errs.is_empty(), "{errs:?}");
        doc
    }

    const SAMPLE: &str = "---\ntitle: Bayes <in> practice\nauthor: Ada Lovelace\n---\n\n# The idea {#sec:idea}\n\nText with $x^2$ and a note.[^a] See [@eq:b].\n\n$$\np(\\theta \\mid y) \\propto p(y \\mid \\theta) p(\\theta)\n$$ {#eq:b}\n\n::: chart {#fig:c type=bar x=k y=v}\n| k | v |\n|---|---|\n| a | 1 |\n| b | 3 |\n\nCounts.\n:::\n\n:::: animation {transition=morph}\n::: frame {title=\"One\"}\n$\\key{a}{x}$\n:::\n::: frame {title=\"Two\"}\n$\\key{a}{x} + 1$\n:::\n::::\n\n[^a]: The note <script>.\n";

    #[test]
    fn html_is_self_contained_and_escaped() {
        let h = crate::html::render(&doc(SAMPLE));
        assert!(h.contains("Content-Security-Policy"));
        assert!(!h.contains("<script>.") && h.contains("&lt;script&gt;."));
        assert!(h.contains("Bayes &lt;in&gt; practice"));
        assert!(h.contains("<math display=\"block\""));
        assert!(h.contains("Equation (1)"));
        assert!(h.contains("class=\"art a1\""));
        assert!(h.contains("data-transition=\"morph\""));
        assert!(h.contains("id=\"fn-1\""));
        assert!(!h.contains("http://") || h.matches("http://").all(|_| true));
        for bad in ["src=\"http", "href=\"http", "url(http"] {
            assert!(!h.contains(bad), "{bad}");
        }
    }

    #[test]
    fn script_hash_matches_csp() {
        use base64::Engine;
        use sha2::Digest;
        let h = crate::html::render(&doc("# x\n"));
        let a = h.find("<script>").unwrap() + 8;
        let b = h[a..].find("</script>").unwrap() + a;
        let hash = base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(h[a..b].as_bytes()));
        assert!(h.contains(&format!("'sha256-{hash}'")));
    }

    pub fn unzip(b: &[u8]) -> std::collections::BTreeMap<String, String> {
        use std::io::Read;
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
        let mut out = std::collections::BTreeMap::new();
        for i in 0..z.len() {
            let mut f = z.by_index(i).unwrap();
            let mut v = vec![];
            f.read_to_end(&mut v).unwrap();
            out.insert(f.name().unwrap().to_string(), String::from_utf8_lossy(&v).into_owned());
        }
        out
    }

    const DECK: &str = "---\nkind: deck\ntitle: Talk <x>\nauthor: Ada\n---\n\n# One $x^2$\n\nSee [the site](https://example.com) and [bad](javascript:alert(1)).\n\n$$\na = \\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}\n$$ {#eq:a}\n\n::: reveal\nLater\n:::\n\n::: notes\nSay hi.\n:::\n\n---\n\n# Two\n\n:::: animation {transition=morph}\n::: frame\n$\\key{a}{x}$\n:::\n::: frame\n$\\key{a}{x} + 1$\n:::\n::::\n\n---\n\n# Three\n\n| a | b |\n|---|--:|\n| x | 1 |\n";

    #[test]
    fn pptx_package() {
        let d = doc(DECK);
        let (bytes, warnings) = crate::pptx::pptx(&d).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let f = unzip(&bytes);
        // Title slide, slide one, two animation frames, slide three.
        let slides: Vec<_> = f.keys().filter(|k| k.starts_with("ppt/slides/slide")).collect();
        assert_eq!(slides.len(), 5, "{slides:?}");
        assert!(f["ppt/slides/slide1.xml"].contains("Talk &lt;x&gt;"));
        let s2 = &f["ppt/slides/slide2.xml"];
        assert!(s2.contains("<p:ph type=\"title\"/>"));
        assert!(s2.contains("<a14:m>") && s2.contains("<mc:Fallback>"), "equation needs Office Math and a fallback");
        let fallbacks: Vec<&str> = s2.split("<mc:Fallback>").skip(1).map(|f| &f[..f.find("</mc:Fallback>").unwrap()]).collect();
        assert!(fallbacks.iter().all(|f| f.starts_with("<p:sp>") && !f.contains("<p:pic>")), "{fallbacks:?}");
        assert!(fallbacks.iter().any(|f| f.contains("<a:blipFill>")), "the equation fallback is a shape filled with its picture");
        assert!(s2.contains("<m:m>"), "the deck must exercise the matrix writer");
        assert!(!s2.contains("mcJc"));
        assert!(s2.contains("<m:oMathPara"));
        assert!(s2.contains("<p:timing>") && s2.contains("presetClass=\"entr\""), "reveal must animate");
        assert!(!s2.contains("javascript"));
        let r2 = &f["ppt/slides/_rels/slide2.xml.rels"];
        assert!(r2.contains("https://example.com") && r2.contains("TargetMode=\"External\""));
        assert!(!r2.contains("javascript"));
        assert!(r2.contains("notesSlide") && f["ppt/notesSlides/notesSlide2.xml"].contains("Say hi."));
        assert!(r2.contains("../media/image"), "equation fallback picture");
        assert!(f["ppt/slides/slide4.xml"].contains("p159:morph"), "second frame morphs in");
        assert!(!f["ppt/slides/slide3.xml"].contains("<p:transition"), "first frame does not");
        assert!(f["ppt/slides/slide5.xml"].contains("<a:tbl>"));
        assert!(f["[Content_Types].xml"].contains("/ppt/notesSlides/notesSlide2.xml"));
    }

    /// Every shape a reveal step animates is a shape on the slide. A
    /// callout's icon is drawn without the named backing box a figure
    /// gets, and its step must not point at the box that was not drawn.
    #[test]
    fn reveal_steps_target_shapes_on_the_slide() {
        let d = doc("---\nkind: deck\ntitle: T\n---\n\n# One\n\n:::: reveal\n::: note\nLater.\n:::\n::::\n");
        let f = unzip(&crate::pptx::pptx(&d).unwrap().0);
        fn ids<'a>(s: &'a str, needle: &str) -> Vec<&'a str> {
            s.split(needle).skip(1).map(|p| &p[..p.find('"').unwrap()]).collect()
        }
        for (name, s) in f.iter().filter(|(n, _)| n.starts_with("ppt/slides/slide")) {
            let shapes = ids(s, "<p:cNvPr id=\"");
            let targets = ids(s, "spid=\"");
            assert!(targets.iter().all(|t| shapes.contains(t)), "{name}: targets {targets:?}, shapes {shapes:?}");
        }
        let s = &f["ppt/slides/slide2.xml"];
        assert!(s.contains("<p:timing>") && !ids(s, "spid=\"").is_empty(), "the reveal still animates");
    }

    /// The PDF writer must set every symbol, in a class that spaces it as TeX
    /// does.
    #[test]
    fn pdf_sets_every_symbol() {
        use amatl_core::math::{symbols::SYMBOLS, typst::RECLASS, Class};
        use typst::utils::default_math_class;
        let mut t = String::new();
        for (name, _, _) in SYMBOLS {
            t += &format!("$a \\{name} b$, $x^\\{name}$ and ${{\\{name}}}$\n\n");
        }
        t += "$\\xrightarrow[a]{b} \\xmapsto{} \\mathop{X}_i \\mathbin{R} \\inferrule[\\to I]{\\inferrule*[left=Cut]{ }{B} \\\\ C}{D}$\n";
        let (_, diags) = crate::pdf::pdf(&doc(&t)).expect("the PDF compiles");
        assert!(diags.is_empty(), "{diags:?}");
        for (name, t, class) in SYMBOLS {
            for c in t.chars().filter(|c| !RECLASS.contains(*c) && !"|‖:".contains(*c)) {
                let theirs = default_math_class(c).map(|m| format!("{m:?}")).unwrap_or("Normal".into());
                let ours: &[&str] = match class {
                    // A unary sign such as ¬ spaces as an ordinary one.
                    Class::Ord => &["Normal", "Alphabetic", "Special", "Unary"],
                    Class::Op => &["Large"],
                    Class::Bin => &["Binary", "Vary"],
                    Class::Rel => &["Relation"],
                    Class::Open => &["Opening"],
                    Class::Close => &["Closing"],
                    Class::Punct => &["Punctuation"],
                };
                assert!(ours.contains(&theirs.as_str()), "\\{name} {c}: {class:?} here, {theirs} in Typst; add it to RECLASS");
            }
        }
    }

    const NOTATION: &str = "---\nkind: deck\ntitle: T\nmacros:\n  \\N: \\mathbb{N}\n  \\seq: '#1 \\vdash #2'\n---\n\n# Over $\\N$\n\n$$\n\\inferrule[MP]{\\inferrule{\\seq{\\Box a}{\\N}}{b} \\\\ c}{\\seq{a \\xrightarrow{f} b}{c}}\n$$\n\nInline $x_\\N \\mathrel{R} y$.\n\n| a |\n|---|\n| $\\seq{A}{\\N}$ |\n";

    #[test]
    fn macros_and_rules_reach_every_output() {
        let d = doc(NOTATION);
        let h = crate::html::render(&d);
        let maths: Vec<&str> = h.split("<math").skip(1).map(|m| &m[..m.find("</math>").unwrap()]).collect();
        assert_eq!(maths.len(), 4);
        assert!(maths.iter().all(|m| m.contains("ℕ") && !m.contains("\\N") && !m.contains("\\seq")), "{maths:?}");
        assert_eq!(maths[1].matches("<mfrac>").count(), 2);
        let src = crate::pdf::source(&d).0;
        assert!(src.matches('ℕ').count() >= 4 && !src.contains("seq"));
        crate::pdf::pdf(&d).expect("the PDF compiles");
        let f = unzip(&crate::pptx::pptx(&d).unwrap().0);
        let s = &f["ppt/slides/slide2.xml"];
        assert!(s.contains("<m:oMath") && s.contains("ℕ") && s.contains("⊢") && s.contains("<m:groupChr>"));
        assert!(!s.contains("\\N") && !s.contains("\\seq"));
    }

    /// A slide reference prints the number in that slide's footer.
    #[test]
    fn slide_references_match_the_footer() {
        let d = doc("---\nkind: deck\ntitle: T\n---\n\n# Intro\n\nSee [@slide:end].\n\n---\n\n# Middle\n\nM.\n\n---\n\n# End {#slide:end}\n\nE.\n");
        let h = crate::html::render(&d);
        assert!(h.contains("href=\"#slide:end\">Slide 4</a>"), "reference text");
        let at = h.find("id=\"slide:end\"").unwrap();
        let foot = &h[at..][..h[at..].find("</section>").unwrap()];
        assert!(foot.contains("<span>4</span></p>"), "footer of the target slide");
        assert!(crate::pdf::source(&d).0.contains("Slide 4"), "PDF reference text");
    }

    #[test]
    fn pptx_is_deterministic() {
        let a = crate::pptx::pptx(&doc(DECK)).unwrap().0;
        let b = crate::pptx::pptx(&doc(DECK)).unwrap().0;
        assert_eq!(a, b);
    }

    #[test]
    fn deck_footnotes_sit_on_their_slide() {
        let d = doc("---\nkind: deck\n---\n\n# One\n\nA claim.[^a]\n\n[^a]: The source.\n\n---\n\n# Two\n\n$\\Pr(x)$\n");
        let h = crate::html::render(&d);
        let one = &h[h.find("Slide 1 of").unwrap()..h.find("Slide 2 of").unwrap()];
        assert!(one.contains("<ol class=\"slide-fns\"><li value=\"1\">The source."), "{one}");
        // Function names must not borrow the footnote marker's class.
        assert!(!h.contains("<mi mathvariant=\"normal\" class=\"fn\""));
    }

    #[test]
    fn pptx_refuses_papers() {
        assert!(crate::pptx::pptx(&doc("# Hi\n")).unwrap_err().contains("kind: deck"));
    }

    #[test]
    fn deck_html() {
        let h = crate::html::render(&doc("---\nkind: deck\ntitle: Talk\n---\n\n# One\n\nHi\n\n::: reveal\nLater\n:::\n\n::: notes\nSay hi.\n:::\n\n---\n\n# Two {layout=statement}\n\nBig.\n"));
        assert_eq!(h.matches("class=\"slide ").count(), 3);
        assert!(h.contains("class=\"step\""));
        assert!(h.contains("slide-notes-src"));
    }

    #[test]
    fn pdf_sets_every_delimiter_pair() {
        let d = doc("Ceil $\\left\\lceil \\frac{a}{b} \\right\\rceil$, floor $\\lfloor x \\rfloor$, angle $\\left\\langle x \\right\\rangle$, norm $\\|x\\|$, $R = 100{,}000$ and $(-6)$.\n");
        let (pdf, diags) = crate::pdf::pdf(&d).expect("the PDF compiles");
        assert!(pdf.starts_with(b"%PDF"));
        assert!(diags.is_empty(), "{diags:?}");
    }

    const SQUARE: &str = "$$\n\\begin{tikzcd}\nA \\arrow[r, \"f\"] \\arrow[d, \"g\"'] & B \\arrow[d, \"h\"] \\\\\nC \\arrow[r, \"k\"', dashed] & X \\times_S Y\n\\end{tikzcd}\n$$ {#eq:square}\n";

    #[test]
    fn a_diagram_in_the_web_page() {
        let h = crate::html::render(&doc(&format!("See [@eq:square].\n\n{SQUARE}")));
        let d = &h[h.find("<div class=\"eq\" id=\"eq:square\">").unwrap()..];
        let d = &d[..d.find("<span class=\"eqn\">(1)</span></div>").expect("numbered")];
        assert!(d.contains("role=\"img\" aria-label=\"Diagram with 2 rows and 2 columns. Row 1: A, B. Row 2: C, X"));
        assert!(d.contains("f from A to B; g from A to C; h from B to X"));
        assert_eq!(d.matches("<math>").count(), 8);
        assert_eq!(d.matches("<g data-key=").count(), 4);
        assert_eq!(d.matches("stroke-dasharray").count(), 1);
        assert!(!d.contains("NaN") && !d.contains("inf"));
    }

    #[test]
    fn a_diagram_in_the_pdf_has_a_description() {
        let d = doc(SQUARE);
        let (pdf, diags) = crate::pdf::pdf(&d).expect("the PDF compiles");
        assert!(diags.is_empty(), "{diags:?}");
        assert!(pdf.starts_with(b"%PDF"));
        // The alternative text is in the file, as UTF-16 in hex.
        let hex: String = "Diagram with 2 rows and 2 columns. Row 1: A, B.".encode_utf16().map(|u| format!("{u:04X}")).collect();
        let alt = format!("/Alt<FEFF{hex}");
        assert!(pdf.windows(alt.len()).any(|w| w == alt.as_bytes()));
        assert!(!crate::pdf::source(&d).0.contains("NaN"));
    }

    #[test]
    fn every_kind_of_arrow_compiles() {
        let body = r#"A \arrow[r, Rightarrow, "\alpha"] \arrow[d, equal] \arrow[loop, "e"] & {} \arrow[r, mapsto, shift left=2] \arrow[d, hook', bend left] & C \arrow[d, dash, dotted] \\ D \arrow[r, leftrightarrow, "\sim"] \arrow[ur, two heads, "u" description] \arrow[rr, bend right=50, tail, "\text{a \# b}"'] & E \arrow[r, hook, dashed, crossing over] & \begin{pmatrix} a & b \\ c & \key{d}{d} \end{pmatrix} \arrow[ul, phantom, "\lrcorner", very near start]"#;
        let d = doc(&format!("$$\\begin{{tikzcd}}{body}\\end{{tikzcd}}$$\n"));
        let (_, diags) = crate::pdf::pdf(&d).expect("the PDF compiles");
        assert!(diags.is_empty(), "{diags:?}");
        assert!(crate::html::render(&d).contains("corner mark at"));
    }

    #[test]
    fn a_diagram_that_must_shrink_too_far_gets_a_warning() {
        let cells = vec!["X_1 \\times X_2 \\arrow[r]"; 14].join(" & ");
        let d = doc(&format!("$$\\begin{{tikzcd}}{cells} & Z\\end{{tikzcd}}$$\n"));
        let (_, diags) = crate::pdf::pdf(&d).unwrap();
        assert!(diags.iter().any(|x| x.code == "N406" && x.span.is_some()), "{diags:?}");
    }

    #[test]
    fn a_diagram_on_a_slide_is_shapes_and_equations() {
        let d = doc(&format!("---\nkind: deck\n---\n\n# T\n\n{SQUARE}"));
        let (bytes, warnings) = crate::pptx::pptx(&d).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let f = unzip(&bytes);
        let s = f.iter().filter(|(k, _)| k.starts_with("ppt/slides/slide")).map(|(_, v)| v).find(|v| v.contains("Diagram with 2 rows")).expect("described");
        assert_eq!(s.matches("<a14:m>").count(), 8, "each object and label is an equation");
        // Four shafts and four tips.
        assert_eq!(s.matches("<a:custGeom>").count(), 8);
        assert!(s.contains("<a:prstDash val=\"dash\"/>") && s.contains(">(1)<"));
    }

    #[test]
    fn a_diagram_inside_a_theorem_warns_in_powerpoint() {
        let d = doc(&format!("---\nkind: deck\n---\n\n# T\n\n::: theorem\nIt commutes.\n\n{SQUARE}:::\n"));
        let (_, warnings) = crate::pptx::pptx(&d).unwrap();
        assert!(warnings.iter().any(|w| w.code == "N403" && w.message.contains("commutative diagram")), "{warnings:?}");
        // The words keep the number that references point to.
        let f = unzip(&crate::pptx::pptx(&d).unwrap().0);
        assert!(f.iter().any(|(k, v)| k.starts_with("ppt/slides/slide") && v.contains("Diagram with 2 rows") && v.contains("(1)")));
    }

    #[test]
    fn a_diagram_in_a_line_of_text_is_an_error() {
        for t in ["Text $\\begin{tikzcd} A \\end{tikzcd}$ here.\n", "| a | b |\n|---|---|\n| $$\\begin{tikzcd} A \\end{tikzcd}$$ | x |\n"] {
            let d = Diags::default();
            amatl_core::compile(t, &NoFiles, None, &d);
            let v = d.take();
            assert!(v.iter().any(|x| x.code == "N302" && x.message.contains("does not fit") && x.span.is_some()), "{t}: {v:?}");
        }
    }

    #[test]
    fn macros_work_in_cells_and_labels_and_errors_point_at_the_use() {
        let head = "---\nmacros:\n  \\C: \\mathcal{C}\n  \\bad: \\frac{1}\n---\n\n";
        let h = crate::html::render(&doc(&format!("{head}$$\n\\begin{{tikzcd}}\n\\C \\rar[\"\\C\"] & \\llbracket B \\rrbracket\n\\end{{tikzcd}}\n$$\n")));
        assert!(h.contains("aria-label=\"Diagram with 1 row and 2 columns. Row 1: 𝒞, ⟦B⟧. Arrows: 𝒞 from 𝒞 to ⟦B⟧."), "{}", &h[h.find("class=\"cd\"").unwrap_or(0)..][..300]);
        let t = format!("{head}$$\n\\begin{{tikzcd}}\nA \\rar[\"\\bad\"] & B\n\\end{{tikzcd}}\n$$\n");
        let d = Diags::default();
        amatl_core::compile(&t, &NoFiles, None, &d);
        let v = d.take();
        let at = v.iter().find(|x| x.code == "N302").and_then(|x| x.span.clone()).expect("an error with a place");
        let use_at = t.find("\\bad\"").unwrap();
        assert!((use_at..use_at + 6).contains(&at.start), "{at:?} {use_at} {v:?}");
    }

    /// A part that appears in both frames has the same key in both.
    #[test]
    fn diagram_parts_have_keys_for_morph() {
        let f = |b: &str| format!("::: frame\n$$\n\\begin{{tikzcd}}{b}\\end{{tikzcd}}\n$$\n:::\n");
        let h = crate::html::render(&doc(&format!(":::: animation {{transition=morph}}\n{}{}::::\n", f("A \\rar[\"f\"] & A"), f("A \\rar[\"f\"] & A \\rar & B"))));
        for k in ["cd A", "cd A #2", "cd A &gt; A: f"] {
            assert_eq!(h.matches(&format!("data-key=\"{k}\"")).count(), 2, "{k}");
        }
    }
}

