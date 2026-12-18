//! `amatl init` for every kind, then check and build, through the real binary.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn amatl() -> Command {
    Command::new(env!("CARGO_BIN_EXE_amatl"))
}

fn scratch(name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("amatl-init-test-{}-{n}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(c: &mut Command) -> Output {
    let o = c.output().unwrap();
    assert!(o.status.success(), "{c:?} failed:\n{}", String::from_utf8_lossy(&o.stderr));
    o
}

fn start(kind: &str, file: &str) -> (PathBuf, PathBuf, String) {
    let root = scratch(kind);
    let dir = root.join("doc");
    let o = run(amatl().args(["init", "--kind", kind]).arg(&dir));
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    let doc = dir.join(file);
    run(amatl().args(["check", "--strict"]).arg(&doc));
    (root, doc, said)
}

#[test]
fn every_kind_passes_strict_check_and_build() {
    for (kind, file, outs) in [
        ("paper", "paper.md", &["html", "pdf"][..]),
        ("report", "report.md", &["html", "pdf"]),
        ("notes", "notes.md", &["html", "pdf"]),
        ("deck", "talk.md", &["html", "pdf", "pptx"]),
        ("explainer", "explainer.md", &["html", "pdf"]),
    ] {
        let (root, doc, said) = start(kind, file);
        assert!(said.contains(&format!("next: amatl build {}", doc.display())), "{said}");
        run(amatl().args(["build", "--strict"]).arg(&doc));
        let stem = file.trim_end_matches(".md");
        for ext in outs {
            let p = doc.parent().unwrap().join("out").join(format!("{stem}.{ext}"));
            assert!(std::fs::metadata(&p).unwrap().len() > 1000, "{} is missing or empty", p.display());
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn explainer_has_an_animated_chart_and_an_animated_equation() {
    let (root, doc, said) = start("explainer", "explainer.md");
    assert!(said.contains("--open"), "{said}");
    let dir = doc.parent().unwrap();
    // One file, with its data inline.
    let files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(files, ["explainer.md"]);
    run(amatl().args(["build", "--strict", "--to", "html"]).arg(&doc));
    let html = std::fs::read_to_string(dir.join("out/explainer.html")).unwrap();
    let figs: Vec<&str> = html.split("<figure class=\"anim\"").skip(1).collect();
    assert_eq!(figs.len(), 2);
    assert!(figs.iter().all(|f| f.contains("data-transition=\"morph\"")));
    // Three frames of the chart and four of the equation, both playing on their own.
    let frames = |f: &str| f.matches("class=\"frame").count();
    assert_eq!((frames(figs[0]), frames(figs[1])), (3, 4));
    assert!(figs.iter().all(|f| f.contains("data-autoplay=\"true\"")));
    assert!(figs[0].contains("data-autoplay=\"true\"") && figs[0].contains("<svg"));
    assert!(figs[1].contains("<math") && figs[1].contains("data-key="));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn init_will_not_overwrite() {
    let (root, doc, _) = start("explainer", "explainer.md");
    std::fs::write(&doc, "mine").unwrap();
    let o = amatl().args(["init", "--kind", "explainer"]).arg(doc.parent().unwrap()).output().unwrap();
    assert!(!o.status.success());
    assert_eq!(std::fs::read_to_string(&doc).unwrap(), "mine");
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn init_will_not_write_through_a_dangling_link() {
    let root = scratch("link");
    let dir = root.join("doc");
    std::fs::create_dir_all(&dir).unwrap();
    let outside = root.join("outside.md");
    std::os::unix::fs::symlink(&outside, dir.join("explainer.md")).unwrap();
    let o = amatl().args(["init", "--kind", "explainer"]).arg(&dir).output().unwrap();
    assert!(!o.status.success());
    assert!(!outside.exists(), "init wrote through the link");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn open_needs_the_web_page() {
    let (root, doc, _) = start("paper", "paper.md");
    let o = amatl().args(["build", "--open", "--to", "pdf"]).arg(&doc).output().unwrap();
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("--open"));
    assert!(!doc.parent().unwrap().join("out").exists(), "nothing should be written");
    std::fs::remove_dir_all(root).unwrap();
}

/// A stand-in for `open` and `xdg-open` that records what it was asked to open.
#[cfg(unix)]
fn fake_opener(bin: &Path, log: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(bin).unwrap();
    for n in ["open", "xdg-open"] {
        let p = bin.join(n);
        std::fs::write(&p, format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", log.display())).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn open_hands_the_web_page_to_the_system() {
    let (root, doc, _) = start("explainer", "explainer.md");
    let bin = root.join("bin");
    let log = root.join("opened.txt");
    fake_opener(&bin, &log);
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
    // A relative document path, so the opener must be given an absolute one.
    let o = run(amatl().current_dir(doc.parent().unwrap()).env("PATH", path).args(["build", "explainer.md", "--open"]));
    let mut opened = String::new();
    for _ in 0..50 {
        opened = std::fs::read_to_string(&log).unwrap_or_default();
        if !opened.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let want = std::fs::canonicalize(doc.parent().unwrap().join("out/explainer.html")).unwrap();
    assert_eq!(std::fs::canonicalize(opened.trim()).unwrap(), want, "{}", String::from_utf8_lossy(&o.stderr));
    assert!(Path::new(opened.trim()).is_absolute());
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn open_without_an_opener_still_builds() {
    let (root, doc, _) = start("explainer", "explainer.md");
    let empty = root.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let o = run(amatl().env("PATH", &empty).args(["build", "--open"]).arg(&doc));
    assert!(String::from_utf8_lossy(&o.stderr).contains("could not open a browser"));
    assert!(doc.parent().unwrap().join("out/explainer.html").exists());
    std::fs::remove_dir_all(root).unwrap();
}
