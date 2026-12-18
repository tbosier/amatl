//! Charts the 0.2.0 review found broken, from source text to every output.

use amatl_core::{assets::NoFiles, Diagnostic, Diags, Document};
use std::collections::BTreeMap;

fn compile(t: &str) -> (Document, Vec<Diagnostic>) {
    let d = Diags::default();
    let doc = amatl_core::compile(t, &NoFiles, None, &d);
    (doc, d.take())
}

fn chart(options: &str, rows: &[&str]) -> String {
    let cells = |r: &str| format!("| {} |\n", r.split(',').collect::<Vec<_>>().join(" | "));
    let rule = format!("|{}\n", "---|".repeat(rows[0].split(',').count()));
    let body: String = rows[1..].iter().map(|r| cells(r)).collect();
    format!("::: chart {{{options}}}\n{}{rule}{body}:::\n", cells(rows[0]))
}

fn clean(t: &str) -> Document {
    let (doc, diags) = compile(t);
    assert!(diags.is_empty(), "{diags:?}");
    doc
}

/// Every output, so a panic anywhere in drawing shows up here. Returns
/// the page. PowerPoint gets the same chart on a slide.
fn all_outputs(t: &str, must_be_clean: bool) -> String {
    let d = if must_be_clean { clean(t) } else { compile(t).0 };
    let h = amatl_render::html::render(&d);
    amatl_render::pdf::pdf(&d).unwrap();
    let (deck, _) = compile(&format!("---\nkind: deck\n---\n\n# S\n\n{t}"));
    amatl_render::pptx::pptx(&deck).unwrap();
    h
}

fn attr<'a>(e: &'a str, name: &str) -> &'a str {
    let from = e.find(&format!(" {name}=\"")).unwrap_or_else(|| panic!("{name} in {e}")) + name.len() + 3;
    &e[from..][..e[from..].find('"').unwrap()]
}

/// Every keyed mark of each frame (or of the one chart), by key.
fn marks(h: &str) -> Vec<BTreeMap<String, String>> {
    let parts: Vec<&str> = if h.contains("<section class=\"frame\"") { h.split("<section class=\"frame\"").skip(1).collect() } else { vec![h] };
    parts
        .into_iter()
        .map(|f| {
            let art = &f[f.find("class=\"art").unwrap()..];
            let art = &art[..art.find("</svg>").unwrap()];
            art.split('<').filter(|e| e.contains("data-key=\"")).map(|e| (attr(e, "data-key").to_string(), e.to_string())).collect()
        })
        .collect()
}

/// The numbers in a path's `d`, as (x, y) corners.
fn corners(e: &str) -> Vec<(f64, f64)> {
    let v: Vec<f64> = attr(e, "d").split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter(|s| !s.is_empty()).map(|s| s.parse().unwrap()).collect();
    v.chunks(2).map(|c| (c[0], c[1])).collect()
}

#[test]
fn degenerate_and_huge_ranges_draw_without_a_panic() {
    let cases: Vec<(&str, Vec<&str>)> = vec![
        ("type=scatter x=x y=y frame=t transition=morph", vec!["t,x,y", "1,1700000000,1", "2,1700000000,3"]),
        ("type=scatter x=x y=y", vec!["t,x,y", "1,1700000000,1", "2,1700000000,3"]),
        ("type=scatter x=x y=y frame=t transition=morph", vec!["t,x,y", "1,5000000,1", "2,5000000,3"]),
        ("type=dot x=x y=y frame=t transition=morph", vec!["t,x,y", "1,s,10000000000000000", "2,s,10000000000000000"]),
        ("type=line x=x y=y", vec!["x,y", "1,1e300", "2,1e300"]),
        ("type=line x=x y=y", vec!["x,y", "-1e300,1", "1e300,2"]),
        ("type=scatter x=x y=y", vec!["x,y", "-1e300,1e-300", "1e300,1e-300"]),
        ("type=scatter x=x y=y", vec!["x,y", "1e-300,1", "1e-300,2"]),
        ("type=bar x=x y=y", vec!["x,y", "a,1e300", "b,-1e300"]),
        ("type=bar x=x y=y stack=true series=s", vec!["x,y,s", "a,1e300,p", "a,1e300,q"]),
        ("type=heatmap x=x y=y series=s", vec!["x,y,s", "a,-1e300,p", "b,1e300,p"]),
        ("type=dot x=x y=y low=l high=h", vec!["x,y,l,h", "a,0,-1e300,1e300"]),
        ("type=bar horizontal=true x=x y=y", vec!["x,y", "a,123456789012", "b,123456789012"]),
        ("type=line x=x y=y low=l high=h", vec!["x,y,l,h", "1,5,5,5", "1,5,5,5"]),
        ("type=heatmap x=x y=y series=s", vec!["x,y,s", "a,7e15,p", "b,7e15,p"]),
    ];
    for (opts, rows) in cases {
        let h = all_outputs(&chart(opts, &rows), false);
        assert!(h.contains("<svg"), "{opts} {rows:?}");
        let art = &h[h.find("class=\"art").unwrap()..];
        assert!(!art.contains("NaN") && !art.contains("inf"), "{opts} {rows:?}");
    }
}

