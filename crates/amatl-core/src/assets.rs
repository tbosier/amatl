//! Reading files the document names. Paths stay inside the project root,
//! images are identified by their bytes, and SVG is rebuilt from an allowlist.

use crate::ir::{Asset, AssetFormat};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

pub const MAX_FILE: usize = 50 * 1024 * 1024;
pub const MAX_TOTAL: usize = 200 * 1024 * 1024;
const MAX_DATA: usize = 20 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct AssetError {
    /// N130 for a file that cannot be read, N165 for a hidden file, N166
    /// for a project folder that holds a whole home folder.
    pub code: &'static str,
    pub message: String,
    pub help: Option<String>,
}

fn fail(m: impl Into<String>, help: Option<&str>) -> AssetError {
    AssetError { code: "N130", message: m.into(), help: help.map(str::to_string) }
}

impl From<&str> for AssetError {
    fn from(m: &str) -> Self {
        fail(m, None)
    }
}

impl From<String> for AssetError {
    fn from(m: String) -> Self {
        fail(m, None)
    }
}

const HIDDEN_HELP: &str = "Amatl never reads a file or folder whose name starts with a dot, since those often hold keys and settings; rename it without the dot";

/// Where files come from. The compiler never touches the filesystem directly.
pub trait Loader {
    /// Read a file by a relative path that has already been checked.
    fn read(&self, rel: &Path) -> Result<Vec<u8>, AssetError>;
}

/// No files at all: for tests and for compiling a string.
pub struct NoFiles;

impl Loader for NoFiles {
    fn read(&self, _: &Path) -> Result<Vec<u8>, AssetError> {
        Err("no files are available here".into())
    }
}

/// Files under one directory, the project root. `read` lists the files that
/// were read, so a build can say what went into it.
pub struct DirLoader {
    pub root: PathBuf,
    pub home: Option<PathBuf>,
    pub read: std::cell::RefCell<Vec<PathBuf>>,
}

impl DirLoader {
    /// A loader for the folder a document is in. `home` is the user's home
    /// folder: a root that is it, or holds it, reads no files at all.
    pub fn new(root: PathBuf, home: Option<PathBuf>) -> Self {
        DirLoader { root, home, read: Default::default() }
    }
}

impl Loader for DirLoader {
    fn read(&self, rel: &Path) -> Result<Vec<u8>, AssetError> {
        let root = self.root.canonicalize().map_err(|e| e.to_string())?;
        // A document saved straight into the home folder, or into `/`, would
        // make every file in the home folder part of its project.
        let home = self.home.as_ref().and_then(|h| h.canonicalize().ok());
        if root.parent().is_none() || home.is_some_and(|h| h.starts_with(&root)) {
            return Err(AssetError {
                code: "N166",
                message: format!("the document is in {}, which holds your home folder, so it reads no files", root.display()),
                help: Some("move the document and its files into a folder of their own".into()),
            });
        }
        let full = root.join(rel).canonicalize().map_err(|_| "file not found".to_string())?;
        // A symlink may not lead out of the project.
        let Ok(inside) = full.strip_prefix(&root) else {
            return Err("the file is outside the project folder".into());
        };
        // Nor to a hidden file inside it.
        if inside.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.')) {
            return Err(AssetError {
                code: "N165",
                message: format!("`{}` leads to a hidden file or folder", rel.display()),
                help: Some(HIDDEN_HELP.into()),
            });
        }
        let meta = std::fs::metadata(&full).map_err(|e| e.to_string())?;
        if !meta.is_file() {
            return Err("not a file".into());
        }
        if meta.len() as usize > MAX_FILE {
            return Err("the file is larger than 50 MB".into());
        }
        let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
        self.read.borrow_mut().push(rel.to_path_buf());
        Ok(bytes)
    }
}

