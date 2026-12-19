//! `amatl check` and `amatl build` through the real command.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn amatl(args: &[&str], dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_amatl")).args(args).current_dir(dir).output().unwrap()
}

/// A fresh folder holding one document.
fn folder(name: &str, text: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("check-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("doc.md"), text).unwrap();
    d
}

/// The problems a command printed, without its other messages.
fn problems(o: &Output) -> String {
    let s = String::from_utf8_lossy(&o.stderr);
    s.lines().filter(|l| !["wrote ", "note: ", "done in ", "nothing was written"].iter().any(|p| l.starts_with(p)) && !l.ends_with("no problems found")).collect::<Vec<_>>().join("\n")
}

const CHART: &str = "::: chart {type=bar x=k y=v}\n| k | v |\n|---|---|\n| a | 1 |\n| b | 2 |\n:::\n";

#[test]
fn check_and_build_report_the_same_problems() {
    let deck = "---\nkind: deck\n---\n\n# S\n\n";
    let cases = [
        // (name, text, a code it must report)
        ("clean", "# A\n\nText.\n".to_string(), ""),
        ("callout", format!("{deck}:::: note\n{CHART}::::\n"), "N403"),
        ("overflow", format!("{deck}{}", "A paragraph of text.\n\n".repeat(40)), "N401"),
        ("overflow-pptx", format!("{deck}{}", "A paragraph of text.\n\n".repeat(40)), "N402"),
        ("both", format!("{deck}See @fig:x.\n\n:::: note\n{CHART}::::\n"), "N123"),
        ("glyph", "A \u{4e2d} B\n".to_string(), ""),
        ("error", format!("{deck}See [@fig:x].\n\n:::: note\n{CHART}::::\n"), "N104"),
        ("paper", format!(":::: note\n{CHART}::::\n"), ""),
    ];
    for (name, text, code) in cases {
        let d = folder(name, &text);
        for strict in [&[][..], &["--strict"][..]] {
            let check = amatl(&[&["check", "doc.md"], strict].concat(), &d);
            assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "{name}: check wrote something");
            let build = amatl(&[&["build", "doc.md", "--out", "o"], strict].concat(), &d);
            assert_eq!(problems(&check), problems(&build), "{name} {strict:?}");
            assert_eq!(check.status.code(), build.status.code(), "{name} {strict:?}");
            assert!(problems(&check).contains(code), "{name}: {}", problems(&check));
            let stopped = code == "N104" || !strict.is_empty() && !problems(&check).is_empty();
            assert_eq!(check.status.code(), Some(i32::from(stopped)), "{name} {strict:?}");
            if d.join("o").exists() {
                std::fs::remove_dir_all(d.join("o")).unwrap();
            }
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
}

/// Hidden files often hold keys and settings, so no path a document names
/// may reach one, directly, through a hidden folder, or through a link.
#[test]
fn hidden_files_are_never_read() {
    let d = folder("hidden", "");
    std::fs::write(d.join(".env"), "k,v\nSECRET_KEY,4242\n").unwrap();
    std::fs::create_dir_all(d.join(".ssh")).unwrap();
    std::fs::write(d.join(".ssh/keys.csv"), "k,v\nSECRET_SSH,4343\n").unwrap();
    std::fs::write(d.join(".refs.bib"), "@book{b, title={SECRET_BIB}, author={A}, year={2000}}\n").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(".env", d.join("plain.csv")).unwrap();
    std::fs::write(d.join("ok.csv"), "k,v\na,1\nb,2\n").unwrap();
    let doc = "---\nbibliography: .refs.bib\n---\n\n::: table {src=\".env\"}\n:::\n\n::: chart {data=\".ssh/keys.csv\" x=k y=v}\n:::\n\n::: chart {data=\"./.ssh/../ok.csv\" x=k y=v}\n:::\n\n![a](.ssh/x.png)\n\n::: chart {data=\"plain.csv\" x=k y=v}\n:::\n\n::: chart {data=\"ok.csv\" x=k y=v}\n:::\n";
    std::fs::write(d.join("doc.md"), doc).unwrap();
    let check = amatl(&["check", "doc.md"], &d);
    let build = amatl(&["build", "doc.md", "--out", "o"], &d);
    let p = problems(&check);
    assert_eq!(check.status.code(), Some(1), "{p}");
    assert_eq!(build.status.code(), Some(1));
    assert!(!d.join("o").exists());
    // Every hidden path is refused with its own code, at its place.
    assert_eq!(p.matches("error[N165]").count(), if cfg!(unix) { 6 } else { 5 }, "{p}");
    assert!(p.contains("doc.md:2:") && p.contains("doc.md:5:"), "{p}");
    assert!(p.contains("= "), "{p}");
    for secret in ["SECRET", "4242", "4343"] {
        assert!(!p.contains(secret), "{secret}: {p}");
    }
    // A plain file is read, and the files read are listed.
    let ok = amatl(&["check", "ok.md"], &{
        std::fs::write(d.join("ok.md"), "::: chart {data=\"ok.csv\" x=k y=v}\n:::\n").unwrap();
        d.clone()
    });
    assert_eq!(ok.status.code(), Some(0), "{}", problems(&ok));
    assert!(String::from_utf8_lossy(&ok.stderr).contains("note: read ok.csv"), "{}", String::from_utf8_lossy(&ok.stderr));
    std::fs::remove_dir_all(&d).unwrap();
}

/// A document saved straight into the home folder, or into a folder above
/// it, would make the whole home folder its project, so it reads no files.
#[test]
fn a_home_folder_is_not_a_project() {
    let d = folder("home", "::: chart {data=\"ok.csv\" x=k y=v}\n:::\n");
    std::fs::write(d.join("ok.csv"), "k,v\na,1\nb,2\n").unwrap();
    for home in [d.clone(), d.join("inner")] {
        std::fs::create_dir_all(&home).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_amatl")).args(["check", "doc.md"]).env("HOME", &home).current_dir(&d).output().unwrap();
        let p = problems(&o);
        assert_eq!(o.status.code(), Some(1), "{p}");
        assert!(p.contains("error[N166]") && p.contains("doc.md:1:") && p.contains("= "), "{p}");
    }
    let o = Command::new(env!("CARGO_BIN_EXE_amatl")).args(["check", "doc.md"]).env("HOME", d.join("elsewhere")).current_dir(&d).output().unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", problems(&o));
    std::fs::remove_dir_all(&d).unwrap();
}

/// Deep lists, quotes and emphasis are reported at their place, never a
/// crash or a failure inside a writer. Up to the limit, every output is made.
#[test]
fn deep_nesting_is_a_diagnostic() {
    let fences: String = (0..23).map(|i| format!("{} note\n", ":".repeat(30 - i))).collect();
    let ends: String = (0..23).map(|i| format!("{}\n", ":".repeat(8 + i))).collect();
    let deep = [
        ("list150", "- ".repeat(150) + "x\n"),
        ("list2000", "- ".repeat(2000) + "x\n"),
        ("quote4000", "> ".repeat(4000) + "x\n"),
        ("emph", "*a _".repeat(600) + "x" + &"_ b*".repeat(600) + "\n"),
        ("mixed", format!("{fences}- - x\n{ends}")),
    ];
    for (name, text) in deep {
        let d = folder(name, &text);
        let o = amatl(&["check", "doc.md"], &d);
        let p = problems(&o);
        assert_eq!(o.status.code(), Some(1), "{name}: {p}");
        assert!(p.contains("error[N113]") && p.contains("doc.md:") && p.contains("= nest fewer"), "{name}: {p}");
        std::fs::remove_dir_all(&d).unwrap();
    }
    let fine = [
        ("list24", "- ".repeat(24) + "x\n"),
        ("quote24", "> ".repeat(24) + "x\n"),
        ("emph24", "*a _".repeat(12) + "x" + &"_ b*".repeat(12) + "\n"),
        ("fence23", format!("{fences}> x\n{ends}")),
        ("deck24", format!("---\nkind: deck\n---\n\n# S\n\n{}x\n", "> ".repeat(24))),
    ];
    for (name, text) in fine {
        let d = folder(name, &text);
        let o = amatl(&["build", "doc.md", "--strict", "--out", "o"], &d);
        assert_eq!(o.status.code(), Some(0), "{name}: {}", problems(&o));
        std::fs::remove_dir_all(&d).unwrap();
    }
}

#[test]
fn a_link_into_a_frame_that_is_not_printed_warns_and_builds() {
    let text = ":::: animation {print=final}\n::: frame\n$$ x=1 $$ {#eq:early}\n:::\n::: frame\n$$ y=2 $$ {#eq:late}\n:::\n::::\n\nSee [@eq:early].\n\nAlso [this link](#eq:early).\n";
    let d = folder("unprinted", text);
    let check = amatl(&["check", "doc.md"], &d);
    let p = problems(&check);
    assert_eq!(check.status.code(), Some(0), "{p}");
    // One warning for each way of writing the link, each at its place.
    assert_eq!(p.matches("warning[N157]").count(), 2, "{p}");
    assert!(p.contains("doc.md:10:5") && p.contains("doc.md:12:6"), "{p}");
    let build = amatl(&["build", "doc.md", "--out", "o"], &d);
    assert_eq!(build.status.code(), Some(0), "{}", problems(&build));
    assert!(d.join("o/doc.pdf").exists());
    let strict = amatl(&["check", "doc.md", "--strict"], &d);
    assert_eq!(strict.status.code(), Some(1));
    std::fs::remove_dir_all(&d).unwrap();
}
