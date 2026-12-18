//! The `amatl` command.

use amatl_core::assets::DirLoader;
use amatl_core::meta::Kind;
use amatl_core::{Diagnostic, Diags, Document, Severity};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime};

mod preview;

#[derive(Parser)]
#[command(name = "amatl", version, about = "Write once in plain text; publish as PDF, web page and PowerPoint.")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Start a new document from a template.
    Init {
        /// Folder to create. It must be empty or not exist yet.
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// What to start: paper, report, notes, deck, or explainer (a short web page with two animations).
        #[arg(long, default_value = "paper")]
        kind: Starter,
    },
    /// Compile a document to one or more formats.
    Build {
        file: PathBuf,
        /// Formats, separated by commas: pdf, html, pptx. Decks default to all three.
        #[arg(long, value_delimiter = ',')]
        to: Vec<Format>,
        /// Output folder. Defaults to `out` next to the document.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Use this theme instead of the one in the front matter.
        #[arg(long)]
        theme: Option<String>,
        /// Treat warnings as errors.
        #[arg(long)]
        strict: bool,
        /// Open the web page in the default browser after building.
        #[arg(long)]
        open: bool,
    },
    /// Report every problem a build would, without writing anything.
    Check {
        file: PathBuf,
        /// Treat warnings as errors.
        #[arg(long)]
        strict: bool,
    },
    /// Serve a live HTML preview on this computer that rebuilds on save.
    Preview {
        file: PathBuf,
        #[arg(long, default_value_t = 4317)]
        port: u16,
        #[arg(long)]
        theme: Option<String>,
    },
    /// Report the version, bundled fonts and what this build can do.
    Doctor,
    /// Copy the bundled fonts and their licenses into a folder, for installing.
    Fonts {
        #[arg(default_value = "amatl-fonts")]
        dir: PathBuf,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum, Debug)]
enum Format {
    Pdf,
    Html,
    Pptx,
}

#[derive(Clone, Copy, ValueEnum)]
enum Starter {
    Paper,
    Report,
    Notes,
    Deck,
    Explainer,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let r = match cli.cmd {
        Cmd::Init { dir, kind } => init(&dir, kind),
        Cmd::Build { file, to, out, theme, strict, open } => build(&file, &to, out.as_deref(), theme.as_deref(), strict, open),
        Cmd::Check { file, strict } => check(&file, strict),
        Cmd::Preview { file, port, theme } => preview::serve(&file, port, theme),
        Cmd::Doctor => doctor(),
        Cmd::Fonts { dir } => fonts(&dir),
    };
    match r {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

pub struct Compiled {
    pub doc: Document,
    pub diags: Vec<Diagnostic>,
    pub text: String,
    /// The files the document read, in the order it read them.
    pub read: Vec<PathBuf>,
}

/// Read, parse and resolve a document.
pub fn compile(file: &Path, theme: Option<&str>) -> Result<Compiled, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{} is not UTF-8 text", file.display()))?;
    let text = text.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(text);
    if let Some(t) = theme {
        if !amatl_core::theme::exists(t) {
            return Err(format!("no theme `{t}`; themes: {}", amatl_core::theme::NAMES.join(", ")));
        }
    }
    let root = file.parent().map(Path::to_path_buf).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| PathBuf::from("."));
    let loader = DirLoader::new(root, std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from));
    let d = Diags::default();
    let doc = amatl_core::compile(&text, &loader, theme, &d);
    let read = loader.read.into_inner();
    Ok(Compiled { doc, diags: d.take(), text, read })
}

fn name(file: &Path) -> String {
    file.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "document".into())
}

/// Print diagnostics; return true when the build must stop.
fn report(file: &Path, c: &Compiled, extra: &[Diagnostic], strict: bool) -> bool {
    let n = name(file);
    let mut errors = 0;
    let mut warnings = 0;
    for d in c.diags.iter().chain(extra) {
        eprint!("{}", d.render(&n, &c.text));
        match d.severity {
            Severity::Error => errors += 1,
            Severity::Warning => warnings += 1,
        }
    }
    if errors + warnings > 0 {
        let s = |k: usize, w: &str| if k == 1 { format!("1 {w}") } else { format!("{k} {w}s") };
        eprintln!("{} and {}", s(errors, "error"), s(warnings, "warning"));
    }
    errors > 0 || (strict && warnings > 0)
}