/// Check a path as written in the source. Absolute paths, `..`, URLs and
/// drive letters are refused before anything is read.
pub fn check_path(p: &str) -> Result<PathBuf, AssetError> {
    let help = Some("paths are relative to the document and stay inside its folder");
    if p.is_empty() {
        return Err(fail("the path is empty", None));
    }
    if p.contains("://") || p.starts_with("data:") {
        return Err(fail(format!("`{p}` is a URL; Amatl reads only local files so builds work offline"), Some("download the file next to the document")));
    }
    if p.contains('\0') || p.contains('\\') {
        return Err(fail(format!("`{p}` is not a usable path"), Some("use / between folders")));
    }
    let path = Path::new(p);
    for c in path.components() {
        match c {
            Component::Normal(n) if n.to_string_lossy().starts_with('.') => {
                return Err(AssetError {
                    code: "N165",
                    message: format!("`{p}` names a hidden file or folder"),
                    help: Some(HIDDEN_HELP.into()),
                });
            }
            Component::Normal(_) | Component::CurDir => {}
            _ => return Err(fail(format!("`{p}` leaves the project folder"), help)),
        }
    }
    if p.len() > 1 && p.as_bytes()[1] == b':' {
        return Err(fail(format!("`{p}` leaves the project folder"), help));
    }
    Ok(path.to_path_buf())
}

fn read(loader: &dyn Loader, p: &str) -> Result<Vec<u8>, AssetError> {
    let rel = check_path(p)?;
    loader.read(&rel).map_err(|e| match e.code {
        "N130" => fail(format!("cannot read `{p}`: {}", e.message), e.help.as_deref()),
        _ => e,
    })
}

/// Read a data file (CSV, BibTeX).
pub fn read_data(loader: &dyn Loader, p: &str) -> Result<Vec<u8>, AssetError> {
    let b = read(loader, p)?;
    if b.len() > MAX_DATA {
        return Err(fail(format!("`{p}` is larger than 20 MB"), Some("aggregate the data before publishing")));
    }
    Ok(b)
}

/// Read an image and identify it by content, not by name.
pub fn load(loader: &dyn Loader, p: &str) -> Result<Asset, AssetError> {
    let bytes = read(loader, p)?;
    image(p, bytes)
}

pub fn image(p: &str, bytes: Vec<u8>) -> Result<Asset, AssetError> {
    let (format, w, h, bytes) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let (w, h) = png_size(&bytes).ok_or_else(|| fail(format!("`{p}` is a damaged PNG"), None))?;
        let bytes = strip_png(&bytes).ok_or_else(|| fail(format!("`{p}` is a damaged PNG"), None))?;
        (AssetFormat::Png, w, h, bytes)
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        let (w, h) = jpeg_size(&bytes).ok_or_else(|| fail(format!("`{p}` is a damaged JPEG"), None))?;
        let bytes = strip_jpeg(&bytes).ok_or_else(|| fail(format!("`{p}` is a damaged JPEG"), None))?;
        (AssetFormat::Jpeg, w, h, bytes)
    } else if looks_like_svg(&bytes) {
        let text = std::str::from_utf8(&bytes).map_err(|_| fail(format!("`{p}` is not UTF-8 SVG"), None))?;
        let (clean, w, h) = sanitize_svg(text).map_err(|e| fail(format!("`{p}`: {e}"), None))?;
        (AssetFormat::Svg, w, h, clean.into_bytes())
    } else {
        return Err(fail(format!("`{p}` is not a PNG, JPEG or SVG image"), Some("export the figure as PNG or SVG")));
    };
    if w <= 0.0 || h <= 0.0 || w > 30_000.0 || h > 30_000.0 {
        return Err(fail(format!("`{p}` has an unusable size ({w} × {h})"), None));
    }
    Ok(Asset { path: p.to_string(), format, bytes: Arc::new(bytes), width: w, height: h })
}

/// The PNG and EXIF checksum.
fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// The orientation an EXIF (TIFF) block gives the picture, if any.
fn orientation(t: &[u8]) -> Option<u16> {
    let big = match t.get(..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let u16_at = |i: usize| -> Option<u16> {
        let b: [u8; 2] = t.get(i..i + 2)?.try_into().ok()?;
        Some(if big { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) })
    };
    let u32_at = |i: usize| -> Option<u32> {
        let b: [u8; 4] = t.get(i..i + 4)?.try_into().ok()?;
        Some(if big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) })
    };
    let ifd = u32_at(4)? as usize;
    let n = u16_at(ifd)? as usize;
    (0..n.min(1000)).map(|k| ifd + 2 + 12 * k).find(|&e| u16_at(e) == Some(0x0112)).and_then(|e| u16_at(e + 8))
}

