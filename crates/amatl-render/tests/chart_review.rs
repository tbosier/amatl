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

/// The keys of each frame's first drawing, in order and with repeats.
fn keys(h: &str) -> Vec<Vec<String>> {
    let parts: Vec<&str> = if h.contains("<section class=\"frame\"") { h.split("<section class=\"frame\"").skip(1).collect() } else { vec![h] };
    parts
        .into_iter()
        .map(|f| {
            let art = &f[f.find("class=\"art").unwrap()..];
            let art = &art[..art.find("</svg>").unwrap()];
            art.split('<').filter(|e| e.contains("data-key=\"")).map(|e| attr(e, "data-key").to_string()).collect()
        })
        .collect()
}

/// Tick labels must be at least two and all different.
fn distinct_ticks(h: &str, what: &str) {
    for f in keys(h) {
        let t: Vec<&String> = f.iter().filter(|k| k.starts_with("tick:")).collect();
        assert!(t.len() >= 2, "{what}: {t:?}");
        let mut u = t.clone();
        u.sort();
        u.dedup();
        assert_eq!(u.len(), t.len(), "{what}: {t:?}");
    }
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
    distinct_ticks(&h, "line");
    // Round numbers keep their short form.
    let h = all_outputs(&chart("type=bar x=k y=v", &["k,v", "a,20000", "b,1500000"]), true);
    assert!(h.contains("tick:1M") || h.contains("tick:1.5M"), "{h}");
    // A horizontal axis too.
    let h = all_outputs(&chart("type=bar horizontal=true x=k y=v", &["k,v", "a,125100", "b,125130"]), true);
    distinct_ticks(&h, "horizontal");
    // Huge and tiny values get short labels, so the plot keeps its width.
    for (opts, rows) in [
        ("type=bar x=x y=y", vec!["x,y", "a,1e300", "b,-1e300"]),
        ("type=bar x=x y=y", vec!["x,y", "a,3e299", "b,2e299"]),
        ("type=bar horizontal=true x=x y=y", vec!["x,y", "a,1e300", "b,5e299"]),
        ("type=bar x=x y=y", vec!["x,y", "a,3e-300", "b,1e-300"]),
    ] {
        let h = all_outputs(&chart(opts, &rows), true);
        distinct_ticks(&h, opts);
        let m = &marks(&h)[0];
        let bars: Vec<&String> = m.iter().filter(|(k, _)| k.starts_with("bar:")).map(|(_, e)| e).collect();
        assert_eq!(bars.len(), 2, "{opts}");
        for b in bars {
            let size: f64 = attr(b, if opts.contains("horizontal") { "width" } else { "height" }).parse().unwrap();
            let across: f64 = attr(b, if opts.contains("horizontal") { "height" } else { "width" }).parse().unwrap();
            assert!(across > 5.0, "{opts}: {b}");
            let _ = size;
        }
        let ticks: Vec<String> = keys(&h)[0].iter().filter(|k| k.starts_with("tick:")).cloned().collect();
        assert!(ticks.iter().all(|t| t.len() < 24), "{opts}: {ticks:?}");
    }
}

#[test]
fn a_narrow_range_far_from_zero_keeps_its_ticks() {
    for rows in [vec!["t,v", "1700000000.11,1", "1700000000.12,2"], vec!["t,v", "1700000000,1", "1700000000.001,2"]] {
        let h = all_outputs(&chart("type=line x=t y=v", &rows), true);
        let art = &h[h.find("class=\"art").unwrap()..];
        let art = &art[..art.find("</svg>").unwrap()];
        // x tick labels are plain text under the axis.
        let labels: Vec<&str> = art.split("<text").skip(1).map(|t| &t[t.find('>').unwrap() + 1..t.find("</text>").unwrap()]).filter(|t| t.starts_with("1,700,000,000")).collect();
        assert!(!labels.is_empty(), "{rows:?}: {art}");
    }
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
    let h = all_outputs(&chart("type=line x=month y=A,B highlight=May", &["month,A,B", "May,3,1", "June,3,3"]), false);
    let m = &marks(&h)[0];
    assert!(m.iter().filter(|(k, _)| k.starts_with("line:")).all(|(_, e)| !e.contains("stroke:var(--line)")), "{m:?}");
}