#[test]
fn a_lone_point_shows_its_interval() {
    let h = all_outputs(&chart("type=line x=x y=y low=l high=h frame=t", &["t,x,y,l,h", "1,1,3,1,5", "2,2,4,2,7"]), true);
    for f in marks(&h) {
        let band = f.iter().find(|(k, _)| k.starts_with("band:")).map(|(_, e)| e).expect("a band");
        let c = corners(band);
        let xs = c.iter().map(|p| p.0).fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
        assert!(xs.1 - xs.0 > 1.0, "a band with no width: {band}");
    }
    // The same for a point between two gaps in a static chart.
    let h = all_outputs(&chart("type=line x=x y=y low=l high=h", &["x,y,l,h", "1,3,1,5", "2,NA,NA,NA", "3,4,2,7", "4,NA,NA,NA", "5,4,2,7", "6,5,3,8"]), true);
    let m = &marks(&h)[0];
    let widths: Vec<f64> = m
        .iter()
        .filter(|(k, _)| k.starts_with("band:"))
        .map(|(_, e)| {
            let c = corners(e);
            c.iter().map(|p| p.0).fold(f64::MIN, f64::max) - c.iter().map(|p| p.0).fold(f64::MAX, f64::min)
        })
        .collect();
    assert_eq!(widths.len(), 3, "{m:?}");
    assert!(widths.iter().all(|w| *w > 1.0), "{widths:?}");
}

#[test]
fn a_category_missing_from_one_frame_does_not_break_the_line() {
    let h = all_outputs(&chart(
        "type=line x=stage y=score frame=year transition=morph",
        &["year,stage,score", "2025,A,1", "2025,B,2", "2025,C,4", "2026,A,3", "2026,C,6"],
    ), true);
    let m = marks(&h);
    assert_eq!(m.len(), 2);
    for f in &m {
        let lines: Vec<&String> = f.iter().filter(|(k, _)| k.starts_with("line:")).map(|(_, e)| e).collect();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(corners(lines[0]).len() >= 2, "{lines:?}");
    }
    // An empty cell still breaks it.
    let h = all_outputs(&chart("type=line x=stage y=score", &["stage,score", "A,1", "B,NA", "C,4", "D,5"]), true);
    assert_eq!(marks(&h)[0].keys().filter(|k| k.starts_with("line:")).count(), 2);
}

#[test]
fn ticks_on_a_tight_axis_read_differently() {
    let h = all_outputs(&chart(
        "type=line x=month y=revenue frame=year transition=morph",
        &["year,month,revenue", "2025,1,125100", "2025,2,125110", "2026,1,125120", "2026,2,125130"],
    ), true);
    for f in marks(&h) {
        let ticks: Vec<&String> = f.keys().filter(|k| k.starts_with("tick:")).collect();
        assert!(ticks.len() >= 2, "{ticks:?}");
        let mut u = ticks.clone();
        u.dedup();
        assert_eq!(u.len(), ticks.len(), "{ticks:?}");
    }
    // Round numbers keep their short form.
    let h = all_outputs(&chart("type=bar x=k y=v", &["k,v", "a,20000", "b,1500000"]), true);
    assert!(h.contains("tick:1M") || h.contains("tick:1.5M"), "{h}");
    // A horizontal axis too.
    let h = all_outputs(&chart("type=bar horizontal=true x=k y=v", &["k,v", "a,125100", "b,125130"]), true);
    let t: Vec<String> = marks(&h)[0].keys().filter(|k| k.starts_with("tick:")).cloned().collect();
    let mut u = t.clone();
    u.dedup();
    assert_eq!(u, t);
}

