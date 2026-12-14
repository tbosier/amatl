//! A live preview on 127.0.0.1. The document page is served unchanged inside
//! a frame; a small outer page asks for the build number and reloads the
//! frame when it changes. Nothing listens beyond this computer.

use crate::{compile, stamp, POLL};
use amatl_core::esc;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

const SHELL_JS: &str = "let v=null;const f=document.getElementById('d');async function t(){try{const r=await fetch('/v',{cache:'no-store'});const n=await r.text();if(v!==null&&n!==v){const y=f.contentWindow?f.contentWindow.scrollY:0;f.onload=()=>{try{f.contentWindow.scrollTo(0,y)}catch(e){}};f.src='/doc?'+n;}v=n;}catch(e){}setTimeout(t,400)}t();";

struct State {
    version: u64,
    html: String,
}

fn render(file: &Path, theme: Option<&str>) -> String {
    let name = file.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    match compile(file, theme) {
        Err(e) => problem_page(&[e]),
        Ok(c) => {
            let errs: Vec<String> = c
                .diags
                .iter()
                .filter(|d| d.severity == amatl_core::Severity::Error)
                .map(|d| d.render(&name, &c.text))
                .collect();
            for d in &c.diags {
                eprint!("{}", d.render(&name, &c.text));
            }
            if errs.is_empty() {
                amatl_render::html::render(&c.doc)
            } else {
                problem_page(&errs)
            }
        }
    }
}

fn problem_page(msgs: &[String]) -> String {
    let mut body = String::new();
    for m in msgs {
        body += &format!("<pre>{}</pre>", esc::text(m));
    }
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\"><title>Needs a fix</title><style>body{{font:16px/1.5 system-ui,sans-serif;margin:2rem;color:#10171a;background:#fafcfa}}pre{{background:#e7f3f4;padding:1rem;overflow:auto;white-space:pre-wrap}}</style></head><body><h1>The document needs a fix before it can be shown</h1>{body}<p>Save the file and this page updates.</p></body></html>"
    )
}

pub fn serve(file: &Path, port: u16, theme: Option<String>) -> Result<ExitCode, String> {
    if !file.exists() {
        return Err(format!("{} does not exist", file.display()));
    }
    let file: PathBuf = file.to_path_buf();
    let root = file.parent().map(Path::to_path_buf).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| PathBuf::from("."));
    let state = Arc::new(Mutex::new(State { version: 1, html: render(&file, theme.as_deref()) }));
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| match e.kind() {
        std::io::ErrorKind::AddrInUse => format!("port {port} is already in use; pick another with --port"),
        std::io::ErrorKind::PermissionDenied => format!("this system does not allow listening on 127.0.0.1:{port} ({e}); `amatl build` still works"),
        _ => format!("cannot listen on 127.0.0.1:{port}: {e}"),
    })?;
    // With --port 0 the system picks the port; the host check needs the real one.
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    eprintln!("previewing {} at http://127.0.0.1:{port}/ (Ctrl-C to stop)", file.display());
    {
        let state = state.clone();
        let file = file.clone();
        std::thread::spawn(move || {
            let mut last = stamp(&root);
            loop {
                std::thread::sleep(POLL);
                let now = stamp(&root);
                if now != last {
                    last = now;
                    let html = render(&file, theme.as_deref());
                    let mut s = state.lock().unwrap();
                    s.html = html;
                    s.version += 1;
                    eprintln!("rebuilt");
                }
            }
        });
    }
    let hash = {
        use base64::Engine;
        use sha2::Digest;
        base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(SHELL_JS.as_bytes()))
    };
    let shell = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; frame-src 'self'; connect-src 'self'; style-src 'unsafe-inline'; script-src 'sha256-{hash}'\"><title>Amatl preview</title><style>html,body,iframe{{margin:0;border:0;width:100%;height:100%;display:block}}</style></head><body><iframe id=\"d\" src=\"/doc\" title=\"Document preview\"></iframe><script>{SHELL_JS}</script></body></html>"
    );
    for stream in listener.incoming().flatten() {
        let state = state.clone();
        let shell = shell.clone();
        std::thread::spawn(move || {
            let _ = handle(stream, &state, &shell, port);
        });
    }
    Ok(ExitCode::SUCCESS)
}

fn handle(mut s: TcpStream, state: &Mutex<State>, shell: &str, port: u16) -> std::io::Result<()> {
    s.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
    let mut line = String::new();
    let mut r = BufReader::new(s.try_clone()?);
    r.read_line(&mut line)?;
    // Read the headers, keeping Host. A page on another site can point its
    // own name at 127.0.0.1 (DNS rebinding); its requests carry that name,
    // so only local names are answered.
    let mut hosts = vec![];
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("host") {
                hosts.push(v.trim().to_ascii_lowercase());
            }
        }
    }
    // HTTP/1.1 requires exactly one Host field; anything else is refused.
    if hosts.len() != 1 || !local_host(&hosts[0], port) {
        return s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    }
    let path = line.split_whitespace().nth(1).unwrap_or("/");
    let path = path.split('?').next().unwrap_or("/");
    let (status, ctype, body) = match path {
        "/" => ("200 OK", "text/html; charset=utf-8", shell.to_string()),
        "/doc" => ("200 OK", "text/html; charset=utf-8", state.lock().unwrap().html.clone()),
        "/v" => ("200 OK", "text/plain", state.lock().unwrap().version.to_string()),
        _ => ("404 Not Found", "text/plain", "not found".to_string()),
    };
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    s.write_all(body.as_bytes())?;
    s.flush()
}

/// True for the names this machine uses for itself, on the preview's port.
fn local_host(host: &str, port: u16) -> bool {
    ["127.0.0.1", "localhost", "[::1]"].iter().any(|n| host == format!("{n}:{port}") || (port == 80 && host == *n))
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_local_names_are_answered() {
        assert!(super::local_host("127.0.0.1:4317", 4317));
        assert!(super::local_host("localhost:4317", 4317));
        assert!(!super::local_host("evil.example:4317", 4317));
        assert!(!super::local_host("127.0.0.1:80", 4317));
        assert!(!super::local_host("", 4317));
        assert!(super::local_host("localhost", 80));
        assert!(!super::local_host("localhost", 4317));
    }
}