/// An EXIF block that says only how the picture is turned.
fn exif_turn(o: u16) -> Vec<u8> {
    let mut t = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01".to_vec();
    t.extend_from_slice(&o.to_be_bytes());
    t.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    t
}

/// A turned picture keeps its turn; any other EXIF is left out.
fn kept_exif(t: &[u8]) -> Option<Vec<u8>> {
    orientation(t).filter(|o| (2..=8).contains(o)).map(exif_turn)
}

/// Leave out the text, dates and EXIF a PNG carries. Every chunk that
/// changes the picture, such as the color profile, stays. A broken chunk
/// ends the file there, since no reader goes past it either, and so does
/// IEND: bytes after the end of the picture are not part of it, whatever
/// chunk or payload they are packaged as.
fn strip_png(b: &[u8]) -> Option<Vec<u8>> {
    let mut out = b.get(..8)?.to_vec();
    let mut i = 8;
    while i < b.len() {
        let Some(n) = b.get(i..i + 4).map(|l| u32::from_be_bytes(l.try_into().unwrap()) as usize) else { break };
        let end = i.saturating_add(12).saturating_add(n);
        let (Some(kind), Some(chunk)) = (b.get(i + 4..i + 8), b.get(i..end)) else { break };
        match kind {
            b"tEXt" | b"zTXt" | b"iTXt" | b"tIME" => {}
            b"eXIf" => {
                if let Some(t) = kept_exif(&b[i + 8..i + 8 + n]) {
                    let mut c = (t.len() as u32).to_be_bytes().to_vec();
                    c.extend_from_slice(b"eXIf");
                    c.extend_from_slice(&t);
                    let crc = crc32(&c[4..]);
                    c.extend_from_slice(&crc.to_be_bytes());
                    out.extend(c);
                }
            }
            _ => out.extend_from_slice(chunk),
        }
        if kind == b"IEND" {
            break;
        }
        i = end;
    }
    Some(out)
}

/// Leave out the EXIF, XMP, IPTC and comments a JPEG carries. The JFIF
/// header, the ICC profile, Adobe's color marker and a turn stay. None when
/// the segments do not add up.
fn strip_jpeg(b: &[u8]) -> Option<Vec<u8>> {
    let mut out = b[..2].to_vec();
    let mut i = 2;
    loop {
        while b.get(i) == Some(&0xff) && b.get(i + 1) == Some(&0xff) {
            i += 1;
        }
        if *b.get(i)? != 0xff {
            return None;
        }
        let m = *b.get(i + 1)?;
        if m == 0xd9 || m == 0x01 || (0xd0..=0xd7).contains(&m) {
            out.extend_from_slice(&b[i..i + 2]);
            i += 2;
            if m == 0xd9 {
                return Some(out);
            }
            continue;
        }
        if m == 0xda {
            // A scan: its header, then entropy-coded data up to the next
            // marker. In the data a 0xff byte is stuffed as 0xff 0x00,
            // restart markers 0xffd0-0xffd7 stand alone, and runs of
            // 0xff are fill. Anything else after 0xff ends the scan, and
            // the marker is read by the loop above: a progressive picture
            // has further segments and scans, and the end marker leaves
            // whatever was appended after it behind.
            let len = u16::from_be_bytes(b.get(i + 2..i + 4)?.try_into().ok()?) as usize;
            let head = b.get(i..i + 2 + len)?;
            head.get(4..)?;
            out.extend_from_slice(head);
            let start = i + 2 + len;
            let mut j = start;
            loop {
                let Some(k) = b[j..].iter().position(|&c| c == 0xff) else {
                    // The scan runs to the end of the file.
                    out.extend_from_slice(&b[start..]);
                    return Some(out);
                };
                match b.get(j + k + 1) {
                    Some(0x00) | Some(0xd0..=0xd7) => j += k + 2,
                    Some(0xff) => j += k + 1,
                    Some(_) => {
                        out.extend_from_slice(&b[start..j + k]);
                        i = j + k;
                        break;
                    }
                    None => {
                        out.extend_from_slice(&b[start..]);
                        return Some(out);
                    }
                }
            }
            continue;
        }
        let len = u16::from_be_bytes(b.get(i + 2..i + 4)?.try_into().ok()?) as usize;
        let seg = b.get(i..i + 2 + len)?;
        let data = seg.get(4..)?;
        let keep = match m {
            0xe0 => data.starts_with(b"JFIF\0") || data.starts_with(b"JFXX\0"),
            0xe1 => {
                if let Some(t) = data.strip_prefix(b"Exif\0\0").and_then(kept_exif) {
                    let body = [b"Exif\0\0".as_slice(), &t].concat();
                    out.extend_from_slice(&[0xff, 0xe1]);
                    out.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
                    out.extend(body);
                }
                false
            }
            0xe2 => data.starts_with(b"ICC_PROFILE\0"),
            0xee => data.starts_with(b"Adobe"),
            0xe3..=0xef | 0xfe => false,
            _ => true,
        };
        if keep {
            out.extend_from_slice(seg);
        }
        i += 2 + len;
    }
}

