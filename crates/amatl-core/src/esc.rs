//! Escaping for HTML and XML. Control characters that XML forbids are dropped.

pub fn text(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o += "&amp;",
            '<' => o += "&lt;",
            '>' => o += "&gt;",
            '\t' | '\n' | '\r' => o.push(c),
            c if (c as u32) < 0x20 || c == '\u{fffe}' || c == '\u{ffff}' => {}
            c => o.push(c),
        }
    }
    o
}

pub fn attr(s: &str) -> String {
    text(s).replace('"', "&quot;").replace('\'', "&#39;").replace(['\n', '\r', '\t'], " ")
}

/// A link target that is safe to emit. Returns None for schemes such as
/// `javascript:` and for targets with control characters.
pub fn safe_href(h: &str) -> Option<String> {
    let t = h.trim();
    if t.is_empty() || t.chars().any(|c| c.is_control()) || t.contains('\\') || t.starts_with("//") {
        return None;
    }
    let head = t.split(['/', '?', '#']).next().unwrap_or("");
    match head.split_once(':') {
        None => Some(t.to_string()),
        Some((scheme, _)) => {
            let s = scheme.to_ascii_lowercase();
            matches!(s.as_str(), "http" | "https" | "mailto" | "doi").then(|| t.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_active_schemes() {
        for h in ["javascript:alert(1)", "JaVaScRiPt:x", "data:text/html,x", "vbscript:x", "file:///etc/passwd", "java\nscript:x"] {
            assert_eq!(safe_href(h), None, "{h}");
        }
        // A backslash or a leading // reaches another machine from a page
        // opened as a file: \\host\share is a Windows network path.
        for h in ["\\evil\\share", "\\\\evil\\share", "//evil/share", "/\\evil", "\\/evil", "a\\b.html", " //x"] {
            assert_eq!(safe_href(h), None, "{h}");
        }
        for h in ["https://a.b/c:d", "#sec", "notes/x.html", "mailto:a@b.c", "a?x=1:2", "/docs/a.html"] {
            assert!(safe_href(h).is_some(), "{h}");
        }
    }
}
