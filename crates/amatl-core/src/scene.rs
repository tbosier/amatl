//! A small vector scene. Charts and diagrams are drawn once as a scene; SVG and
//! native PowerPoint shapes are two ways of writing it down.

use crate::esc;
use crate::fonts::Font;
use crate::theme::{Palette, Rgb};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Paint {
    None,
    Ink,
    Muted,
    Line,
    Wash,
    Paper,
    Accent,
    Fill,
    OnFill,
    Warn,
    Series(u8),
    /// Sequential ramp, 0 to 1.
    Ramp(f64),
    /// Text on a ramp step.
    OnRamp(f64),
}

impl Paint {
    pub fn rgb(self, p: &Palette) -> Option<Rgb> {
        Some(match self {
            Paint::None => return None,
            Paint::Ink => p.ink,
            Paint::Muted => p.muted,
            Paint::Line => p.line,
            Paint::Wash => p.wash,
            Paint::Paper => p.paper,
            Paint::Accent => p.accent,
            Paint::Fill => p.fill,
            Paint::OnFill => p.on_fill,
            Paint::Warn => p.warn,
            Paint::Series(i) => p.series[(i as usize).min(4)],
            Paint::Ramp(t) => ramp(p, t),
            Paint::OnRamp(t) => {
                // Text on a heatmap cell: the theme's ink or paper when one
                // reaches 4.5:1, else pure black or white. One of those two
                // always reaches 4.58:1, whatever the cell's color.
                let bg = ramp(p, t);
                let best = |a: Rgb, b: Rgb| if a.contrast(bg) >= b.contrast(bg) { a } else { b };
                let pick = best(p.ink, p.paper);
                if pick.contrast(bg) >= 4.5 {
                    pick
                } else {
                    best(Rgb(0, 0, 0), Rgb(255, 255, 255))
                }
            }
        })
    }
    fn css(self, p: &Palette) -> String {
        match self {
            Paint::None => "none".into(),
            Paint::Ink => "var(--ink)".into(),
            Paint::Muted => "var(--muted)".into(),
            Paint::Line => "var(--line)".into(),
            Paint::Wash => "var(--wash)".into(),
            Paint::Paper => "var(--paper)".into(),
            Paint::Accent => "var(--accent)".into(),
            Paint::Fill => "var(--fill)".into(),
            Paint::OnFill => "var(--on-fill)".into(),
            Paint::Warn => "var(--warn)".into(),
            Paint::Series(i) => format!("var(--s{})", i.min(4) + 1),
            p2 => p2.rgb(p).unwrap().css(),
        }
    }
}

/// One hue, light to dark (reversed on a dark page).
fn ramp(p: &Palette, t: f64) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let (a, b) = (p.wash, p.series[0]);
    if t < 0.6 {
        a.mix(b, t / 0.6)
    } else {
        b.mix(p.ink, (t - 0.6) / 0.4 * 0.55)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    M(f64, f64),
    L(f64, f64),
    C(f64, f64, f64, f64, f64, f64),
    Z,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Rect { x: f64, y: f64, w: f64, h: f64, r: f64 },
    Circle { cx: f64, cy: f64, r: f64 },
    Path(Vec<Seg>),
    /// `y` is the baseline.
    Text { x: f64, y: f64, text: String, size: f64, font: Font, anchor: Anchor },
}

#[derive(Debug, Clone)]
pub struct Item {
    pub shape: Shape,
    pub fill: Paint,
    pub opacity: f64,
    pub stroke: Paint,
    pub stroke_w: f64,
    pub dash: bool,
    /// Dots in place of dashes.
    pub dots: bool,
    /// Identity across animation frames.
    pub key: String,
    pub tip: String,
    /// Text that belongs inside this shape, so native exports stay one object.
    pub group: usize,
    /// For a chart line in an animation, which data point each corner of the
    /// path is. Empty when the corners match by position.
    pub corners: Vec<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub w: f64,
    pub h: f64,
    pub items: Vec<Item>,
    pub title: String,
    pub desc: String,
}