fn png_size(b: &[u8]) -> Option<(f64, f64)> {
    if b.len() < 24 || &b[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(b[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(b[20..24].try_into().ok()?);
    Some((w as f64, h as f64))
}

fn jpeg_size(b: &[u8]) -> Option<(f64, f64)> {
    let mut i = 2;
    while i + 9 < b.len() {
        if b[i] != 0xff {
            return None;
        }
        let m = b[i + 1];
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if (0xc0..=0xcf).contains(&m) && m != 0xc4 && m != 0xc8 && m != 0xcc {
            let h = u16::from_be_bytes([b[i + 5], b[i + 6]]);
            let w = u16::from_be_bytes([b[i + 7], b[i + 8]]);
            return Some((w as f64, h as f64));
        }
        i += 2 + len;
    }
    None
}

fn looks_like_svg(b: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&b[..b.len().min(1024)]).to_ascii_lowercase();
    head.contains("<svg")
}

const ELEMENTS: &[&str] = &[
    "svg", "g", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "text", "tspan", "defs", "clipPath",
    "linearGradient", "radialGradient", "stop", "title", "desc", "use", "symbol", "marker", "mask", "pattern",
];

const ATTRS: &[&str] = &[
    "id", "class", "d", "x", "y", "x1", "y1", "x2", "y2", "cx", "cy", "r", "rx", "ry", "width", "height", "points",
    "viewBox", "preserveAspectRatio", "transform", "fill", "fill-opacity", "fill-rule", "stroke", "stroke-width",
    "stroke-opacity", "stroke-linecap", "stroke-linejoin", "stroke-dasharray", "stroke-dashoffset", "stroke-miterlimit",
    "opacity", "clip-path", "clip-rule", "mask", "font-family", "font-size", "font-weight", "font-style",
    "text-anchor", "dominant-baseline", "dx", "dy", "offset", "stop-color", "stop-opacity", "gradientUnits",
    "gradientTransform", "x1", "spreadMethod", "fx", "fy", "markerWidth", "markerHeight", "refX", "refY", "orient",
    "markerUnits", "marker-start", "marker-mid", "marker-end", "patternUnits", "patternTransform", "maskUnits",
    "clipPathUnits", "visibility", "display", "letter-spacing", "href", "xml:space", "xml:lang",
];

/// Rebuild an SVG from allowed elements and attributes. Scripts, event
/// handlers, foreign content, styles and outside references do not survive.
pub fn sanitize_svg(text: &str) -> Result<(String, f64, f64), String> {
    if text.len() > 10 * 1024 * 1024 {
        return Err("SVG larger than 10 MB".into());
    }
    let opts = roxmltree::ParsingOptions { allow_dtd: false, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text, opts).map_err(|e| format!("not valid SVG: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return Err("the root element is not <svg>".into());
    }
    let mut out = String::new();
    let mut count = 0usize;
    write_el(root, &mut out, &mut count, 0)?;
    drawn(&out)?;
    let num = |k: &str| root.attribute(k).and_then(|v| v.trim_end_matches("px").trim().parse::<f64>().ok());
    let vb: Option<Vec<f64>> =
        root.attribute("viewBox").map(|v| v.split([' ', ',']).filter(|s| !s.is_empty()).filter_map(|s| s.parse().ok()).collect());
    let (w, h) = match (num("width"), num("height"), vb) {
        (Some(w), Some(h), _) => (w, h),
        (_, _, Some(v)) if v.len() == 4 => (v[2], v[3]),
        _ => return Err("the SVG has no width, height or viewBox".into()),
    };
    Ok((out, w, h))
}

/// How many elements the cleaned SVG draws once every `<use>` is replaced by
/// a copy of what it points at. An error past the same limit as the file's
/// own elements, and for a `<use>` that reaches itself.
fn drawn(svg: &str) -> Result<usize, String> {
    const LIMIT: usize = 200_000;
    let doc = roxmltree::Document::parse(svg).map_err(|e| format!("not valid SVG: {e}"))?;
    let ids: std::collections::HashMap<&str, roxmltree::Node> = doc.descendants().filter_map(|n| Some((n.attribute("id")?, n))).collect();
    fn size<'a>(
        n: roxmltree::Node<'a, 'a>,
        ids: &std::collections::HashMap<&str, roxmltree::Node<'a, 'a>>,
        memo: &mut std::collections::HashMap<roxmltree::NodeId, usize>,
        open: &mut Vec<roxmltree::NodeId>,
    ) -> Result<usize, String> {
        if let Some(k) = memo.get(&n.id()) {
            return Ok(*k);
        }
        if open.contains(&n.id()) {
            return Err("a <use> in the SVG refers to itself".into());
        }
        if open.len() > 256 {
            return Err("SVG too complex: <use> copies nest too deep".into());
        }
        open.push(n.id());
        let mut k = 1usize;
        for c in n.children().filter(|c| c.is_element()) {
            k = k.saturating_add(size(c, ids, memo, open)?);
        }
        if n.tag_name().name() == "use" {
            let target = n.attribute("href").and_then(|h| h.strip_prefix('#')).and_then(|id| ids.get(id));
            if let Some(t) = target {
                k = k.saturating_add(size(*t, ids, memo, open)?);
            }
        }
        open.pop();
        if k > LIMIT {
            return Err(format!("SVG too complex: its <use> copies draw more than {LIMIT} elements"));
        }
        memo.insert(n.id(), k);
        Ok(k)
    }
    size(doc.root_element(), &ids, &mut Default::default(), &mut vec![])
}

fn write_el(n: roxmltree::Node, out: &mut String, count: &mut usize, depth: usize) -> Result<(), String> {
    use crate::esc;
    *count += 1;
    if *count > 200_000 || depth > 64 {
        return Err("SVG too complex".into());
    }
    let name = n.tag_name().name();
    let svg_ns = n.tag_name().namespace().is_none_or(|ns| ns == "http://www.w3.org/2000/svg");
    // A link is dropped but what it wraps is kept: the drawing stays and
    // the link goes.
    if svg_ns && name == "a" && depth > 0 {
        for c in n.children() {
            if c.is_element() {
                write_el(c, out, count, depth + 1)?;
            } else if c.is_text() {
                out.push_str(&esc::text(c.text().unwrap_or("")));
            }
        }
        return Ok(());
    }
    if !svg_ns || !ELEMENTS.contains(&name) {
        return Ok(());
    }
    out.push('<');
    out.push_str(name);
    if depth == 0 {
        out.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
    }
    let mut has_href = false;
    for a in n.attributes() {
        let k = a.name();
        let ns = a.namespace();
        let xml_ns = ns == Some("http://www.w3.org/XML/1998/namespace");
        let is_href = k == "href" && (ns.is_none() || ns == Some("http://www.w3.org/1999/xlink"));
        // Attributes are written by local name, so a namespace may only
        // carry the names it is known for: xml:space, xml:lang, xlink:href.
        if (xml_ns && !matches!(k, "space" | "lang")) || (ns.is_some() && !xml_ns && !is_href) {
            continue;
        }
        let k = match (xml_ns, k) {
            (true, "space") => "xml:space",
            (true, "lang") => "xml:lang",
            _ => k,
        };
        if !ATTRS.contains(&k) {
            continue;
        }
        let v = a.value();
        if k == "href" {
            // Only a plain reference to an id in this file, kept once even
            // when both href and xlink:href are given.
            let local = v.strip_prefix('#').is_some_and(|id| !id.is_empty() && id.chars().all(|c| c.is_alphanumeric() || "-_.:".contains(c)));
            if !local || has_href {
                continue;
            }
            has_href = true;
        }
        // CSS escapes could spell url( another way; no allowed value needs one.
        if v.contains('\\') {
            continue;
        }
        let lower = v.to_ascii_lowercase();
        // Every url( must point inside the file, not just one of them.
        let outside_url = lower.match_indices("url(").any(|(i, _)| !lower[i + 4..].trim_start().trim_start_matches(['"', '\'']).starts_with('#'));
        if outside_url {
            continue;
        }
        if lower.contains("javascript:") || lower.contains("expression(") {
            continue;
        }
        out.push_str(&format!(" {k}=\"{}\"", esc::attr(v)));
    }
    out.push('>');
    for c in n.children() {
        if c.is_element() {
            write_el(c, out, count, depth + 1)?;
        } else if c.is_text() {
            out.push_str(&esc::text(c.text().unwrap_or("")));
        }
    }
    out.push_str(&format!("</{name}>"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_outside_references_never_survive() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10"><defs><linearGradient id="g"/></defs><use xml:href="https://x.example/a.svg#b"/><use xlink:href="#g"/><rect width="5" height="5" fill="url(#g) url(https://x.example/p)"/><rect width="4" height="4" fill="url( 'https://x.example/q')"/><rect width="3" height="3" fill="url(#g)"/></svg>"##;
        let (out, _, _) = sanitize_svg(std::str::from_utf8(svg).unwrap()).unwrap();
        assert!(!out.contains("x.example"), "{out}");
        assert!(out.contains("href=\"#g\""), "{out}");
        assert!(out.contains("fill=\"url(#g)\""), "{out}");
        // Leading whitespace, CSS escapes, and a second href.
        let tricky = "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"10\" height=\"10\" xml:space=\"preserve\"><use href=\"\u{2003}#g\"/><rect width=\"1\" height=\"1\" fill=\"u\\72l(https://x.example/e)\"/><use href=\"#g\" xlink:href=\"#h\"/></svg>";
        let (out, _, _) = sanitize_svg(tricky).unwrap();
        assert!(!out.contains("x.example") && !out.contains('\u{2003}'), "{out}");
        assert_eq!(out.matches("href=").count(), 1, "{out}");
        assert!(out.contains("xml:space=\"preserve\""), "{out}");
        assert!(roxmltree::Document::parse(&out).is_ok(), "{out}");
    }

    #[test]
    fn paths_stay_inside() {
        for bad in ["../x.png", "/etc/passwd", "a/../../b", "https://x.org/a.png", "C:/a.png", "a\\b.png", ""] {
            assert!(check_path(bad).is_err(), "{bad}");
        }
        for hidden in [".env", ".ssh/id_ed25519", "a/.git/config", "./.x.csv", "..data/a.csv", "a/.b/c.png"] {
            assert_eq!(check_path(hidden).unwrap_err().code, "N165", "{hidden}");
        }
        assert!(check_path("figs/a.png").is_ok());
        assert!(check_path("./a.png").is_ok());
    }

    #[test]
    fn svg_is_rebuilt_from_an_allowlist() {
        let evil = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10" onload="alert(1)">
<script>alert(1)</script><foreignObject><div>x</div></foreignObject>
<style>*{background:url(https://x)}</style>
<a href="javascript:alert(1)"><rect width="5" height="5" onclick="x()"/></a>
<image href="https://tracker/x.png"/><use xlink:href="https://x/#a"/><use href="#ok"/>
<rect fill="url(https://x)" width="1" height="1"/><rect fill="url(#g)" width="1" height="1"/></svg>"##;
        let (s, w, h) = sanitize_svg(evil).unwrap();
        assert_eq!((w, h), (10.0, 10.0));
        for bad in ["script", "onload", "onclick", "foreignObject", "style", "javascript", "https", "<a", "<image"] {
            assert!(!s.contains(bad), "{bad} survived: {s}");
        }
        assert!(s.contains("href=\"#ok\"") && s.contains("url(#g)"), "{s}");
        // The rectangle inside the link survives without the link.
        assert!(s.contains("<rect width=\"5\" height=\"5\">"), "{s}");
    }

    /// Each `<use>` draws a copy, so copies of copies grow without bound
    /// from a small file. The copies are counted.
    #[test]
    fn use_fan_out_is_counted() {
        let mut svg = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"><defs><rect id=\"l0\" width=\"1\" height=\"1\"/>");
        for k in 1..10 {
            svg += &format!("<g id=\"l{k}\">{}</g>", format!("<use href=\"#l{}\"/>", k - 1).repeat(10));
        }
        svg += "</defs><use href=\"#l9\"/></svg>";
        assert!(sanitize_svg(&svg).unwrap_err().contains("copies"));
        let looped = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\"><g id=\"a\"><use href=\"#b\"/></g><g id=\"b\"><use href=\"#a\"/></g></svg>";
        assert!(sanitize_svg(looped).unwrap_err().contains("itself"));
        let fine = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\"><defs><circle id=\"c\" r=\"1\"/></defs><use href=\"#c\"/><use href=\"#c\" x=\"2\"/><use href=\"#gone\"/></svg>";
        assert!(sanitize_svg(fine).is_ok());
    }

    #[test]
    fn dtd_entities_are_refused() {
        let bomb = r#"<?xml version="1.0"?><!DOCTYPE svg [<!ENTITY a "aaaa">]><svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><text>&a;</text></svg>"#;
        assert!(sanitize_svg(bomb).is_err());
    }

    fn png_chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
        let mut c = (data.len() as u32).to_be_bytes().to_vec();
        c.extend_from_slice(kind);
        c.extend_from_slice(data);
        let crc = crc32(&c[4..]);
        c.extend_from_slice(&crc.to_be_bytes());
        c
    }

    /// An EXIF block, big-endian, holding an orientation and a GPS pointer.
    fn exif(orientation: u16) -> Vec<u8> {
        let mut t = b"MM\0*\0\0\0\x08\0\x02".to_vec();
        t.extend_from_slice(&[0x01, 0x12, 0, 3, 0, 0, 0, 1]);
        t.extend_from_slice(&orientation.to_be_bytes());
        t.extend_from_slice(&[0, 0]);
        t.extend_from_slice(&[0x88, 0x25, 0, 4, 0, 0, 0, 1, 0, 0, 0, 0x26]);
        t.extend_from_slice(&[0, 0, 0, 0]);
        t.extend_from_slice(b"GPS 51.5N SECRET PLACE");
        t
    }

    /// Text, dates and camera data in an image are left out of every
    /// output. What changes how it looks, such as the color profile and
    /// the orientation, stays.
    #[test]
    fn image_metadata_is_stripped() {
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend(png_chunk(b"IHDR", &[0, 0, 0, 40, 0, 0, 0, 20, 8, 2, 0, 0, 0]));
        png.extend(png_chunk(b"iCCP", b"icc\0\0PROFILE"));
        png.extend(png_chunk(b"tEXt", b"Author\0SECRET NAME"));
        png.extend(png_chunk(b"zTXt", b"Comment\0\0SECRET"));
        png.extend(png_chunk(b"iTXt", b"XML:com.adobe.xmp\0\0\0\0\0SECRET XMP"));
        png.extend(png_chunk(b"tIME", &[7, 234, 12, 18, 1, 2, 3]));
        png.extend(png_chunk(b"eXIf", &exif(6)));
        png.extend(png_chunk(b"IDAT", b"pixels"));
        png.extend(png_chunk(b"IEND", b""));
        // Nothing after the end of the picture is part of it, however
        // it is packaged: a private chunk and plain appended bytes.
        png.extend(png_chunk(b"prVt", b"SECRET AFTER IEND"));
        png.extend_from_slice(b"SECRET TRAILING");
        let a = image("a.png", png).unwrap();
        let out = String::from_utf8_lossy(&a.bytes).into_owned();
        assert!(!out.contains("SECRET") && !out.contains("tIME") && !out.contains("tEXt"), "{out:?}");
        assert!(out.contains("PROFILE") && out.contains("pixels") && out.contains("IEND"), "{out:?}");
        assert_eq!(orientation(&a.bytes[a.bytes.windows(4).position(|w| w == b"eXIf").unwrap() + 4..]), Some(6));
        assert_eq!((a.width, a.height), (40.0, 20.0));
        // Every chunk still has a good checksum.
        let mut i = 8;
        while i < a.bytes.len() {
            let n = u32::from_be_bytes(a.bytes[i..i + 4].try_into().unwrap()) as usize;
            let crc = u32::from_be_bytes(a.bytes[i + 8 + n..i + 12 + n].try_into().unwrap());
            assert_eq!(crc32(&a.bytes[i + 4..i + 8 + n]), crc);
            i += 12 + n;
        }

        let seg = |m: u8, data: &[u8]| {
            let mut v = vec![0xff, m];
            v.extend_from_slice(&((data.len() + 2) as u16).to_be_bytes());
            v.extend_from_slice(data);
            v
        };
        let mut jpg = vec![0xff, 0xd8];
        jpg.extend(seg(0xe0, b"JFIF\0\x01\x02\0\0\x01\0\x01\0\0"));
        jpg.extend(seg(0xe1, &[b"Exif\0\0".as_slice(), &exif(8)].concat()));
        jpg.extend(seg(0xe1, b"http://ns.adobe.com/xap/1.0/\0SECRET XMP"));
        jpg.extend(seg(0xe2, b"ICC_PROFILE\0\x01\x01PROFILE"));
        jpg.extend(seg(0xed, b"Photoshop 3.0\0SECRET IPTC"));
        jpg.extend(seg(0xee, b"Adobe\0\x64\0\0\0\0\x01"));
        jpg.extend(seg(0xfe, b"SECRET COMMENT"));
        jpg.extend(seg(0xc0, &[8, 0, 20, 0, 40, 3, 1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1]));
        jpg.extend(seg(0xda, &[3, 1, 0, 2, 0x11, 3, 0x11, 0, 0x3f, 0]));
        jpg.extend_from_slice(b"\x12\x34SCAN\xff\x00DATA\xff\xd0MORE\xff\xd9SECRET TRAILING");
        let a = image("a.jpg", jpg).unwrap();
        let out = String::from_utf8_lossy(&a.bytes).into_owned();
        assert!(!out.contains("SECRET"), "{out:?}");
        assert!(out.contains("JFIF") && out.contains("PROFILE") && out.contains("Adobe") && out.ends_with("SCAN\u{fffd}\0DATA\u{fffd}\u{fffd}MORE\u{fffd}\u{fffd}"), "{out:?}");
        let at = a.bytes.windows(6).position(|w| w == b"Exif\0\0").unwrap() + 6;
        assert_eq!(orientation(&a.bytes[at..]), Some(8));
        assert_eq!((a.width, a.height), (40.0, 20.0));
        // Upright photos keep no EXIF at all.
        let mut plain = vec![0xff, 0xd8];
        plain.extend(seg(0xe1, &[b"Exif\0\0".as_slice(), &exif(1)].concat()));
        plain.extend(seg(0xc0, &[8, 0, 20, 0, 40, 1, 1, 0x11, 0]));
        plain.extend(seg(0xda, &[1, 1, 0, 0, 0x3f, 0]));
        plain.extend_from_slice(b"\xff\xd9");
        assert!(!image("p.jpg", plain).unwrap().bytes.windows(4).any(|w| w == b"Exif"));
        // A progressive picture has further segments and scans after the
        // first. They are read the same way: both scans stay, a comment
        // between them and bytes after the end do not.
        let mut prog = vec![0xff, 0xd8];
        prog.extend(seg(0xc2, &[8, 0, 20, 0, 40, 1, 1, 0x11, 0]));
        prog.extend(seg(0xda, &[1, 1, 0, 0, 0x3f, 0]));
        prog.extend_from_slice(b"FIRST\xff\x00SCAN");
        prog.extend(seg(0xfe, b"SECRET BETWEEN SCANS"));
        prog.extend(seg(0xda, &[1, 1, 0, 0, 0x3f, 0]));
        prog.extend_from_slice(b"SECOND\xff\xd9SECRET TRAILING");
        let out = String::from_utf8_lossy(&image("g.jpg", prog).unwrap().bytes).into_owned();
        assert!(!out.contains("SECRET") && out.contains("FIRST") && out.contains("SECOND"), "{out:?}");
    }

    #[test]
    fn images_are_identified_by_content() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&[0, 0, 0, 40, 0, 0, 0, 20]);
        let a = image("x.jpg", png).unwrap();
        assert_eq!((a.format, a.width, a.height), (AssetFormat::Png, 40.0, 20.0));
        assert!(image("x.png", b"GIF89a".to_vec()).is_err());
    }
}
