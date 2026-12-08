//! The design system. Two inks: `tlilli`, the black that carries what is said,
//! and `tlapalli`, the one color that marks what a reader can follow. Themes set
//! type and composition; the ink is a separate choice.

use crate::meta::Kind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const fn hex(v: u32) -> Rgb {
        Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }
    pub fn css(self) -> String {
        format!("#{}", self.bare())
    }
    /// Six hex digits without the hash, as OOXML wants them.
    pub fn bare(self) -> String {
        format!("{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }
    fn lum(self) -> f64 {
        let f = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(self.0) + 0.7152 * f(self.1) + 0.0722 * f(self.2)
    }
    pub fn contrast(self, o: Rgb) -> f64 {
        let (a, b) = (self.lum(), o.lum());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    pub fn mix(self, o: Rgb, t: f64) -> Rgb {
        let f = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t).round().clamp(0.0, 255.0) as u8;
        Rgb(f(self.0, o.0), f(self.1, o.1), f(self.2, o.2))
    }
    pub fn parse(s: &str) -> Option<Rgb> {
        let h = s.strip_prefix('#')?;
        if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(h, 16).ok().map(Rgb::hex)
    }
}

/// The second ink. Text and fill are separate tokens on purpose: a color that
/// works as a field rarely works as type.
#[derive(Debug, Clone, PartialEq)]
pub struct Ink {
    pub name: String,
    pub text: Rgb,
    pub fill: Rgb,
    /// Used for both roles on the dark theme.
    pub dark: Rgb,
}

const PAPER: Rgb = Rgb::hex(0xFAFCFA);
const WASH: Rgb = Rgb::hex(0xE7F3F4);
const INK: Rgb = Rgb::hex(0x10171A);
const M_PAPER: Rgb = Rgb::hex(0x101C23);
const M_WASH: Rgb = Rgb::hex(0x192932);

/// Pigments named in the Florentine Codex, plus any hex color that stays legible.
pub fn ink(name: &str) -> Result<Ink, String> {
    let mk = |t: u32, f: u32, d: u32| Ink {
        name: name.to_string(),
        text: Rgb::hex(t),
        fill: Rgb::hex(f),
        dark: Rgb::hex(d),
    };
    match name {
        "texotli" => Ok(mk(0x025B77, 0x54D0EC, 0x59D8EF)),
        "nocheztli" => Ok(mk(0x9B1248, 0xF06A96, 0xF989AA)),
        "xiuquilitl" => Ok(mk(0x184687, 0x7FAEE9, 0x8CBAF7)),
        "tlilli" => Ok(mk(0x10171A, 0xC3CFD2, 0xE9F0F0)),
        _ => {
            let Some(c) = Rgb::parse(name) else {
                return Err("texotli, nocheztli, xiuquilitl, tlilli or a hex color such as \"#365E7D\"".into());
            };
            let worst = c.contrast(PAPER).min(c.contrast(WASH));
            if worst < 4.5 {
                return Err(format!(
                    "a darker color: {name} has {worst:.1}:1 contrast on the page and text needs 4.5:1"
                ));
            }
            let mut fill = c;
            while fill.contrast(INK) < 5.0 {
                fill = fill.mix(Rgb(255, 255, 255), 0.06);
            }
            let mut dark = c;
            while dark.contrast(M_WASH) < 5.5 {
                dark = dark.mix(Rgb(255, 255, 255), 0.06);
            }
            Ok(Ink { name: name.into(), text: c, fill, dark })
        }
    }
}

/// Every color a document uses, already resolved for its surface.
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub paper: Rgb,
    pub ink: Rgb,
    pub muted: Rgb,
    pub line: Rgb,
    pub wash: Rgb,
    pub accent: Rgb,
    pub fill: Rgb,
    /// Text on `fill`.
    pub on_fill: Rgb,
    pub warn: Rgb,
    pub series: [Rgb; 5],
}

impl Palette {
    pub fn light(i: &Ink) -> Palette {
        Palette {
            dark: false,
            paper: PAPER,
            ink: INK,
            muted: Rgb::hex(0x4F5A5E),
            line: Rgb::hex(0xCBD3D3),
            wash: WASH,
            accent: i.text,
            fill: i.fill,
            on_fill: INK,
            warn: Rgb::hex(0x784900),
            series: order(
                i,
                [
                    Rgb::hex(0x007DA4),
                    Rgb::hex(0xD3316A),
                    Rgb::hex(0xBA7F14),
                    Rgb::hex(0x4751A2),
                    Rgb::hex(0x33854A),
                ],
            ),
        }
    }
    pub fn dark(i: &Ink) -> Palette {
        Palette {
            dark: true,
            paper: M_PAPER,
            ink: Rgb::hex(0xE9F0F0),
            muted: Rgb::hex(0x9EAEB4),
            line: Rgb::hex(0x35454D),
            wash: M_WASH,
            accent: i.dark,
            fill: i.dark,
            on_fill: INK,
            warn: Rgb::hex(0xEBC166),
            series: order(
                i,
                [
                    Rgb::hex(0x1796B4),
                    Rgb::hex(0xEC5482),
                    Rgb::hex(0xB5832A),
                    Rgb::hex(0x6F7DD9),
                    Rgb::hex(0x44A264),
                ],
            ),
        }
    }
}