impl Scene {
    pub fn push(&mut self, shape: Shape) -> &mut Item {
        self.items.push(Item {
            shape,
            fill: Paint::None,
            opacity: 1.0,
            stroke: Paint::None,
            stroke_w: 1.0,
            dash: false,
            dots: false,
            key: String::new(),
            tip: String::new(),
            group: 0,
            corners: vec![],
        });
        self.items.last_mut().unwrap()
    }
    pub fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, paint: Paint, w: f64) -> &mut Item {
        self.push(Shape::Path(vec![Seg::M(x1, y1), Seg::L(x2, y2)])).stroke(paint, w)
    }
    /// Grow the canvas so everything drawn fits inside it with `pad` to
    /// spare, moving the drawing right or down when something reaches past
    /// the top or left edge. Curves count by their control points, which
    /// bound them.
    pub fn fit(&mut self, pad: f64) {
        let (mut x0, mut y0, mut x1, mut y1) = (0.0f64, 0.0f64, self.w, self.h);
        let mut see = |x: f64, y: f64| {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        };
        for it in &self.items {
            let sw = it.stroke_w / 2.0;
            match &it.shape {
                Shape::Rect { x, y, w, h, .. } => {
                    see(x - sw, y - sw);
                    see(x + w + sw, y + h + sw);
                }
                Shape::Circle { cx, cy, r } => {
                    see(cx - r - sw, cy - r - sw);
                    see(cx + r + sw, cy + r + sw);
                }
                Shape::Path(segs) => {
                    for g in segs {
                        match *g {
                            Seg::M(x, y) | Seg::L(x, y) => {
                                see(x - sw, y - sw);
                                see(x + sw, y + sw);
                            }
                            Seg::C(a, b, c, d, x, y) => {
                                for (px, py) in [(a, b), (c, d), (x, y)] {
                                    see(px - sw, py - sw);
                                    see(px + sw, py + sw);
                                }
                            }
                            Seg::Z => {}
                        }
                    }
                }
                Shape::Text { x, y, text, size, font, anchor } => {
                    let tw = crate::fonts::width(text, *font, *size);
                    let left = match anchor {
                        Anchor::Start => *x,
                        Anchor::Middle => x - tw / 2.0,
                        Anchor::End => x - tw,
                    };
                    see(left, y - size);
                    see(left + tw, y + size * 0.3);
                }
            }
        }
        let (dx, dy) = (if x0 < 0.0 { pad - x0 } else { 0.0 }, if y0 < 0.0 { pad - y0 } else { 0.0 });
        if dx > 0.0 || dy > 0.0 {
            for it in &mut self.items {
                match &mut it.shape {
                    Shape::Rect { x, y, .. } | Shape::Text { x, y, .. } => {
                        *x += dx;
                        *y += dy;
                    }
                    Shape::Circle { cx, cy, .. } => {
                        *cx += dx;
                        *cy += dy;
                    }
                    Shape::Path(segs) => {
                        for g in segs {
                            match g {
                                Seg::M(x, y) | Seg::L(x, y) => {
                                    *x += dx;
                                    *y += dy;
                                }
                                Seg::C(a, b, c, d, x, y) => {
                                    *a += dx;
                                    *b += dy;
                                    *c += dx;
                                    *d += dy;
                                    *x += dx;
                                    *y += dy;
                                }
                                Seg::Z => {}
                            }
                        }
                    }
                }
            }
        }
        if x1 > self.w {
            self.w = x1 + pad;
        }
        if y1 > self.h {
            self.h = y1 + pad;
        }
        self.w += dx;
        self.h += dy;
    }

    pub fn text(&mut self, x: f64, y: f64, t: &str, size: f64, font: Font, anchor: Anchor, paint: Paint) -> &mut Item {
        self.push(Shape::Text { x, y, text: t.into(), size, font, anchor }).fill(paint)
    }

    /// `css` writes theme variables for HTML; otherwise colors are literal.
    pub fn svg(&self, p: &Palette, css: bool, id: &str) -> String {
        let col = |x: Paint| if css { x.css(p) } else { x.rgb(p).map_or("none".into(), Rgb::css) };
        let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\"", n(self.w), n(self.h));
        if css {
            s += &format!(
                " role=\"img\" aria-labelledby=\"{id}t {id}d\" width=\"{}\" height=\"{}\"><title id=\"{id}t\">{}</title><desc id=\"{id}d\">{}</desc>",
                n(self.w),
                n(self.h),
                esc::text(&self.title),
                esc::text(&self.desc)
            );
        } else {
            s += &format!(" width=\"{}\" height=\"{}\">", n(self.w), n(self.h));
        }
        for it in &self.items {
            let mut a = String::new();
            if css && !it.key.is_empty() {
                a += &format!(" data-key=\"{}\"", esc::attr(&it.key));
            }
            if css && !it.corners.is_empty() {
                let ids: Vec<String> = it.corners.iter().map(u32::to_string).collect();
                a += &format!(" data-corners=\"{}\"", ids.join(" "));
            }
            let fill = col(it.fill);
            let paint = |a: &mut String| {
                if css {
                    *a += &format!(" style=\"fill:{fill}");
                    if it.stroke != Paint::None {
                        *a += &format!(";stroke:{};stroke-width:{}", col(it.stroke), n(it.stroke_w));
                    }
                    *a += "\"";
                } else {
                    *a += &format!(" fill=\"{fill}\"");
                    if it.stroke != Paint::None {
                        *a += &format!(" stroke=\"{}\" stroke-width=\"{}\"", col(it.stroke), n(it.stroke_w));
                    }
                }
                if it.stroke != Paint::None {
                    *a += " stroke-linecap=\"round\" stroke-linejoin=\"round\"";
                    if it.dash {
                        *a += &format!(" stroke-dasharray=\"{} {}\"", n(it.stroke_w * 3.0), n(it.stroke_w * 2.4));
                    } else if it.dots {
                        *a += &format!(" stroke-dasharray=\"0 {}\"", n(it.stroke_w * 2.4));
                    }
                }
                if it.opacity < 1.0 {
                    *a += &format!(" opacity=\"{}\"", n(it.opacity));
                }
            };
            paint(&mut a);
            let tip = if css && !it.tip.is_empty() {
                format!("<title>{}</title>", esc::text(&it.tip))
            } else {
                String::new()
            };
            match &it.shape {
                Shape::Rect { x, y, w, h, r } => {
                    let rr = if *r > 0.0 { format!(" rx=\"{}\"", n(*r)) } else { String::new() };
                    s += &format!(
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{rr}{a}>{tip}</rect>",
                        n(*x),
                        n(*y),
                        n(w.max(0.0)),
                        n(h.max(0.0))
                    )
                }
                Shape::Circle { cx, cy, r } => {
                    s += &format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\"{a}>{tip}</circle>", n(*cx), n(*cy), n(*r))
                }
                Shape::Path(segs) => s += &format!("<path d=\"{}\"{a}>{tip}</path>", d(segs)),
                Shape::Text { x, y, text, size, font, anchor } if !css && text.chars().any(|c| !crate::fonts::has_glyph(c, *font)) => {
                    // Drawn without a browser, a text takes one font for the
                    // whole run, so a label with a character its face lacks
                    // (Greek in Archivo) is set as pieces placed end to end.
                    let pieces = pieces(text, *font);
                    let total: f64 = pieces.iter().map(|(t, f)| crate::fonts::width(t, *f, *size)).sum();
                    let mut px = match anchor {
                        Anchor::Start => *x,
                        Anchor::Middle => *x - total / 2.0,
                        Anchor::End => *x - total,
                    };
                    for (t, f) in pieces {
                        let (family, weight, style) = face(f);
                        s += &format!(
                            "<text x=\"{}\" y=\"{}\" font-family=\"{family}\" font-size=\"{}\" font-weight=\"{weight}\" font-style=\"{style}\" text-anchor=\"start\"{a}>{}</text>",
                            n(px),
                            n(*y),
                            n(*size),
                            esc::text(&t)
                        );
                        px += crate::fonts::width(&t, f, *size);
                    }
                }
                Shape::Text { x, y, text, size, font, anchor } => {
                    let anchor = match anchor {
                        Anchor::Start => "start",
                        Anchor::Middle => "middle",
                        Anchor::End => "end",
                    };
                    let (family, weight, style) = face(*font);
                    let fam = if css {
                        let generic = match font {
                            Font::Mono => "monospace",
                            Font::Serif | Font::SerifItalic | Font::SerifBold | Font::SerifBoldItalic => "serif",
                            _ => "sans-serif",
                        };
                        format!("'{family}','XCharter',{generic}")
                    } else {
                        family.to_string()
                    };
                    s += &format!(
                        "<text x=\"{}\" y=\"{}\" font-family=\"{fam}\" font-size=\"{}\" font-weight=\"{weight}\" font-style=\"{style}\" text-anchor=\"{anchor}\"{a}>{}</text>",
                        n(*x),
                        n(*y),
                        n(*size),
                        esc::text(text)
                    );
                }
            }
        }
        s += "</svg>";
        s
    }
}