#[test]
fn a_highlighted_category_stays_in_color() {
    for opts in ["type=bar x=month y=A,B highlight=May frame=t", "type=bar x=month y=A,B highlight=May", "type=bar horizontal=true x=month y=A,B highlight=May", "type=dot x=month y=A,B highlight=May"] {
        let rows: &[&str] = if opts.contains("frame") { &["t,month,A,B", "1,May,3,1", "1,June,3,3", "2,May,4,2", "2,June,4,4"] } else { &["month,A,B", "May,3,1", "June,3,3"] };
        let h = all_outputs(&chart(opts, rows), true);
        let m = &marks(&h)[0];
        let fill = |k: &str| {
            let e = m.get(k).unwrap_or_else(|| panic!("{k} in {:?}", m.keys()));
            if e.contains("fill:var(--line)") || e.contains("fill:var(--muted)") { "gray" } else { "color" }
        };
        let p = if opts.contains("dot") { "pt" } else { "bar" };
        assert_eq!(fill(&format!("{p}:A:May")), "color", "{opts}");
        assert_eq!(fill(&format!("{p}:B:May")), "color", "{opts}");
        assert_eq!(fill(&format!("{p}:A:June")), "gray", "{opts}");
        assert_ne!(m[&format!("{p}:A:May")].split("style=").nth(1), m[&format!("{p}:B:May")].split("style=").nth(1), "{opts}");
    }
}

#[test]
fn values_too_large_to_draw_are_refused() {
    for (opts, rows) in [
        ("type=scatter x=x y=y frame=t transition=morph", vec!["t,x,y", "1,1,1e308", "2,2,-1e308"]),
        ("type=line x=x y=y", vec!["x,y", "1e301,1", "2,2"]),
        ("type=bar x=x y=y", vec!["x,y", "a,1", "b,2e305"]),
        ("type=line x=x y=y y-max=1e305", vec!["x,y", "1,1", "2,2"]),
    ] {
        let t = chart(opts, &rows);
        let (_, diags) = compile(&t);
        let d = diags.iter().find(|d| d.code == "N146").unwrap_or_else(|| panic!("{opts}: {diags:?}"));
        assert!(d.span.is_some() && d.help.is_some(), "{d:?}");
        all_outputs(&t, false);
    }
    // Large values that can be drawn still are.
    all_outputs(&chart("type=scatter x=x y=y", &["x,y", "1,1e299", "2,-1e299"]), true);
}

#[test]
fn a_label_left_on_another_arrow_is_reported() {
    let warned = |t: &str| {
        let d = clean(t);
        let (_, w) = amatl_render::pdf::pdf(&d).unwrap();
        w.into_iter().filter(|w| w.code == "N303").collect::<Vec<_>>()
    };
    let w = warned("$$\n\\begin{tikzcd}A \\rar[\"foo\", shift left] \\rar[\"bar\", shift right] & B\\end{tikzcd}\n$$\n");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].message.contains("`bar`") && w[0].span.is_some() && w[0].help.is_some(), "{w:?}");
    // Swapping the label to the outside clears it.
    assert!(warned("$$\n\\begin{tikzcd}A \\rar[\"foo\", shift left] \\rar[\"bar\"', shift right] & B\\end{tikzcd}\n$$\n").is_empty());
}

#[test]
fn a_category_highlight_keeps_the_legend_and_lines_in_color() {
    let h = all_outputs(&chart("type=bar x=month y=A,B highlight=May", &["month,A,B", "May,3,1", "June,3,3"]), true);
    let legend = &h[h.find("class=\"art").unwrap()..];
    assert!(!legend[..legend.find("data-key").unwrap()].contains("fill:var(--line)"), "the legend went gray");
    let h = all_outputs(&chart("type=line x=month y=A,B highlight=May", &["month,A,B", "May,3,1", "June,3,3"]), true);
    let m = &marks(&h)[0];
    assert!(m.iter().filter(|(k, _)| k.starts_with("line:")).all(|(_, e)| !e.contains("stroke:var(--line)")), "{m:?}");
}
