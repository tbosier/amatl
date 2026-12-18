//! The bundled fonts and their metrics.

use std::sync::OnceLock;
use ttf_parser::Face;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    Serif,
    SerifItalic,
    SerifBold,
    SerifBoldItalic,
    Sans,
    SansItalic,
    SansSemi,
    SansBold,
    Display,
    Mono,
    Math,
}

pub struct FontFile {
    pub font: Font,
    pub family: &'static str,
    pub file: &'static str,
    pub data: &'static [u8],
    pub web: &'static [u8],
    pub weight: u16,
    pub italic: bool,
}

macro_rules! face {
    ($font:expr, $family:literal, $stem:literal, $ext:literal, $w:literal, $i:literal) => {
        FontFile {
            font: $font,
            family: $family,
            file: concat!($stem, ".", $ext),
            data: include_bytes!(concat!("../../../fonts/", $stem, ".", $ext)),
            web: include_bytes!(concat!("../../../fonts/web/", $stem, ".woff2")),
            weight: $w,
            italic: $i,
        }
    };
}

pub static FONTS: &[FontFile] = &[
    face!(Font::Serif, "XCharter", "XCharter-Roman", "otf", 400, false),
    face!(Font::SerifItalic, "XCharter", "XCharter-Italic", "otf", 400, true),
    face!(Font::SerifBold, "XCharter", "XCharter-Bold", "otf", 700, false),
    face!(Font::SerifBoldItalic, "XCharter", "XCharter-BoldItalic", "otf", 700, true),
    face!(Font::Sans, "Archivo", "Archivo-Regular", "ttf", 400, false),
    face!(Font::SansItalic, "Archivo", "Archivo-Italic", "ttf", 400, true),
    face!(Font::SansSemi, "Archivo", "Archivo-SemiBold", "ttf", 600, false),
    face!(Font::SansBold, "Archivo", "Archivo-Bold", "ttf", 700, false),
    face!(Font::Display, "Archivo SemiExpanded", "ArchivoSemiExpanded-SemiBold", "ttf", 600, false),
    face!(Font::Mono, "Chivo Mono", "ChivoMono-Regular", "ttf", 400, false),
    face!(Font::Math, "XCharter Math", "XCharter-Math", "otf", 400, false),
];

pub const LICENSES: &[(&str, &str)] = &[
    ("Archivo-OFL.txt", include_str!("../../../fonts/licenses/Archivo-OFL.txt")),
    ("ChivoMono-OFL.txt", include_str!("../../../fonts/licenses/ChivoMono-OFL.txt")),
    ("XCharter-README.txt", include_str!("../../../fonts/licenses/XCharter-README.txt")),
    ("XCharter-Math-README.txt", include_str!("../../../fonts/licenses/XCharter-Math-README.md")),
];

fn faces() -> &'static Vec<(Font, Face<'static>)> {
    static F: OnceLock<Vec<(Font, Face<'static>)>> = OnceLock::new();
    F.get_or_init(|| {
        FONTS.iter().map(|f| (f.font, Face::parse(f.data, 0).expect("bundled font parses"))).collect()
    })
}

fn face(f: Font) -> &'static Face<'static> {
    &faces().iter().find(|x| x.0 == f).unwrap().1
}

/// Width of one line of text.
pub fn width(text: &str, font: Font, size: f64) -> f64 {
    let f = face(font);
    let upm = f.units_per_em() as f64;
    let mut w = 0.0;
    for c in text.chars() {
        let adv = match f.glyph_index(c) {
            Some(g) => f.glyph_hor_advance(g).unwrap_or(0) as f64 / upm,
            None => fallback_advance(c),
        };
        w += adv;
    }
    w * size
}

fn fallback_advance(c: char) -> f64 {
    match face(Font::Math).glyph_index(c) {
        Some(g) => {
            let f = face(Font::Math);
            f.glyph_hor_advance(g).unwrap_or(500) as f64 / f.units_per_em() as f64
        }
        None if (c as u32) >= 0x2E80 => 1.0,
        None => 0.55,
    }
}

/// Greedy line breaking on spaces.
pub fn wrap(text: &str, font: Font, size: f64, max: f64) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(l) if width(&format!("{l} {word}"), font, size) <= max => {
                l.push(' ');
                *l += word;
            }
            _ => lines.push(word.to_string()),
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Ascender as a fraction of the font size, for placing text by baseline.
pub fn ascent(font: Font) -> f64 {
    let f = face(font);
    f.ascender() as f64 / f.units_per_em() as f64
}

pub fn has_glyph(c: char, font: Font) -> bool {
    c.is_whitespace() || face(font).glyph_index(c).is_some()
}

/// True when some bundled text or math font can draw the character.
pub fn covered(c: char) -> bool {
    c.is_control()
        || matches!(c as u32, 0x200b..=0x200f | 0x2028..=0x202f | 0x2060..=0x2064 | 0xfe00..=0xfe0f)
        || FONTS.iter().any(|f| has_glyph(c, f.font))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_are_sane() {
        let w = width("Hello", Font::Sans, 10.0);
        assert!((15.0..35.0).contains(&w), "{w}");
        assert!(width("Hello", Font::SansBold, 10.0) > w * 0.95);
    }

    #[test]
    fn math_alphabets_are_covered() {
        for c in ['𝔼', 'ℝ', '𝒩', '𝐱', 'ℒ', '∑', '⟹', 'θ', '≜', '𝟙', '⏟', '⪯'] {
            assert!(has_glyph(c, Font::Math), "{c}");
        }
    }

    /// The parser must not accept a symbol that the math font cannot draw.
    #[test]
    fn every_supported_symbol_has_a_glyph() {
        for (name, t, _) in crate::math::symbols::SYMBOLS {
            for c in t.chars() {
                assert!(has_glyph(c, Font::Math), "\\{name} {c} U+{:04X}", c as u32);
            }
        }
    }

    /// The same for the web font, which holds the ranges its build script
    /// names, and for the signs that `\not` makes.
    #[test]
    fn every_symbol_is_in_the_web_font() {
        let script = include_str!("../../../tools/build_fonts.py");
        let number = |s: &str| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16);
        let text = &script[script.find("TEXT = [").unwrap()..script.find("def websub").unwrap()];
        let math = &script[script.find("websub(n, TEXT + [").unwrap()..];
        let math = &math[..math.find(']').unwrap()];
        let ranges: Vec<(u32, u32)> = [text, math]
            .iter()
            .flat_map(|t| t.split('(').filter_map(|p| p.split(')').next()?.split_once(',')))
            .filter_map(|(a, b)| Some((number(a).ok()?, number(b).ok()?)))
            .collect();
        assert!(ranges.len() > 20, "{ranges:?}");
        let table = crate::math::symbols::SYMBOLS.iter();
        let negated = table.clone().filter_map(|s| crate::math::symbols::negated(s.1));
        for c in table.map(|s| s.1).chain(negated).flat_map(str::chars) {
            assert!(has_glyph(c, Font::Math), "{c} U+{:04X}", c as u32);
            assert!(ranges.iter().any(|r| (r.0..=r.1).contains(&(c as u32))), "{c} U+{:04X} is not in the web font", c as u32);
        }
    }

    #[test]
    fn web_subsets_exist() {
        for f in FONTS {
            assert_eq!(&f.web[..4], b"wOF2", "{}", f.file);
        }
    }
}