/// Each output's extension and bytes, and the warnings making them gave.
type Made = (Vec<(&'static str, Vec<u8>)>, Vec<Diagnostic>);

/// Make every output in memory and print all the problems found on the way.
/// None means the build must stop. `check` and `build` both go through here,
/// so they cannot disagree about a document.
fn outputs(file: &Path, c: &Compiled, to: &[Format], strict: bool) -> Result<Option<Made>, String> {
    if c.diags.iter().any(|d| d.severity == Severity::Error) {
        report(file, c, &[], strict);
        return Ok(None);
    }
    let formats: &[Format] = match to {
        [] if c.doc.meta.kind == Kind::Deck => &[Format::Html, Format::Pdf, Format::Pptx],
        [] => &[Format::Html, Format::Pdf],
        to => to,
    };
    let mut later: Vec<Diagnostic> = vec![];
    let mut rendered = vec![];
    for f in formats {
        let made = match f {
            Format::Html => Ok(("html", (amatl_render::html::render(&c.doc).into_bytes(), vec![]))),
            Format::Pdf => amatl_render::pdf::pdf(&c.doc).map(|r| ("pdf", r)),
            Format::Pptx => amatl_render::pptx::pptx(&c.doc).map(|r| ("pptx", r)),
        };
        match made {
            Ok((ext, (bytes, w))) => {
                later.extend(w);
                rendered.push((ext, bytes));
            }
            Err(e) => {
                report(file, c, &later, strict);
                return Err(e);
            }
        }
    }
    Ok((!report(file, c, &later, strict)).then_some((rendered, later)))
}

/// Say which files went into the outputs, so nothing is published unseen.
fn list_read(c: &Compiled) {
    let mut seen = std::collections::HashSet::new();
    let names: Vec<String> = c.read.iter().filter(|p| seen.insert(*p)).map(|p| p.display().to_string()).collect();
    if !names.is_empty() {
        eprintln!("note: read {}", names.join(", "));
    }
}

fn check(file: &Path, strict: bool) -> Result<ExitCode, String> {
    let c = compile(file, None)?;
    let Some((_, later)) = outputs(file, &c, &[], strict)? else { return Ok(ExitCode::from(1)) };
    list_read(&c);
    if c.diags.is_empty() && later.is_empty() {
        eprintln!("{}: no problems found", name(file));
    }
    Ok(ExitCode::SUCCESS)
}

fn build(file: &Path, to: &[Format], out: Option<&Path>, theme: Option<&str>, strict: bool, open: bool) -> Result<ExitCode, String> {
    if open && !to.is_empty() && !to.contains(&Format::Html) {
        return Err("--open shows the web page; add html to --to".into());
    }
    let t0 = Instant::now();
    let c = compile(file, theme)?;
    // Everything is made first, then every file is written beside its target,
    // and only then are they renamed into place. A render failure, a warning
    // under --strict or a failed write leaves the previous files untouched
    // instead of a mix of old and new.
    let Some((rendered, _)) = outputs(file, &c, to, strict)? else {
        eprintln!("nothing was written");
        return Ok(ExitCode::from(1));
    };
    list_read(&c);
    let default_out = out.is_none();
    let dir = match out {
        Some(o) => o.to_path_buf(),
        None => file.parent().unwrap_or(Path::new(".")).join("out"),
    };
    // A project could ship `out` as a link to somewhere else; the default
    // folder is only used when it is a real folder. Checked now and again
    // just before writing.
    let refuse_link = |d: &Path| -> Result<(), String> {
        if default_out && std::fs::symlink_metadata(d).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!("{} is a symbolic link; pass --out to choose where to write", d.display()));
        }
        Ok(())
    };
    refuse_link(&dir)?;
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "document".into());
    let rendered: Vec<_> = rendered.into_iter().map(|(ext, bytes)| (dir.join(format!("{stem}.{ext}")), bytes)).collect();
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    refuse_link(&dir)?;
    // A target that is a folder would fail at the rename, after other files
    // had been replaced, so it is refused before anything moves.
    if let Some((p, _)) = rendered.iter().find(|(p, _)| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())) {
        eprintln!("nothing was written");
        return Err(format!("{} is a folder; move it or pass --out", p.display()));
    }
    let mut staged = vec![];
    for (path, bytes) in &rendered {
        match stage(path, bytes) {
            Ok(tmp) => staged.push(tmp),
            Err(e) => {
                for t in &staged {
                    let _ = std::fs::remove_file(t);
                }
                eprintln!("nothing was written");
                return Err(e);
            }
        }
    }
    let mut written: Vec<(std::path::PathBuf, usize)> = vec![];
    for (i, ((path, bytes), tmp)) in rendered.iter().zip(&staged).enumerate() {
        if let Err(e) = std::fs::rename(tmp, path) {
            for t in &staged[i..] {
                let _ = std::fs::remove_file(t);
            }
            for (p, _) in &written {
                eprintln!("replaced {}", p.display());
            }
            return Err(format!("cannot write {}: {e}", path.display()));
        }
        written.push((path.clone(), bytes.len()));
    }
    for (p, n) in &written {
        eprintln!("wrote {} ({})", p.display(), size(*n));
        if p.extension().is_some_and(|e| e == "pptx") && !c.doc.meta.pptx_safe_fonts {
            eprintln!("note: the PowerPoint file uses the Amatl fonts. Install them where it will be shown (`amatl fonts DIR` copies them out), or set `pptx-fonts: safe`");
        }
    }
    eprintln!("done in {:.1}s", t0.elapsed().as_secs_f64());
    if open {
        if let Some((p, _)) = written.iter().find(|(p, _)| p.extension().is_some_and(|e| e == "html")) {
            open_in_browser(p);
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn size(n: usize) -> String {
    if n >= 1 << 20 {
        format!("{:.1} MB", n as f64 / (1 << 20) as f64)
    } else {
        format!("{} KB", (n + 1023) / 1024)
    }
}

/// Write `bytes` to a new temporary file beside `path` and return its name;
/// the caller renames it over `path`, so a reader never sees half a file.
/// The name is short and no one else uses it, and the file is created
/// fresh, so a file or link already at that name is never written through
/// or removed, and two builds at once do not share it. The rename replaces
/// the target's directory entry; it does not follow a link there.
pub fn stage(path: &Path, bytes: &[u8]) -> Result<std::path::PathBuf, String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
    let tmp = path.with_file_name(format!(".amatl-{}-{nanos}-{}.part", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    // From here on the file is ours, so removing it on failure is safe.
    if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("cannot write {}: {e}", tmp.display()));
    }
    Ok(tmp)
}

const PAPER: &str = include_str!("../templates/paper.md");
const REPORT: &str = include_str!("../templates/report.md");
const NOTES: &str = include_str!("../templates/notes.md");
const DECK: &str = include_str!("../templates/deck.md");
const BIB: &str = include_str!("../templates/refs.bib");
const DATA: &str = include_str!("../templates/data.csv");
const EXPLAINER: &str = include_str!("../templates/explainer.md");

/// Hand a built web page to the system's opener. The build has already
/// succeeded, so a missing opener is a note, not an error. The opener is not
/// waited for past a moment, since on some systems it runs the browser.
fn open_in_browser(page: &Path) {
    let page = std::path::absolute(page).unwrap_or_else(|_| page.to_path_buf());
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    };
    let mut cmd = std::process::Command::new(opener);
    cmd.arg(&page);
    let failed = |why: String| eprintln!("note: could not open a browser ({why}); open {} yourself", page.display());
    match cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
        Err(e) => failed(e.to_string()),
        Ok(mut child) => {
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(2) {
                match child.try_wait() {
                    // explorer.exe exits with 1 even when it worked.
                    Ok(Some(s)) if !s.success() && !cfg!(windows) => return failed(format!("the opener exited with {s}")),
                    Ok(Some(_)) | Err(_) => return,
                    Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                }
            }
        }
    }
}