/// The first series follows the second ink, so a chart belongs to its page.
/// Both orders keep every adjacent pair separable under color-vision deficiency.
fn order(i: &Ink, s: [Rgb; 5]) -> [Rgb; 5] {
    match i.name.as_str() {
        "nocheztli" => [s[1], s[0], s[2], s[3], s[4]],
        _ => s,
    }
}

pub const NAMES: &[&str] = &["monograph", "journal", "executive", "lecture", "midnight"];

pub fn exists(n: &str) -> bool {
    NAMES.contains(&n)
}

pub fn default_for(k: Kind) -> &'static str {
    match k {
        Kind::Paper | Kind::Book | Kind::Notes => "monograph",
        Kind::Report => "executive",
        Kind::Deck => "lecture",
    }
}

pub fn default_ink(theme: &str) -> Ink {
    ink(match theme {
        "journal" => "tlilli",
        "executive" => "xiuquilitl",
        _ => "texotli",
    })
    .unwrap()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Serif,
    Sans,
}

/// Type and composition for one theme.
#[derive(Debug, Clone)]
pub struct Theme {
    pub name: &'static str,
    pub dark: bool,
    pub body: Face,
    pub heading: Face,
    /// Body size in points on paper.
    pub size: f64,
    /// Line height as a multiple of size.
    pub leading: f64,
    pub columns: usize,
    /// Section numbers hang in the margin.
    pub hang_numbers: bool,
    pub justify: bool,
}

pub fn get(name: &str) -> Theme {
    let t = Theme {
        name: "monograph",
        dark: false,
        body: Face::Serif,
        heading: Face::Serif,
        size: 10.5,
        leading: 1.42,
        columns: 1,
        hang_numbers: true,
        justify: true,
    };
    match name {
        "journal" => Theme {
            name: "journal",
            heading: Face::Sans,
            size: 9.2,
            leading: 1.34,
            columns: 2,
            hang_numbers: false,
            ..t
        },
        "executive" => Theme {
            name: "executive",
            body: Face::Sans,
            heading: Face::Sans,
            size: 9.8,
            leading: 1.5,
            hang_numbers: false,
            justify: false,
            ..t
        },
        "lecture" => Theme {
            name: "lecture",
            body: Face::Sans,
            heading: Face::Sans,
            size: 10.0,
            leading: 1.48,
            hang_numbers: false,
            justify: false,
            ..t
        },
        "midnight" => Theme {
            name: "midnight",
            dark: true,
            body: Face::Sans,
            heading: Face::Sans,
            size: 10.0,
            leading: 1.5,
            hang_numbers: false,
            justify: false,
            ..t
        },
        _ => t,
    }
}

impl Theme {
    pub fn palette(&self, i: &Ink) -> Palette {
        if self.dark {
            Palette::dark(i)
        } else {
            Palette::light(i)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pair that meets on a page, in every theme, computed.
    #[test]
    fn every_text_pair_meets_aa() {
        for name in ["texotli", "nocheztli", "xiuquilitl", "tlilli", "#365E7D", "#7A1F1F", "#000000"] {
            let i = ink(name).unwrap();
            for p in [Palette::light(&i), Palette::dark(&i)] {
                for (what, a, b) in [
                    ("ink on paper", p.ink, p.paper),
                    ("ink on wash", p.ink, p.wash),
                    ("muted on paper", p.muted, p.paper),
                    ("muted on wash", p.muted, p.wash),
                    ("accent on paper", p.accent, p.paper),
                    ("accent on wash", p.accent, p.wash),
                    ("text on fill", p.on_fill, p.fill),
                    ("warn on paper", p.warn, p.paper),
                    ("warn on wash", p.warn, p.wash),
                ] {
                    let c = a.contrast(b);
                    assert!(c >= 4.5, "{name} {what} dark={} is {c:.2}", p.dark);
                }
                for (n, s) in p.series.iter().enumerate() {
                    assert!(s.contrast(p.paper) >= 3.0, "{name} series {n} {:.2}", s.contrast(p.paper));
                }
            }
        }
    }

    #[test]
    fn pale_custom_ink_is_refused_with_the_number() {
        let e = ink("#FFD54F").unwrap_err();
        assert!(e.contains("4.5:1"), "{e}");
    }
}