impl Item {
    pub fn fill(&mut self, p: Paint) -> &mut Self {
        self.fill = p;
        self
    }
    pub fn stroke(&mut self, p: Paint, w: f64) -> &mut Self {
        self.stroke = p;
        self.stroke_w = w;
        self
    }
    pub fn key(&mut self, k: impl Into<String>) -> &mut Self {
        self.key = k.into();
        self
    }
    pub fn tip(&mut self, k: impl Into<String>) -> &mut Self {
        self.tip = k.into();
        self
    }
    pub fn opacity(&mut self, o: f64) -> &mut Self {
        self.opacity = o;
        self
    }
    pub fn dash(&mut self, d: bool) -> &mut Self {
        self.dash = d;
        self
    }
    pub fn group(&mut self, g: usize) -> &mut Self {
        self.group = g;
        self
    }
}

/// Short, deterministic number formatting.
pub fn n(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let r = (v * 100.0).round() / 100.0;
    let r = if r == 0.0 { 0.0 } else { r };
    format!("{r}")
}

pub fn d(segs: &[Seg]) -> String {
    let mut s = String::new();
    for g in segs {
        match g {
            Seg::M(x, y) => s += &format!("M{} {}", n(*x), n(*y)),
            Seg::L(x, y) => s += &format!("L{} {}", n(*x), n(*y)),
            Seg::C(a, b, c, e, x, y) => {
                s += &format!("C{} {} {} {} {} {}", n(*a), n(*b), n(*c), n(*e), n(*x), n(*y))
            }
            Seg::Z => s.push('Z'),
        }
    }
    s
}

