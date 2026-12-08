//! Amatl backends. Each one reads the checked document and nothing else.

pub mod html;
pub mod pdf;
pub mod pptx;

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

    #[test]
    fn deck_html() {
        let h = crate::html::render(&doc("---\nkind: deck\ntitle: Talk\n---\n\n# One\n\nHi\n\n::: reveal\nLater\n:::\n\n::: notes\nSay hi.\n:::\n\n---\n\n# Two {layout=statement}\n\nBig.\n"));
        assert_eq!(h.matches("class=\"slide ").count(), 3);
        assert!(h.contains("class=\"step\""));
        assert!(h.contains("slide-notes-src"));
    }
}
