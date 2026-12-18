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
