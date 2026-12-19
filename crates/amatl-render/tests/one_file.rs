//! One data table to an animated chart, from source text to every output.

use amatl_core::ir::{BlockKind, Frame, Transition};
use amatl_core::{assets::NoFiles, Diagnostic, Diags, Document, Severity};
use std::collections::{BTreeMap, BTreeSet};

fn compile(t: &str) -> (Document, Vec<Diagnostic>) {
    let d = Diags::default();
    let doc = amatl_core::compile(t, &NoFiles, None, &d);
    (doc, d.take())
}

fn chart(options: &str, rows: &[&str]) -> String {
    let cells = |r: &str| format!("| {} |\n", r.split(',').collect::<Vec<_>>().join(" | "));
    let rule = format!("|{}\n", "---|".repeat(rows[0].split(',').count()));
    let body: String = rows[1..].iter().map(|r| cells(r)).collect();
    format!("::: chart {{#fig:a {options}}}\n{}{rule}{body}\nCaption.\n:::\n\nSee [@fig:a].\n", cells(rows[0]))
}

/// The same chart on the only content slide of a deck.
fn deck(options: &str, rows: &[&str]) -> String {
    format!("---\nkind: deck\ntitle: T\n---\n\n# One\n\n{}", chart(options, rows).replace("\n\nSee [@fig:a].", ""))
}

fn clean(t: &str) -> Document {
    let (doc, diags) = compile(t);
    assert!(diags.is_empty(), "{diags:?}");
    doc
}

fn frames(d: &Document) -> &[Frame] {
    match &d.blocks[0].kind {
        BlockKind::Animation { frames, .. } => frames,
        k => panic!("{k:?}"),
    }
}

fn titles(d: &Document) -> Vec<&str> {
    frames(d).iter().map(|f| f.title.as_str()).collect()
}

fn attr<'a>(e: &'a str, name: &str) -> &'a str {
    let from = e.find(&format!(" {name}=\"")).unwrap_or_else(|| panic!("{name} in {e}")) + name.len() + 3;
    &e[from..][..e[from..].find('"').unwrap()]
}

/// Every keyed mark of each frame, by key, as it is written in the page.
fn marks(d: &Document) -> Vec<BTreeMap<String, String>> {
    let h = amatl_render::html::render(d);
    h.split("<section class=\"frame\"")
        .skip(1)
        .map(|f| {
            let art = &f[f.find("class=\"art a1\"").unwrap()..];
            let art = &art[..art.find("</svg>").unwrap()];
            art.split('<').filter(|e| e.contains("data-key=\"")).map(|e| (attr(e, "data-key").to_string(), e.to_string())).collect()
        })
        .collect()
}