fn init(dir: &Path, kind: Starter) -> Result<ExitCode, String> {
    let (file, body) = match kind {
        Starter::Paper => ("paper.md", PAPER),
        Starter::Report => ("report.md", REPORT),
        Starter::Notes => ("notes.md", NOTES),
        Starter::Deck => ("talk.md", DECK),
        Starter::Explainer => ("explainer.md", EXPLAINER),
    };
    // The explainer keeps its data in the document, so it is one file.
    let files: &[(&str, &str)] = match kind {
        Starter::Explainer => &[(file, body)],
        _ => &[(file, body), ("refs.bib", BIB), ("data.csv", DATA)],
    };
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    for &(n, b) in files {
        let p = dir.join(n);
        // symlink_metadata, so a link that points nowhere also counts.
        if std::fs::symlink_metadata(&p).is_ok() {
            return Err(format!("{} already exists; nothing was changed", p.display()));
        }
        let _ = b;
    }
    for &(n, b) in files {
        // create_new never follows a link or replaces a file made since the check.
        use std::io::Write;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dir.join(n))
            .and_then(|mut f| f.write_all(b.as_bytes()))
            .map_err(|e| format!("cannot write {n}: {e}"))?;
    }
    let shown = shell_word(&dir.join(file).to_string_lossy());
    let names: Vec<&str> = files.iter().map(|f| f.0).collect();
    let list = match names.as_slice() {
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        [] => String::new(),
    };
    eprintln!("created {list} in {}", dir.display());
    eprintln!("next: amatl build {shown} --open");
    eprintln!("to see changes as you save: amatl preview {shown}");
    Ok(ExitCode::SUCCESS)
}

