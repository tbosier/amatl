//! The first things a reader copies must build as they are.

use std::path::{Path, PathBuf};
use std::process::Command;

fn folder(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("readme-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn amatl(args: &[&str], dir: &Path) {
    let o = Command::new(env!("CARGO_BIN_EXE_amatl")).args(args).current_dir(dir).output().unwrap();
    assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn the_opening_example_builds_from_one_file() {
    let readme = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../README.md")).unwrap().replace("\r\n", "\n");
    let from = readme.find("```markdown\n").expect("the README opens with an example") + "```markdown\n".len();
    let example = &readme[from..from + readme[from..].find("\n```").unwrap() + 1];
    let d = folder("example");
    std::fs::write(d.join("talk.md"), example).unwrap();
    amatl(&["build", "--strict", "talk.md"], &d);
    for f in ["talk.pdf", "talk.html", "talk.pptx"] {
        assert!(d.join("out").join(f).metadata().unwrap().len() > 1000, "{f}");
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn every_starter_document_builds() {
    for (kind, file) in [("paper", "paper.md"), ("report", "report.md"), ("notes", "notes.md"), ("deck", "talk.md")] {
        let d = folder(kind);
        amatl(&["init", "--kind", kind, "doc"], &d);
        amatl(&["build", "--strict", file], &d.join("doc"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