/// The path each point takes through the frames, sorted so that the names
/// of the keys do not matter.
fn paths(d: &Document) -> Vec<Vec<(f64, f64)>> {
    let spot = |e: &String| (attr(e, "cx").parse().unwrap(), attr(e, "cy").parse().unwrap());
    let m = marks(d);
    let keys: BTreeSet<&String> = m.iter().flat_map(|f| f.keys()).filter(|k| k.starts_with("pt:")).collect();
    let mut v: Vec<Vec<(f64, f64)>> = keys.iter().map(|k| m.iter().filter_map(|f| f.get(*k).map(spot)).collect()).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

fn error(t: &str) -> Diagnostic {
    let (_, diags) = compile(t);
    diags.into_iter().find(|d| d.severity == Severity::Error).expect("an error")
}

fn slides(d: &Document) -> Vec<String> {
    use std::io::Read;
    let (bytes, warnings) = amatl_render::pptx::pptx(d).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut read = |n: usize| {
        let mut s = String::new();
        z.by_name(&format!("ppt/slides/slide{n}.xml")).ok()?.read_to_string(&mut s).unwrap();
        Some(s)
    };
    (1..).map_while(&mut read).collect()
}

const DOTS: &[&str] = &["step,dot,x,y", "1,a,1,1", "1,b,2,5", "1,c,8,3", "2,a,4,4", "2,b,2,2", "2,c,9,9", "10,a,0,1", "10,b,5,5", "10,c,3,7"];

#[test]
fn one_table_becomes_the_animation_block() {
    let d = clean(&chart("type=scatter x=x y=y frame=step id=dot transition=morph duration=1s hold=3s", DOTS));
    let BlockKind::Animation { transition, duration_ms, hold_ms, number, caption, .. } = &d.blocks[0].kind else { panic!() };
    assert_eq!((*transition, *duration_ms, *hold_ms), (Transition::Morph, 1000, 3000));
    assert_eq!((number.as_deref(), amatl_core::ir::plain(caption).as_str()), (Some("1"), "Caption."));
    // Numbers play in rising order, not as text.
    assert_eq!(titles(&d), ["1", "2", "10"]);
    let h = amatl_render::html::render(&d);
    assert_eq!(h.matches("<figcaption>").count(), 1);
    assert!(h.contains("href=\"#fig:a\">Figure 1</a>"));
    assert!(h.contains("aria-label=\"Scatter plot of y by x, 3 steps\""));
    assert!(amatl_render::pdf::pdf(&d).unwrap().1.is_empty());
}

#[test]
fn shuffled_rows_move_the_same_points() {
    let opts = "type=scatter x=x y=y frame=step id=dot transition=morph";
    let want = paths(&clean(&chart(opts, DOTS)));
    assert_eq!(want.len(), 3);
    assert!(want.iter().all(|p| p.len() == 3));
    for by in 1..9 {
        let mut rows = DOTS.to_vec();
        rows[1..].rotate_left(by);
        rows[1..].swap(0, 4);
        assert_eq!(paths(&clean(&chart(opts, &rows))), want, "rotated by {by}");
    }
}

#[test]
fn every_chart_type_keeps_its_scales_between_frames() {
    let cat = &["t,k,s,v,lo,hi", "one,a,p,2,1,3", "one,b,p,3,2,4", "two,a,p,60,50,70", "two,b,q,80,70,90", "two,c,q,9,8,10"];
    let num = &["t,k,s,v,lo,hi", "one,1,p,2,1,3", "one,2,p,3,2,4", "two,1,p,60,50,70", "two,7,q,80,70,90", "two,9,q,9,8,10"];
    for (ty, rows) in [
        ("line", num),
        ("line", cat),
        ("scatter", num),
        ("bar", cat),
        ("bar horizontal=true", cat),
        ("bar stack=true", cat),
        ("dot", cat),
        ("histogram", cat),
        ("heatmap", cat),
    ] {
        let iv = if ty.contains("stack") || ty == "heatmap" { "" } else { " low=lo high=hi" };
        let d = clean(&chart(&format!("type={ty} x=k y=v series=s frame=t{iv}"), rows));
        assert_eq!(titles(&d), ["one", "two"]);
        // Everything that is not data: grid, ticks, categories, legend.
        let still = |f: &Frame| {
            let BlockKind::Visual { visual, .. } = &f.blocks[0].kind else { panic!() };
            let axis = |k: &str| k.starts_with("grid:") || k.starts_with("tick:") || k.starts_with("cat:");
            let values = ty == "heatmap";
            let sc = visual.draw(480.0, None, 12.0);
            sc.items
                .iter()
                .filter(|i| axis(&i.key) || (i.key.is_empty() && i.tip.is_empty() && !(values && matches!(i.fill, amatl_core::scene::Paint::OnRamp(_)))))
                .map(|i| format!("{:?} {:?}", i.shape, i.fill))
                .collect::<Vec<_>>()
        };
        let (a, b) = (still(&frames(&d)[0]), still(&frames(&d)[1]));
        assert!(a.len() > 3, "{ty}: {a:?}");
        assert_eq!(a, b, "{ty}");
        assert!(amatl_render::pdf::pdf(&d).unwrap().1.is_empty(), "{ty}");
    }
}

#[test]
fn a_series_keeps_its_color_when_an_earlier_one_is_missing() {
    let d = clean(&chart("type=scatter x=x y=y series=s frame=t", &["t,s,x,y", "1,p,1,1", "1,q,2,2", "2,q,3,3"]));
    let m = marks(&d);
    assert!(m[0]["pt:q:0"].contains("var(--s2)") && m[1]["pt:q:0"].contains("var(--s2)"));
    let h = amatl_render::html::render(&d);
    assert!(h.contains("Scatter plot of y by x for q. Values run from 3 to 3."), "a frame describes only what it shows");
}

#[test]
fn heatmap_colors_mean_the_same_in_every_frame() {
    let fill = |opts: &str, rows: &[&str]| {
        let m = marks(&clean(&chart(&format!("type=heatmap x=k y=v series=s frame=t{opts}"), rows)));
        m.iter().map(|f| attr(&f["cell:p:a"], "style").to_string()).collect::<Vec<_>>()
    };
    let f = fill("", &["t,k,s,v", "1,a,p,5", "1,b,p,0", "2,a,p,5", "2,b,p,10"]);
    assert_eq!(f[0], f[1], "5 is 5 in both frames");
    let f = fill(" y-min=0 y-max=100", &["t,k,s,v", "1,a,p,0", "2,a,p,50"]);
    let g = fill(" y-min=0 y-max=100", &["t,k,s,v", "1,a,p,0", "2,a,p,100"]);
    assert!(f[0] == g[0] && f[1] != g[1], "y-min and y-max set the color range");
}

#[test]
fn a_missing_series_stays_in_the_legend() {
    let d = clean(&chart("type=line x=x y=y series=s frame=t", &["t,s,x,y", "1,A,1,1", "1,A,2,2", "1,B,1,9", "1,B,2,10", "2,B,1,9", "2,B,2,10"]));
    for f in frames(&d) {
        let BlockKind::Visual { visual, .. } = &f.blocks[0].kind else { panic!() };
        let names = visual.draw(480.0, None, 12.0).items.iter().filter(|i| matches!(&i.shape, amatl_core::scene::Shape::Text { text, .. } if text == "A" || text == "B")).count();
        assert_eq!(names, 2, "{}", f.title);
    }
}

#[test]
fn a_lone_point_on_a_line_is_visible() {
    let mut rows = vec!["t,x,y".to_string(), "1,1,7".to_string()];
    rows.extend((1..14).map(|x| format!("2,{x},{x}")));
    let m = marks(&clean(&chart("type=line x=x y=y frame=t", &rows.iter().map(String::as_str).collect::<Vec<_>>())));
    assert!(m[0].contains_key("pt:y:0"), "{:?}", m[0].keys());
}

#[test]
fn a_description_names_the_column_it_shows() {
    let h = amatl_render::html::render(&clean(&chart("type=line x=x y=profit,loss frame=t", &["t,x,profit,loss", "1,1,10,NA", "2,1,NA,90"])));
    assert!(h.contains("Line chart of profit, loss by x for loss. Values run from 90 to 90."));
}

#[test]
fn a_point_may_change_series() {
    let d = clean(&chart("type=scatter x=x y=y series=s frame=t id=who transition=morph", &["t,who,s,x,y", "1,ann,p,1,1", "1,bo,q,2,2", "2,ann,q,3,3", "2,bo,q,2,2"]));
    let m = marks(&d);
    let ann = m[0].iter().find(|(_, e)| e.contains("var(--s1)")).unwrap().0;
    assert!(m[1][ann].contains("var(--s2)"));
}

#[test]
fn lines_say_which_corner_is_which() {
    let rows: Vec<String> =
        std::iter::once("t,x,y".to_string()).chain((0..20).map(|x| format!("1,{x},{x}"))).chain((5..40).map(|x| format!("2,{x},{}", x * x))).collect();
    let d = clean(&chart("type=line x=x y=y frame=t transition=morph", &rows.iter().map(String::as_str).collect::<Vec<_>>()));
    let m = marks(&d);
    let ids = |f: usize| attr(&m[f]["line:y:0"], "data-corners").split(' ').map(|i| i.parse::<u32>().unwrap()).collect::<Vec<_>>();
    assert_eq!(ids(0), (0..20).collect::<Vec<_>>());
    assert_eq!(ids(1), (5..40).collect::<Vec<_>>(), "x values name the points of a line");
    // A chart that stands alone does not carry them.
    assert!(!amatl_render::html::render(&clean(&chart("type=line x=x y=y", &["x,y", "1,2", "2,3"]))).contains("data-corners=\""));
}

#[test]
fn titles_come_from_a_column_or_a_pattern() {
    let rows = &["t,name,x,y", "2026-02,Second,1,1", "2026-01,First,1,2", "2026-02,Second,2,3"];
    assert_eq!(titles(&clean(&chart("type=line x=x y=y frame=t", rows))), ["2026-01", "2026-02"]);
    assert_eq!(titles(&clean(&chart("type=line x=x y=y frame=t frame-title=name", rows))), ["First", "Second"]);
    assert_eq!(titles(&clean(&chart("type=line x=x y=y frame=t frame-title=\"Month {}\"", rows))), ["Month 2026-01", "Month 2026-02"]);
    let e = error(&chart("type=line x=x y=y frame=t frame-title=name", &["t,name,x,y", "1,One,1,1", "1,Uno,2,1", "2,Two,1,1"]));
    assert!(e.message.contains("two titles"), "{e:?}");
    // Words keep the order of the table.
    assert_eq!(titles(&clean(&chart("type=bar x=x y=y frame=t", &["t,x,y", "z,1,1", "a,1,2", "z,2,3", "b,1,1"]))), ["z", "a", "b"]);
}

#[test]
fn outputs_hold_only_plotted_columns() {
    let rows = &["secret_frame,patient,x,y,salary", "1,Jane Roe,1,1,90210", "1,John Doe,2,3,80085", "2,Jane Roe,4,5,90210", "2,John Doe,3,6,80085"];
    let d = clean(&deck("type=scatter x=x y=y frame=secret_frame id=patient transition=morph", rows));
    let html = amatl_render::html::render(&d);
    let all = html.clone() + &slides(&d).concat();
    for hidden in ["Jane", "John", "patient", "salary", "90210", "80085", "secret_frame"] {
        assert!(!all.contains(hidden), "{hidden}");
    }
    // One table per frame, with that frame's rows.
    let tables: Vec<&str> = html.split("<details class=\"data\">").skip(1).map(|t| &t[..t.find("</details>").unwrap()]).collect();
    assert_eq!(tables.len(), 2);
    for t in tables {
        assert_eq!((t.matches("<th").count() - t.matches("<thead").count(), t.matches("<td").count()), (2, 4), "{t}");
    }
    assert!(html.contains("<td class=\"r\">1</td><td class=\"r\">1</td>") && html.contains("<td class=\"r\">4</td><td class=\"r\">5</td>"));
    // A hidden column never becomes the x axis just because no other is left.
    assert!(error(&chart("type=line y=t frame=t id=patient", &["patient,t", "Jane Roe,1", "John Doe,2"])).message.contains("set x="));
}

#[test]
fn a_column_before_x_is_never_plotted_by_default() {
    // An omitted y takes the columns after x, as documented, never one before it.
    let rows = &["client_id,year,sales,group,t", "781239,2025,12,A,1", "781240,2026,15,A,1", "781241,2025,14,A,2", "781242,2026,16,A,2"];
    let (d, diags) = compile(&deck("type=line x=year series=group frame=t", rows));
    // The column left out is named, since 0.2.0 could have plotted it.
    assert_eq!(diags.iter().map(|d| d.code).collect::<Vec<_>>(), ["N167"], "{diags:?}");
    assert!(diags[0].message.contains("`client_id`") && diags[0].help.is_some(), "{diags:?}");
    let all = amatl_render::html::render(&d) + &slides(&d).concat();
    for hidden in ["client_id", "781239", "781242"] {
        assert!(!all.contains(hidden), "{hidden}");
    }
    assert!(all.contains("sales"));
    let (d, diags) = compile(&deck("type=bar x=k", &["secret,k,v", "90210,a,1", "80085,b,2"]));
    assert_eq!(diags.iter().map(|d| d.code).collect::<Vec<_>>(), ["N167"], "{diags:?}");
    // With y named, or nothing before x, there is nothing to say.
    clean(&deck("type=bar x=k y=v", &["secret,k,v", "90210,a,1", "80085,b,2"]));
    clean(&deck("type=bar x=k", &["k,v", "a,1", "b,2"]));
    let all = amatl_render::html::render(&d) + &slides(&d).concat();
    assert!(!all.contains("90210") && !all.contains("secret"), "{all}");
    // With nothing after x there is nothing to plot, so it is an error.
    assert!(error(&chart("type=bar x=k", &["v,k", "1,a", "2,b"])).message.contains("set y="));
}

#[test]
fn a_very_wide_table_is_refused_quickly() {
    // Too many series is found before every column is looked up.
    for (n, opts) in [(40_000, "type=line"), (10_000, "type=line highlight=c5")] {
        let head: Vec<String> = (0..n).map(|i| format!("c{i}")).collect();
        let row: Vec<String> = (0..n).map(|i| i.to_string()).collect();
        let rows = [head.join(","), row.join(",")];
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let t0 = std::time::Instant::now();
        let (_, diags) = compile(&chart(opts, &rows));
        let took = t0.elapsed().as_secs_f64();
        // With highlight= the gray series are allowed; it must still be quick.
        assert!(opts.contains("highlight") || diags.iter().any(|d| d.severity == Severity::Error), "{opts}");
        eprintln!("{opts}: {took:.2}s");
        assert!(took < 5.0, "{opts}: {took}s");
    }
}

#[test]
fn powerpoint_slides_name_the_same_point_the_same_way() {
    let mut rows = DOTS.to_vec();
    rows[1..].reverse();
    let s = slides(&clean(&deck("type=scatter x=x y=y frame=step id=dot transition=morph", &rows)));
    assert_eq!(s.len(), 4, "a title slide and three frames");
    // Point a goes (1, 1), (4, 4), (0, 1): its description says where it is.
    let name = |slide: &str, at: &str| {
        let i = slide.find(&format!("descr=\"y {at}\"")).unwrap_or_else(|| panic!("{at} in {slide}"));
        slide[..i].rsplit("name=\"").next().unwrap().trim_end_matches("\" ").to_string()
    };
    let a = name(&s[1], "(1, 1)");
    assert!(a.starts_with("!!pt:"), "{a}");
    assert_eq!(a, name(&s[2], "(4, 4)"));
    assert_eq!(a, name(&s[3], "(0, 1)"));
    assert!(!s[1].contains("p159:morph") && s[2].contains("p159:morph") && s[3].contains("p159:morph"));
}

#[test]
fn unclear_frames_and_ids_are_reported() {
    let sc = "type=scatter x=x y=y frame=t transition=morph";
    for (opts, rows, says) in [
        (format!("{sc} id=i"), vec!["t,i,x,y", "1,a,1,1", "1,a,2,2", "2,a,1,1"], "rows 1 and 2 both have `i` \"a\""),
        (format!("{sc} id=i"), vec!["t,i,x,y", "1,a,1,1", "2,,2,2"], "row 2 has no value in `i`"),
        (format!("{sc} id=who"), vec!["t,i,x,y", "1,a,1,1", "2,a,2,2"], "no column `who`"),
        (sc.into(), vec!["t,x,y", "1,1,1", "NA,2,2"], "row 2 has no value in `t`"),
        (sc.into(), vec!["t,x,y", "1,1,1", "1,2,2"], "at least two frames"),
        (sc.replace("=t ", "=q "), vec!["t,x,y", "1,1,1", "2,2,2"], "no column `q`"),
        ("type=bar x=x y=y frame=t id=x".into(), vec!["t,x,y", "1,1,1", "2,2,2"], "line and scatter"),
        ("type=scatter x=x y=y id=x".into(), vec!["x,y", "1,1", "2,2"], "only together with frame="),
        ("type=scatter x=x y=y transition=morph".into(), vec!["x,y", "1,1", "2,2"], "only together with frame="),
        ("type=line x=x y=y frame=t".into(), vec!["t,x,y", "1,1,1", "2,2,oops"], "row 2 of `y`"),
    ] {
        let e = error(&chart(&opts, &rows));
        assert!(e.message.contains(says), "{opts}: {e:?}");
        assert!(e.span.is_some());
    }
    // The same id in two series is two points.
    clean(&chart(&format!("{sc} series=s id=i"), &["t,s,i,x,y", "1,p,a,1,1", "1,q,a,2,2", "2,p,a,1,1"]));
    let warned = |t: &str, says: &str| {
        let (_, diags) = compile(t);
        assert!(diags.len() == 1 && diags[0].code == "N145" && diags[0].severity == Severity::Warning && diags[0].message.contains(says), "{diags:?}");
    };
    let grows = &["t,x,y", "1,1,1", "2,2,2", "2,3,3"];
    warned(&chart(sc, grows), "not clear which point");
    clean(&chart(&sc.replace(" transition=morph", ""), grows));
    warned(&chart(&sc.replace("scatter", "line"), &["t,x,y", "1,1,1", "1,1,2", "2,2,2"]), "at one place");
    warned(&chart("type=scatter x=x y=y frame=t id=i", &["t,i,x,y", "1,a,1,1", "2,a,2,2"]), "no effect");
}

#[test]
fn a_small_table_cannot_ask_for_a_huge_page() {
    let line = |v: &[String]| chart("type=line x=x y=y frame=t", &v.iter().map(String::as_str).collect::<Vec<_>>());
    let many: Vec<String> = std::iter::once("t,x,y".to_string()).chain((0..61).map(|t| format!("{t},1,1"))).collect();
    assert!(error(&line(&many)).message.contains("at most 60 frames"));
    assert_eq!(frames(&clean(&line(&many[..61]))).len(), 60);
    let heat: Vec<String> = std::iter::once("t,x,s,v".to_string()).chain((0..2400).map(|i| format!("{},{},{i},1", i % 60, i % 400))).collect();
    let t = chart("type=heatmap x=x y=v series=s frame=t", &heat.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(error(&t).message.contains("too much to draw"));
    let long = format!("t,x,y\n{},1,1\nb,1,1\n", "a".repeat(1_000_000)).replace('\n', "\u{1}");
    let rows: Vec<&str> = long.trim_end_matches('\u{1}').split('\u{1}').collect();
    let t = chart(&format!("type=line x=x y=y frame=t frame-title=\"{}\"", "{}".repeat(10_000)), &rows);
    assert!(error(&t).message.contains("too long"));
    assert!(error(&chart("type=line x=x y=y,y frame=t", &["t,x,y", "1,1,1", "2,1,1"])).message.contains("twice"));
}

#[test]
fn the_example_in_the_docs_works_as_written() {
    let docs = include_str!("../../../docs/language.md");
    let at = docs.find("::: chart {#fig:shops").unwrap();
    let d = clean(&docs[at..][..docs[at..].find("\n```").unwrap() + 1]);
    assert_eq!(titles(&d), ["2024", "2025", "2026"]);
}

#[test]
fn different_marks_never_share_a_name() {
    // A colon in a series or a category must not make two marks one.
    let names = |text: &str| {
        let d = clean(text);
        let h = amatl_render::html::render(&d);
        let html: Vec<Vec<String>> = h
            .split("<section class=\"frame\"")
            .skip(1)
            .map(|f| f.split("data-key=\"").skip(1).map(|k| k[..k.find('"').unwrap()].to_string()).filter(|k| k.starts_with("bar:") || k.starts_with("pt:")).collect())
            .collect();
        let pptx: Vec<Vec<String>> = slides(&d)[1..]
            .iter()
            .map(|s| s.split("name=\"!!").skip(1).map(|k| k[..k.find('"').unwrap()].to_string()).filter(|k| k.starts_with("bar:") || k.starts_with("pt:")).collect())
            .collect();
        (html, pptx)
    };
    let bars = deck("type=bar x=time y=count series=zone frame=t transition=morph", &["t,time,count,zone", "1,00,20,UTC:09", "2,09:00,40,UTC"]);
    let dots = deck("type=scatter x=x y=y series=s id=p frame=t transition=morph", &["t,x,y,s,p", "1,1,1,a:b,c", "2,2,2,a,b:c"]);
    // In a diagram, node `a:0` and the first line of node `a`; edges a>b to
    // c and a to b>c.
    let flow = "::: diagram\n\"a\" -> \"a:0\"\n\"a>b\" -> \"c\"\n\"a\" -> \"b>c\"\n:::\n";
    let d = clean(flow);
    let h = amatl_render::html::render(&d);
    let keys: Vec<&str> = h.split("data-key=\"").skip(1).map(|k| &k[..k.find('"').unwrap()]).collect();
    let unique: BTreeSet<&str> = keys.iter().copied().collect();
    assert_eq!(keys.len(), unique.len(), "{keys:?}");
    for text in [bars, dots] {
        let (html, pptx) = names(&text);
        assert_eq!(html.len(), 2, "{html:?}");
        assert!(html[0].iter().all(|k| !html[1].contains(k)), "{html:?}");
        assert_eq!(pptx.len(), 2, "{pptx:?}");
        assert!(pptx[0].iter().all(|k| !pptx[1].contains(k)), "{pptx:?}");
    }
}

#[test]
fn different_diagram_parts_never_share_a_key() {
    let keys = |h: &str| -> Vec<Vec<String>> {
        h.split("<section class=\"frame\"").skip(1).map(|f| f.split("data-key=\"").skip(1).map(|k| k[..k.find('"').unwrap()].to_string()).collect()).collect()
    };
    let frames = |a: &str, b: &str| format!(":::: animation {{transition=morph}}\n::: frame\n$$\n\\begin{{tikzcd}}{a}\\end{{tikzcd}}\n$$\n:::\n::: frame\n$$\n\\begin{{tikzcd}}{b}\\end{{tikzcd}}\n$$\n:::\n::::\n");
    // Arrows between different objects, whose names only join the same way.
    let cases = [
        (r#"\text{A > B} \rar["f"] & C"#, r#"A \rar["f"] & \text{B > C}"#),
        (r#"A \rar["f, g"] & B"#, r#"A \rar["f"', "g"] & B"#),
        (r#"A \rar["f label 0"] & B"#, r#"A \rar["f"] & B"#),
    ];
    for (a, b) in cases {
        let k = keys(&amatl_render::html::render(&clean(&frames(a, b))));
        let arrows = |f: &Vec<String>| f.iter().filter(|k| k.contains("&gt;")).cloned().collect::<BTreeSet<_>>();
        assert!(arrows(&k[0]).is_disjoint(&arrows(&k[1])), "{a} / {b}: {k:?}");
    }
    // Within one diagram: a second A and an object named A-2.
    let k = keys(&amatl_render::html::render(&clean(&frames(r#"A & A & \text{A-2}"#, "A"))));
    let set: BTreeSet<&String> = k[0].iter().collect();
    assert_eq!(set.len(), k[0].len(), "{k:?}");
}