#[test]
fn an_empty_cell_on_a_category_axis_breaks_the_line_where_it_was_written() {
    let h = all_outputs(&chart("type=line x=stage y=score series=team", &["stage,score,team", "A,10,X", "D,15,X", "B,20,X", "C,30,X", "A,10,Y", "C,NA,Y", "B,20,Y"]), true);
    let n = keys(&h)[0].iter().filter(|k| k.starts_with("line:Y:")).count();
    assert_eq!(n, 2, "the NA written between A and B must break Y");
    // In order, a missing category alone does not break it.
    let h = all_outputs(&chart("type=line x=stage y=score series=team", &["stage,score,team", "A,10,X", "B,15,X", "C,20,X", "A,10,Y", "C,20,Y"]), true);
    assert_eq!(keys(&h)[0].iter().filter(|k| k.starts_with("line:Y:")).count(), 1);
}

#[test]
fn mixed_highlights_use_the_legend_colors() {
    let h = all_outputs(&chart("type=bar x=month y=A,B highlight=B,May", &["month,A,B", "May,1,2", "June,2,3"]), true);
    let art = &h[h.find("class=\"art").unwrap()..];
    let art = &art[..art.find("</svg>").unwrap()];
    let fill = |e: &str| e.split("fill:").nth(1).map(|f| f[..f.find(|c| c == ';' || c == '"').unwrap()].to_string()).unwrap_or_default();
    // Legend swatches come first, in series order: A then B.
    let rects: Vec<&str> = art.split("<rect").skip(1).map(|r| &r[..r.find('>').unwrap()]).collect();
    let legend: Vec<String> = rects.iter().take_while(|r| !r.contains("data-key")).map(|r| fill(r)).filter(|f| f.starts_with("var(--s") || f.starts_with("var(--line")).collect();
    let m = &marks(&h)[0];
    let bar = |k: &str| fill(&m[k]);
    assert_eq!(legend.len(), 2, "{legend:?}");
    assert_eq!(bar("bar:A:May"), legend[0], "May A has A's legend color");
    assert_eq!(bar("bar:B:May"), legend[1]);
    assert_eq!(bar("bar:B:June"), legend[1]);
    assert_ne!(bar("bar:A:May"), bar("bar:B:May"));
    assert_eq!(bar("bar:A:June"), "var(--line)");
}

#[test]
fn a_category_highlight_a_chart_cannot_show_is_reported() {
    for opts in ["type=line x=month y=A,B highlight=May", "type=heatmap x=month y=A highlight=May"] {
        let (_, d) = compile(&chart(opts, &["month,A,B", "May,1,2", "June,2,3"]));
        let w = d.iter().find(|d| d.code == "N147").unwrap_or_else(|| panic!("{opts}: {d:?}"));
        assert!(w.span.is_some() && w.help.is_some(), "{w:?}");
    }
    let (_, d) = compile(&chart("type=line x=month y=A,B highlight=May frame=t", &["t,month,A,B", "1,May,1,2", "1,June,2,3", "2,May,1,2", "2,June,2,3"]));
    assert!(d.iter().any(|d| d.code == "N147"), "{d:?}");
}

#[test]
fn n146_checks_exactly_the_plotted_columns() {
    // An implicit x is plotted, so it is checked.
    let (_, d) = compile(&chart("type=scatter y=Score", &["X,Score", "1e301,4", "2,8"]));
    assert!(d.iter().any(|d| d.code == "N146"), "{d:?}");
    // A column the chart leaves out is not.
    let (_, d) = compile(&chart("type=bar x=City", &["ID,City,Score", "1e301,Austin,4", "2,Boston,5"]));
    assert!(!d.iter().any(|d| d.code == "N146"), "{d:?}");
    let (_, d) = compile(&chart("type=bar x=City y=Score", &["Big,City,Score", "1e301,Austin,4", "2,Boston,5"]));
    assert!(!d.iter().any(|d| d.code == "N146"), "{d:?}");
    // An implicit y after x is.
    let (_, d) = compile(&chart("type=bar x=City", &["City,Score", "Austin,1e301", "Boston,5"]));
    assert!(d.iter().any(|d| d.code == "N146"), "{d:?}");
}