/// A path as it can be pasted into a shell.
fn shell_word(s: &str) -> String {
    if s.starts_with('-') {
        return shell_word(&format!("./{s}"));
    }
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+:,@%=".contains(c) || (cfg!(windows) && c == '\\')) {
        s.to_string()
    } else if cfg!(windows) {
        format!("\"{s}\"")
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

fn doctor() -> Result<ExitCode, String> {
    println!("amatl {}", env!("CARGO_PKG_VERSION"));
    println!("outputs: pdf (Typst 0.15.1, embedded), html (self-contained), pptx (Office Open XML)");
    println!("themes: {}", amatl_core::theme::NAMES.join(", "));
    println!("citation styles: {}", amatl_core::cite::STYLES.iter().map(|s| s.0).collect::<Vec<_>>().join(", "));
    println!("bundled fonts:");
    for f in amatl_core::fonts::FONTS {
        println!("  {:<22} {:<34} {:>4} KB", f.family, f.file, f.data.len() / 1024);
    }
    println!("network: never used; documents build offline");
    println!("code execution: none; documents cannot run code");
    match std::env::current_dir().and_then(|d| tempfile_probe(&d)) {
        Ok(()) => println!("current folder: writable"),
        Err(e) => println!("current folder: not writable ({e})"),
    }
    Ok(ExitCode::SUCCESS)
}

fn tempfile_probe(d: &Path) -> std::io::Result<()> {
    let p = d.join(format!(".amatl-probe-{}", std::process::id()));
    std::fs::write(&p, b"")?;
    std::fs::remove_file(&p)
}

fn fonts(dir: &Path) -> Result<ExitCode, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    for f in amatl_core::fonts::FONTS {
        std::fs::write(dir.join(f.file), f.data).map_err(|e| e.to_string())?;
    }
    for (n, t) in amatl_core::fonts::LICENSES {
        std::fs::write(dir.join(n), t).map_err(|e| e.to_string())?;
    }
    eprintln!("copied {} fonts and their licenses to {}", amatl_core::fonts::FONTS.len(), dir.display());
    eprintln!("install them so PowerPoint shows decks in the intended type");
    Ok(ExitCode::SUCCESS)
}

/// Newest modification time under the document's folder, for watching.
/// Files a document can read. Only these trigger a rebuild, so a log, an
/// editor's backup or a build output in the same folder cannot start a loop.
fn input(name: &str) -> bool {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "md" | "markdown" | "bib" | "csv" | "tsv" | "json" | "yaml" | "yml" | "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg")
}

/// The newest modification time among the document's possible inputs.
pub fn stamp(root: &Path) -> SystemTime {
    fn walk(p: &Path, depth: usize, best: &mut SystemTime, budget: &mut usize) {
        let Ok(rd) = std::fs::read_dir(p) else { return };
        for e in rd.flatten() {
            if *budget == 0 {
                return;
            }
            *budget -= 1;
            let name = e.file_name();
            let n = name.to_string_lossy();
            if n.starts_with('.') || n == "out" || n == "target" || n == "node_modules" {
                continue;
            }
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                if depth < 3 {
                    walk(&e.path(), depth + 1, best, budget);
                }
            } else if !input(&n) {
                continue;
            } else if let Ok(t) = m.modified() {
                if t > *best {
                    *best = t;
                }
            }
        }
    }
    let mut best = SystemTime::UNIX_EPOCH;
    let mut budget = 5000;
    walk(root, 0, &mut best, &mut budget);
    best
}

pub const POLL: Duration = Duration::from_millis(350);
