//! The page script, run under Node with a small stand-in for a browser
//! (`dom.cjs`). These tests check which frame, step and slide the script
//! shows after key presses and links. They do not check painting.

use amatl_core::{assets::NoFiles, Diags};
use std::path::PathBuf;
use std::process::Command;

/// Build `text` to HTML, run `actions` and return the logged states, or
/// `None` when Node is not installed.
fn run(name: &str, text: &str, actions: &str) -> Option<Vec<String>> {
    let d = Diags::default();
    let doc = amatl_core::compile(text, &NoFiles, None, &d);
    let problems = d.take();
    assert!(problems.is_empty(), "{problems:?}");
    let page = amatl_render::html::render(&doc);
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("player-{name}-{}.html", std::process::id()));
    std::fs::write(&file, page).unwrap();
    let dom = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/dom.cjs");
    let out = match Command::new("node").arg(dom).arg(&file).arg(actions).output() {
        Ok(o) => o,
        Err(_) => {
            eprintln!("note: node is not installed, so {name} was not run");
            return None;
        }
    };
    let _ = std::fs::remove_file(&file);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    Some(String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect())
}

fn keys(seq: &[&str]) -> String {
    let mut v = vec![r#"["log"]"#.to_string()];
    for k in seq {
        v.push(format!(r#"["key","{k}"]"#));
        v.push(r#"["log"]"#.to_string());
    }
    format!("[{}]", v.join(","))
}

const DECK: &str = "---\nkind: deck\n---\n\n";
const R: &str = "ArrowRight";
const L: &str = "ArrowLeft";

fn line(rows: &[&str]) -> String {
    format!("::: chart {{type=line x=x y=y frame=t transition=morph}}\n|t|x|y|\n|---|---|---|\n{}\n:::\n", rows.iter().map(|r| format!("|{r}|")).collect::<Vec<_>>().join("\n"))
}

#[test]
fn every_animation_on_a_slide_steps_with_the_arrow_keys() {
    let two = line(&["1|0|2", "1|1|2", "2|0|3", "2|1|4"]);
    let three = line(&["1|0|2", "1|1|2", "2|0|3", "2|1|4", "3|1|5"]);
    let text = format!("{DECK}# First\n\n::::: columns\n:::: column\n{two}::::\n:::: column\n{three}::::\n:::::\n\n---\n\n# Second\n\nVisible\n");
    let Some(got) = run("twocol", &text, &keys(&[R, R, R, L, L, L])) else { return };
    // As in PowerPoint, where frame k of the slide shows frame k of each
    // animation, or its last frame when it has fewer.
    assert_eq!(
        got,
        [
            "#1 | 1/2 1/3 | -",
            "#1 | 2/2 2/3 | -",
            "#1 | 2/2 3/3 | -",
            "#2 | 2/2 3/3 | -",
            "#1 | 2/2 3/3 | -",
            "#1 | 2/2 2/3 | -",
            "#1 | 1/2 1/3 | -",
        ]
    );
}

#[test]
fn an_animation_in_a_reveal_waits_for_its_step() {
    let text = format!("{DECK}# Results\n\n:::: reveal\n::: chart {{type=line x=x y=y frame=day}}\n|day|x|y|\n|---|---|---|\n|1|1|7|\n|2|1|8|\n:::\n::::\n\n---\n\n# Next\n\nText\n");
    let Some(got) = run("reveal", &text, &keys(&[R, R, R, L, L, L])) else { return };
    assert_eq!(got, ["#1 | 1/2 | -", "#1.1 | 1/2 | S", "#1.1 | 2/2 | S", "#2 | 2/2 | S", "#1.1 | 2/2 | S", "#1.1 | 1/2 | S", "#1 | 1/2 | -"]);
}

#[test]
fn frames_before_and_after_a_reveal_keep_their_order() {
    // An animation outside the reveal plays first, then the reveal, then the
    // animation inside it.
    let out = line(&["1|0|1", "2|0|2"]);
    let inner = line(&["1|0|1", "2|0|2"]);
    let text = format!("{DECK}# S\n\n{out}\n:::: reveal\n{inner}::::\n");
    let Some(got) = run("layers", &text, &keys(&[R, R, R, L, L, L])) else { return };
    assert_eq!(got, ["#1 | 1/2 1/2 | -", "#1 | 2/2 1/2 | -", "#1.1 | 2/2 1/2 | S", "#1.1 | 2/2 2/2 | S", "#1.1 | 2/2 1/2 | S", "#1 | 2/2 1/2 | -", "#1 | 1/2 1/2 | -"]);
}

const LABELS: &str = ":::: animation {transition=morph}\n::: frame\n$$ x=1 $$ {#eq:early}\n:::\n::: frame\n$$ y=2 $$ {#eq:late}\n:::\n::::\n\nSee [@eq:late] and [@eq:early].\n";

#[test]
fn an_article_opened_at_a_label_in_a_later_frame_shows_that_frame() {
    let Some(got) = run("hash", LABELS, r##"[["hash","#eq:late"],["start"],["log"],["hash","#eq:early"],["log"],["hash","#eq:late"],["log"]]"##) else { return };
    assert_eq!(got, ["#eq:late | 2/2 | -", "#eq:early | 1/2 | -", "#eq:late | 2/2 | -"]);
}

#[test]
fn a_deck_link_to_a_frame_shows_that_frame() {
    let text = format!("{DECK}# One\n\n{LABELS}\n---\n\n# Two\n\nText\n");
    let Some(got) = run("deckhash", &text, r##"[["hash","#eq:late"],["start"],["log"],["key","ArrowRight"],["log"],["hash","#eq:early"],["log"]]"##) else { return };
    assert_eq!(got, ["#1 | 2/2 | -", "#2 | 2/2 | -", "#1 | 1/2 | -"]);
}

/// Browser printing of a deck, by the page's own display and visibility
/// rules. Layout was checked by eye in Chrome's print to PDF.
#[test]
fn a_printed_deck_keeps_every_slide_and_its_charts() {
    let chart = "::: chart {type=bar x=k y=v}\n| k | v |\n|---|---|\n| a | 1 |\n:::\n";
    let text = format!("{DECK}# One\n\n{chart}\n---\n\n# Two\n\n{chart}\n---\n\n# Three\n\nText\n");
    let acts = r#"[["seen",".slide"],["seen",".chart .art"],["print"],["seen",".slide"],["seen",".chart .art"]]"#;
    let Some(got) = run("print", &text, acts) else { return };
    // On screen one slide shows; on paper every slide and both charts.
    assert_eq!(got, ["100", "10", "111", "11"]);
    // The stand-in has no layout: a fixed, clipped deck would print one page.
    let d = Diags::default();
    let page = amatl_render::html::render(&amatl_core::compile(&text, &NoFiles, None, &d));
    let print = &page[page.find("@media print{").unwrap()..];
    assert!(print[..print.find("\n}").unwrap()].contains("position:static!important;overflow:visible!important"));
}

#[test]
fn a_frame_in_a_hidden_reveal_stays_hidden_and_still() {
    let text = format!("{DECK}# S\n\n:::: reveal\n::: chart {{type=line x=x y=y frame=t autoplay=true}}\n|t|x|y|\n|---|---|---|\n|1|1|7|\n|2|1|8|\n:::\n::::\n");
    let acts = r#"[["motion"],["start"],["seen",".frame.on"],["intersect"],["playing"],["key","ArrowRight"],["seen",".frame.on"],["playing"]]"#;
    let Some(got) = run("hidden", &text, acts) else { return };
    assert_eq!(got, ["0", "still", "1", "playing"]);
}

/// Numbers in a path, in pairs.
fn points(d: &str) -> Vec<(f64, f64)> {
    let v: Vec<f64> = d.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter(|s| !s.is_empty()).map(|s| s.parse().unwrap()).collect();
    v.chunks(2).map(|c| (c[0], c[1])).collect()
}

#[test]
fn an_arrow_that_turns_starts_from_where_it_was() {
    // From the diagrams example: B to C goes from across to down.
    let one = "$$\n\\begin{tikzcd}\nA \\arrow[r, \"f\"] & B \\arrow[r, \"g\"] & C\n\\end{tikzcd}\n$$\n";
    let two = "$$\n\\begin{tikzcd}\nA \\arrow[r, \"f\"] \\arrow[dr, dashed, \"g \\circ f\"'] & B \\arrow[d, \"g\"] \\\\\n & C\n\\end{tikzcd}\n$$\n";
    let text = format!(":::: animation {{transition=morph}}\n::: frame\n{one}:::\n::: frame\n{two}:::\n::::\n");
    let key = "cd B > C: g";
    let at = |t: &str| run("turn", &text, &format!(r#"[["motion"],["start"],["paths","{key}"],["progress",{t}],["next"],["paths","{key}"]]"#));
    let Some(start) = at("0") else { return };
    let Some(end) = at("1") else { return };
    let (before, now) = (points(&start[0]), points(&start[1]));
    assert_eq!(before.len(), now.len(), "{start:?}");
    // At the start of the move the arrow is where the first frame drew it:
    // across, not down.
    for (p, q) in before.iter().zip(&now) {
        assert!((p.0 - q.0).abs() < 0.01 && (p.1 - q.1).abs() < 0.01, "{start:?}");
    }
    let last = points(&end[1]);
    assert!((last[0].0 - last[1].0).abs() < 0.01, "ends down: {end:?}");
}

#[test]
fn a_link_into_a_frame_leaves_the_rest_of_the_slide_to_come() {
    let frames: String = (1..=3).map(|k| format!("::: frame\n$$ x={k} $$ {{#eq:f{k}}}\n:::\n")).collect();
    let text = format!("{DECK}# One\n\n:::: animation\n{frames}::::\n\n::: reveal\nLater\n:::\n\n---\n\n# Two\n\nSee [@eq:f2].\n");
    let Some(got) = run("linkrest", &text, r##"[["hash","#eq:f2"],["start"],["log"],["key","ArrowRight"],["log"],["key","ArrowRight"],["log"],["key","ArrowRight"],["log"]]"##) else { return };
    assert_eq!(got, ["#1 | 2/3 | -", "#1 | 3/3 | -", "#1.1 | 3/3 | S", "#2 | 3/3 | S"]);
}

#[test]
fn an_animation_inside_a_frame_plays_once_its_frame_shows() {
    let inner = ":::: animation\n::: frame\nIn one\n:::\n::: frame\nIn two\n:::\n::::\n";
    let text = format!("{DECK}# One\n\n:::::: animation\n::::: frame\nOut one\n:::::\n::::: frame\n{inner}:::::\n::::::\n\n---\n\n# Two\n\nText\n");
    let Some(got) = run("nested", &text, &keys(&[R, R, R, L, L, L])) else { return };
    assert_eq!(got, ["#1 | 1/2 1/2 | -", "#1 | 2/2 1/2 | -", "#1 | 2/2 2/2 | -", "#2 | 2/2 2/2 | -", "#1 | 2/2 2/2 | -", "#1 | 2/2 1/2 | -", "#1 | 1/2 1/2 | -"]);
}