/// The SVG family, weight and style for a font.
fn face(font: Font) -> (&'static str, u16, &'static str) {
    match font {
        Font::SansSemi => ("Archivo", 600, "normal"),
        Font::SansBold => ("Archivo", 700, "normal"),
        Font::SansItalic => ("Archivo", 400, "italic"),
        Font::Mono => ("Chivo Mono", 400, "normal"),
        Font::Serif => ("XCharter", 400, "normal"),
        _ => ("Archivo", 400, "normal"),
    }
}

/// Split text into runs that one face can draw: characters the face lacks
/// go to the serif, which has Greek.
fn pieces(text: &str, font: Font) -> Vec<(String, Font)> {
    let mut out: Vec<(String, Font)> = vec![];
    for c in text.chars() {
        let f = if crate::fonts::has_glyph(c, font) { font } else { Font::Serif };
        match out.last_mut() {
            Some((t, g)) if *g == f => t.push(c),
            _ => out.push((c.to_string(), f)),
        }
    }
    out
}

/// One part of a mark's key, with `%`, `:` and `>` written as `%25`, `%3A`
/// and `%3E`, so that the parts of two different marks never join into the
/// same key. Text without those signs is unchanged.
pub fn key_part(v: impl std::fmt::Display) -> String {
    v.to_string().replace('%', "%25").replace(':', "%3A").replace('>', "%3E")
}

#[cfg(test)]
mod ramp_text {
    use super::*;
    use crate::theme::{ink, Palette};

    #[test]
    fn heatmap_labels_meet_aa_across_the_ramp() {
        for name in ["texotli", "nocheztli", "xiuquilitl", "tlilli", "#365E7D", "#7A1F1F", "#000000"] {
            let i = ink(name).unwrap();
            for p in [Palette::light(&i), Palette::dark(&i)] {
                for k in 0..=400 {
                    let t = k as f64 / 400.0;
                    let c = Paint::OnRamp(t).rgb(&p).unwrap().contrast(ramp(&p, t));
                    assert!(c >= 4.5, "{name} dark={} t={t} is {c:.2}", p.dark);
                }
            }
        }
    }
}

#[cfg(test)]
mod font_runs {
    #[test]
    fn missing_glyphs_get_their_own_span() {
        use crate::fonts::Font;
        let p = super::pieces("Failure probability δ", Font::Sans);
        assert_eq!(p, vec![("Failure probability ".to_string(), Font::Sans), ("δ".to_string(), Font::Serif)]);
    }
}
