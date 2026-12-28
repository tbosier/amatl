//! DrawingML for the objects a slide holds: text boxes with real paragraphs,
//! native equations, pictures, tables, and charts or diagrams as groups of
//! ordinary shapes. Positions are in slide units (points); EMU only here.

use super::parts::{hex, Faces};
use amatl_core::esc::{attr, text};
use amatl_core::fonts::{self, Font};
use amatl_core::math::{omml, Class, Math, Node};
use amatl_core::scene::{Anchor, Paint, Scene, Seg, Shape};
use amatl_core::theme::{Palette, Rgb};
use std::collections::HashMap;

pub fn emu(v: f64) -> i64 {
    if v.is_finite() {
        (v * 12700.0).round() as i64
    } else {
        0
    }
}

pub fn xfrm(x: f64, y: f64, w: f64, h: f64) -> String {
    format!("<a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>", emu(x), emu(y), emu(w.max(0.0)), emu(h.max(0.0)))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fam {
    Sans,
    Serif,
    Mono,
    Display,
    Math,
}

#[derive(Clone, Debug)]
pub struct Run {
    pub text: String,
    pub fam: Fam,
    pub bold: bool,
    pub italic: bool,
    pub sup: bool,
    pub sub: bool,
    pub caps: bool,
    pub strike: bool,
    /// Relationship id of an external link.
    pub link: Option<String>,
    pub color: Option<Rgb>,
    pub math: Option<Math>,
    /// Multiplier on the paragraph size.
    pub scale: f64,
}

impl Run {
    pub fn new(t: impl Into<String>, fam: Fam) -> Run {
        Run { text: t.into(), fam, bold: false, italic: false, sup: false, sub: false, caps: false, strike: false, link: None, color: None, math: None, scale: 1.0 }
    }
    pub fn bold(mut self) -> Run {
        self.bold = true;
        self
    }
    /// The bundled face used to measure this run.
    pub fn font(&self) -> Font {
        match self.fam {
            Fam::Mono => Font::Mono,
            Fam::Display => Font::Display,
            Fam::Math => Font::Math,
            Fam::Sans => match (self.bold, self.italic) {
                (true, _) => Font::SansSemi,
                (false, true) => Font::SansItalic,
                _ => Font::Sans,
            },
            Fam::Serif => match (self.bold, self.italic) {
                (true, true) => Font::SerifBoldItalic,
                (true, false) => Font::SerifBold,
                (false, true) => Font::SerifItalic,
                _ => Font::Serif,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Al {
    L,
    C,
    R,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bullet {
    None,
    Char,
    Num(u64),
}

#[derive(Clone, Debug)]
pub struct Para {
    pub runs: Vec<Run>,
    pub size: f64,
    pub color: Rgb,
    pub align: Al,
    pub bullet: Bullet,
    pub mar_l: f64,
    pub indent: f64,
    pub before: f64,
    pub lh: f64,
    /// Display math set as its own paragraph.
    pub math: Option<Math>,
}

impl Para {
    pub fn new(runs: Vec<Run>, size: f64, color: Rgb) -> Para {
        Para { runs, size, color, align: Al::L, bullet: Bullet::None, mar_l: 0.0, indent: 0.0, before: 0.0, lh: 1.28, math: None }
    }
    pub fn has_math(&self) -> bool {
        self.math.is_some() || self.runs.iter().any(|r| r.math.is_some())
    }
}

/// How many lines a paragraph takes at a width, breaking where PowerPoint
/// would: at spaces, with the bundled metrics. A small margin covers the
/// difference between our measure and the renderer's.
pub fn lines(p: &Para, width: f64) -> usize {
    let avail = (width - p.mar_l).max(10.0) * 0.965;
    let mut n = 1;
    let mut x = 0.0;
    let mut pending_space = 0.0;
    for r in &p.runs {
        let size = p.size * r.scale;
        let (font, t) = match &r.math {
            Some(m) => (Font::Math, m.plain()),
            None => (r.font(), r.text.clone()),
        };
        if r.math.is_some() {
            let w = fonts::width(&t, font, size) * 1.08;
            if x > 0.0 && x + pending_space + w > avail {
                n += 1;
                x = w;
            } else {
                x += pending_space + w;
            }
            pending_space = 0.0;
            continue;
        }
        let space = fonts::width(" ", font, size);
        for (k, part) in t.split('\n').enumerate() {
            if k > 0 {
                n += 1;
                x = 0.0;
                pending_space = 0.0;
            }
            let mut first = true;
            for word in part.split(' ') {
                if !first {
                    pending_space += space;
                }
                first = false;
                if word.is_empty() {
                    continue;
                }
                let w = fonts::width(word, font, size);
                if x > 0.0 && x + pending_space + w > avail {
                    n += 1;
                    x = w;
                } else {
                    x += pending_space + w;
                }
                pending_space = 0.0;
            }
        }
    }
    n
}

pub fn line_h(p: &Para) -> f64 {
    p.size * p.lh
}

/// Height of a run of paragraphs at a width.
pub fn height(paras: &[Para], width: f64, math_h: &dyn Fn(&Math, f64) -> f64) -> f64 {
    let mut h = 0.0;
    for (k, p) in paras.iter().enumerate() {
        if k > 0 {
            h += p.before;
        }
        h += match &p.math {
            Some(m) => math_h(m, p.size).max(line_h(p)),
            None => lines(p, width) as f64 * line_h(p),
        };
    }
    h
}

pub struct Ctx<'a> {
    pub faces: &'a Faces,
    pub pal: &'a Palette,
}

impl Ctx<'_> {
    fn face(&self, r: &Run) -> (&'static str, bool) {
        let f = self.faces;
        match r.fam {
            Fam::Mono => (f.mono, r.bold),
            Fam::Math => ("Cambria Math", false),
            Fam::Display => (f.display, f.safe),
            Fam::Serif => (f.serif, r.bold),
            Fam::Sans if r.bold && !f.safe => (f.sans_semi, false),
            Fam::Sans => (f.sans, r.bold),
        }
    }

    fn rpr(&self, r: &Run, size: f64, color: Rgb) -> String {
        let (face, b) = self.face(r);
        let mut a = format!("<a:rPr lang=\"en-US\" sz=\"{}\"", sz(size * r.scale));
        if b {
            a += " b=\"1\"";
        }
        if r.italic {
            a += " i=\"1\"";
        }
        if r.strike {
            a += " strike=\"sngStrike\"";
        }
        if r.caps {
            a += " cap=\"small\"";
        }
        if r.sup {
            a += " baseline=\"30000\"";
        } else if r.sub {
            a += " baseline=\"-25000\"";
        }
        a += " dirty=\"0\">";
        a += &format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:latin typeface=\"{}\"/>", hex(r.color.unwrap_or(color)), attr(face));
        if let Some(id) = &r.link {
            a += &format!("<a:hlinkClick r:id=\"{id}\"/>");
        }
        a += "</a:rPr>";
        a
    }

    /// Paragraphs as DrawingML. With `native` false, equations become plain
    /// text, for viewers that cannot read Office Math.
    pub fn paras(&self, ps: &[Para], native: bool) -> String {
        let mut s = String::new();
        for (k, p) in ps.iter().enumerate() {
            s += "<a:p><a:pPr";
            if p.mar_l > 0.0 || p.indent != 0.0 {
                s += &format!(" marL=\"{}\" indent=\"{}\"", emu(p.mar_l), emu(p.indent));
            }
            s += match p.align {
                Al::L => " algn=\"l\"",
                Al::C => " algn=\"ctr\"",
                Al::R => " algn=\"r\"",
            };
            s += &format!("><a:lnSpc><a:spcPts val=\"{}\"/></a:lnSpc>", sz(line_h(p)));
            let before = if k == 0 { 0.0 } else { p.before };
            s += &format!("<a:spcBef><a:spcPts val=\"{}\"/></a:spcBef>", sz(before));
            match p.bullet {
                Bullet::None => s += "<a:buNone/>",
                Bullet::Char => s += &format!("<a:buClr><a:srgbClr val=\"{}\"/></a:buClr><a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/>", hex(self.pal.muted)),
                Bullet::Num(n) => s += &format!("<a:buClr><a:srgbClr val=\"{}\"/></a:buClr><a:buFont typeface=\"+mj-lt\"/><a:buAutoNum type=\"arabicPeriod\" startAt=\"{}\"/>", hex(self.pal.muted), n.clamp(1, 32767)),
            }
            s += "</a:pPr>";
            if let Some(m) = &p.math {
                if native {
                    s += &format!(
                        "<a14:m><m:oMathPara xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:oMathParaPr><m:jc m:val=\"centerGroup\"/></m:oMathParaPr>{}</m:oMathPara></a14:m>",
                        omml::write(m, sz(p.size) as u32, &hex(p.color))
                    );
                } else {
                    let r = Run { italic: true, ..Run::new(m.plain(), Fam::Math) };
                    s += &format!("<a:r>{}<a:t>{}</a:t></a:r>", self.rpr(&r, p.size, p.color), text(&r.text));
                }
            }
            for r in &p.runs {
                if let Some(m) = &r.math {
                    if native {
                        s += &format!("<a14:m>{}</a14:m>", omml::write(m, sz(p.size * r.scale) as u32, &hex(r.color.unwrap_or(p.color))));
                    } else {
                        let mut rs = vec![];
                        linear(&m.node, &Run { color: r.color, ..Run::new("", Fam::Math) }, &mut rs);
                        for fr in rs {
                            s += &format!("<a:r>{}<a:t>{}</a:t></a:r>", self.rpr(&fr, p.size, p.color), text(&fr.text));
                        }
                    }
                    continue;
                }
                for (j, part) in r.text.split('\n').enumerate() {
                    if j > 0 {
                        s += &format!("<a:br>{}</a:br>", self.rpr(r, p.size, p.color));
                    }
                    if !part.is_empty() {
                        s += &format!("<a:r>{}<a:t>{}</a:t></a:r>", self.rpr(r, p.size, p.color), text(part));
                    }
                }
            }
            s += &format!("<a:endParaRPr lang=\"en-US\" sz=\"{}\" dirty=\"0\"/></a:p>", sz(p.size));
        }
        if s.is_empty() {
            s = "<a:p><a:endParaRPr lang=\"en-US\"/></a:p>".into();
        }
        s
    }
}

/// Inline math as text runs, for viewers without Office Math: letters in
/// italic, scripts raised or lowered, anything harder in linear form.
pub fn linear(n: &Node, base: &Run, out: &mut Vec<Run>) {
    let push = |out: &mut Vec<Run>, t: &str, italic: bool| out.push(Run { text: t.to_string(), italic, ..base.clone() });
    match n {
        Node::Row(v) => v.iter().for_each(|c| linear(c, base, out)),
        Node::Sym { text: t, class, upright } => match class {
            Class::Bin | Class::Rel => push(out, &format!(" {t} "), false),
            Class::Punct => push(out, &format!("{t} "), false),
            _ => push(out, t, !upright && t.chars().count() == 1 && t.chars().all(char::is_alphabetic)),
        },
        Node::Num(t) | Node::Text(t) => push(out, t, false),
        Node::Func { name, .. } => push(out, name, false),
        Node::Script { base: b, sub, sup, .. } => {
            linear(b, base, out);
            if let Some(x) = sub {
                linear(x, &Run { sub: true, ..base.clone() }, out);
            }
            if let Some(x) = sup {
                linear(x, &Run { sup: true, ..base.clone() }, out);
            }
        }
        Node::Fence { open, close, body } => {
            push(out, open, false);
            linear(body, base, out);
            push(out, close, false);
        }
        Node::Key { body, .. } | Node::Display(_, body) | Node::Boxed(body) => linear(body, base, out),
        Node::Space(_) => push(out, " ", false),
        Node::Arrow { .. } | Node::Classed { class: Class::Rel | Class::Bin, .. } => {
            let m = Math { tex: String::new(), node: n.clone() };
            push(out, &format!(" {} ", m.plain()), false)
        }
        other => {
            let m = Math { tex: String::new(), node: other.clone() };
            push(out, &m.plain(), false)
        }
    }
}

/// Hundredths of a point.
pub fn sz(v: f64) -> i64 {
    (v * 100.0).round().clamp(100.0, 400000.0) as i64
}

pub struct TextBox<'a> {
    pub id: u32,
    pub name: String,
    pub descr: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub paras: &'a [Para],
    pub fill: Option<Rgb>,
    /// Left, top, right, bottom.
    pub inset: (f64, f64, f64, f64),
    pub anchor: &'static str,
    pub wrap: bool,
    /// Placeholder type, for slide titles.
    pub ph: Option<&'static str>,
}

impl Ctx<'_> {
    fn sp(&self, b: &TextBox, native: bool) -> String {
        let nv = match b.ph {
            Some(t) => format!("<p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"{t}\"/></p:nvPr>"),
            None => "<p:cNvSpPr txBox=\"1\"/><p:nvPr/>".into(),
        };
        let descr = if b.descr.is_empty() { String::new() } else { format!(" descr=\"{}\"", attr(&b.descr)) };
        let fill = match b.fill {
            Some(c) => format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", hex(c)),
            None => "<a:noFill/>".into(),
        };
        let (l, t, r, bt) = b.inset;
        format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{}\"{descr}/>{nv}</p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>{fill}<a:ln><a:noFill/></a:ln></p:spPr>\
<p:txBody><a:bodyPr wrap=\"{}\" lIns=\"{}\" tIns=\"{}\" rIns=\"{}\" bIns=\"{}\" anchor=\"{}\" rtlCol=\"0\"><a:noAutofit/></a:bodyPr><a:lstStyle/>{}</p:txBody></p:sp>",
            b.id,
            attr(&b.name),
            xfrm(b.x, b.y, b.w, b.h),
            if b.wrap { "square" } else { "none" },
            emu(l),
            emu(t),
            emu(r),
            emu(bt),
            b.anchor,
            self.paras(b.paras, native)
        )
    }

    /// A text box. If it holds equations, PowerPoint gets them as editable
    /// Office Math and other viewers get the same box with linear text.
    pub fn text_box(&self, b: &TextBox) -> String {
        if b.paras.iter().any(Para::has_math) {
            format!(
                "<mc:AlternateContent xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"><mc:Choice xmlns:a14=\"http://schemas.microsoft.com/office/drawing/2010/main\" Requires=\"a14\">{}</mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>",
                self.sp(b, true),
                self.sp(b, false)
            )
        } else {
            self.sp(b, false)
        }
    }

    /// Display math: editable Office Math, with a picture for other viewers.
    /// The fallback is a shape filled with the picture, which is what
    /// PowerPoint itself writes there; the extension does not allow `p:pic`.
    pub fn equation(&self, b: &TextBox, png_rid: &str, fb: (f64, f64, f64, f64)) -> String {
        let descr = if b.descr.is_empty() { String::new() } else { format!(" descr=\"{}\"", attr(&b.descr)) };
        format!(
            "<mc:AlternateContent xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"><mc:Choice xmlns:a14=\"http://schemas.microsoft.com/office/drawing/2010/main\" Requires=\"a14\">{}</mc:Choice><mc:Fallback>\
<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{}\"{descr}/><p:cNvSpPr><a:spLocks noChangeAspect=\"1\"/></p:cNvSpPr><p:nvPr/></p:nvSpPr>\
<p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:blipFill><a:blip r:embed=\"{png_rid}\"/><a:stretch><a:fillRect/></a:stretch></a:blipFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp></mc:Fallback></mc:AlternateContent>",
            self.sp(b, true),
            b.id,
            attr(&b.name),
            xfrm(fb.0, fb.1, fb.2, fb.3)
        )
    }
}

/// A picture. An SVG goes in with a PNG beside it for viewers without SVG.
pub fn picture(id: u32, name: &str, descr: &str, x: f64, y: f64, w: f64, h: f64, rid: &str, svg_rid: Option<&str>) -> String {
    let ext = svg_rid
        .map(|s| format!("<a:extLst><a:ext uri=\"{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}\"><asvg:svgBlip xmlns:asvg=\"http://schemas.microsoft.com/office/drawing/2016/SVG/main\" r:embed=\"{s}\"/></a:ext></a:extLst>"))
        .unwrap_or_default();
    format!(
        "<p:pic><p:nvPicPr><p:cNvPr id=\"{id}\" name=\"{}\" descr=\"{}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"{rid}\">{ext}</a:blip><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>",
        attr(name),
        attr(descr),
        xfrm(x, y, w, h)
    )
}

pub struct Cell {
    pub paras: Vec<Para>,
}

/// A table with rules in the booktabs manner: a heavy rule above and below,
/// a light one under the header, no verticals and no fills.
pub fn table(c: &Ctx, id: u32, name: &str, x: f64, y: f64, cols: &[f64], rows: &[(f64, Vec<Cell>)], header: bool) -> String {
    let w: f64 = cols.iter().sum();
    let h: f64 = rows.iter().map(|r| r.0).sum();
    let mut s = format!(
        "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{id}\" name=\"{}\"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>\
<p:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></p:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr firstRow=\"{}\"/><a:tblGrid>",
        attr(name),
        emu(x),
        emu(y),
        emu(w),
        emu(h),
        u8::from(header)
    );
    for cw in cols {
        s += &format!("<a:gridCol w=\"{}\"/>", emu(*cw));
    }
    s += "</a:tblGrid>";
    let rule = |tag: &str, wt: f64| format!("<a:{tag} w=\"{}\" cap=\"flat\" cmpd=\"sng\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:prstDash val=\"solid\"/></a:{tag}>", emu(wt), hex(c.pal.ink));
    let none = |tag: &str| format!("<a:{tag} w=\"0\"><a:noFill/></a:{tag}>");
    let last = rows.len().saturating_sub(1);
    for (ri, (rh, cells)) in rows.iter().enumerate() {
        s += &format!("<a:tr h=\"{}\">", emu(*rh));
        for (ci, cell) in cells.iter().enumerate() {
            let top = if ri == 0 { rule("lnT", 0.9) } else if header && ri == 1 { rule("lnT", 0.5) } else { none("lnT") };
            let bot = if ri == last { rule("lnB", 0.9) } else if header && ri == 0 { rule("lnB", 0.5) } else { none("lnB") };
            let ml = if ci == 0 { 0.0 } else { 8.0 };
            let mr = if ci + 1 == cells.len() { 0.0 } else { 8.0 };
            s += &format!(
                "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{}</a:txBody><a:tcPr marL=\"{}\" marR=\"{}\" marT=\"{}\" marB=\"{}\" anchor=\"b\">{}{}{top}{bot}<a:noFill/></a:tcPr></a:tc>",
                c.paras(&cell.paras, false),
                emu(ml),
                emu(mr),
                emu(7.0),
                emu(7.0),
                none("lnL"),
                none("lnR")
            );
        }
        s += "</a:tr>";
    }
    s += "</a:tbl></a:graphicData></a:graphic></p:graphicFrame>";
    s
}

/// A scene as native shapes, scaled by `k` and placed at (x, y).
/// Text that belongs to a box goes inside that box, so a diagram node stays
/// one object when edited. Shapes with a key are named `!!key` so that
/// PowerPoint's Morph transition can match them across slides.
pub fn scene(c: &Ctx, ids: &mut u32, name: &str, descr: &str, sc: &Scene, x: f64, y: f64, k: f64) -> String {
    let (w, h) = (sc.w * k, sc.h * k);
    // Shapes go on the slide directly, not in a group: Quick Look drops
    // custom geometry inside a group. A clear box behind the figure carries
    // its name and description. An unnamed scene (a callout's icon) gets
    // no box, and no id either: the caller registers every id this scene
    // takes for its reveal step, so an id without a shape would leave
    // the step animating a shape that is not on the slide.
    let mut s = if name.is_empty() {
        String::new()
    } else {
        let gid = *ids;
        *ids += 1;
        format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{gid}\" name=\"{}\" descr=\"{}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/><a:ln><a:noFill/></a:ln></p:spPr></p:sp>",
            attr(name),
            attr(descr),
            xfrm(x, y, w, h)
        )
    };
    // Boxes that own text, by group.
    let mut owner: HashMap<usize, usize> = HashMap::new();
    for (i, it) in sc.items.iter().enumerate() {
        if it.group > 0 && matches!(it.shape, Shape::Rect { .. } | Shape::Circle { .. }) {
            owner.entry(it.group).or_insert(i);
        }
    }
    let mut inner: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, it) in sc.items.iter().enumerate() {
        if let Shape::Text { .. } = it.shape {
            if let Some(&o) = owner.get(&it.group) {
                inner.entry(o).or_default().push(i);
            }
        }
    }
    let px = |v: f64| x + v * k;
    let py = |v: f64| y + v * k;
    for (i, it) in sc.items.iter().enumerate() {
        if let Shape::Text { .. } = it.shape {
            if owner.contains_key(&it.group) {
                continue;
            }
        }
        // A path with no points draws nothing; it takes no id, for the
        // same reason the unnamed scene above does not.
        if let Shape::Path(segs) = &it.shape {
            if !segs.iter().any(|g| matches!(g, Seg::M(..) | Seg::L(..) | Seg::C(..))) {
                continue;
            }
        }
        let id = *ids;
        *ids += 1;
        let nm = if it.key.is_empty() { format!("Shape {id}") } else { format!("!!{}", it.key) };
        let tip = if it.tip.is_empty() { String::new() } else { format!(" descr=\"{}\"", attr(&it.tip)) };
        let fill = paint(c.pal, it.fill, it.opacity);
        let ln = if it.stroke == Paint::None {
            "<a:ln><a:noFill/></a:ln>".to_string()
        } else {
            let dash = if it.dash {
                "<a:prstDash val=\"dash\"/>"
            } else if it.dots {
                "<a:prstDash val=\"sysDot\"/>"
            } else {
                ""
            };
            format!("<a:ln w=\"{}\" cap=\"rnd\">{}{dash}<a:round/></a:ln>", emu(it.stroke_w * k), paint(c.pal, it.stroke, it.opacity))
        };
        match &it.shape {
            Shape::Rect { x: rx, y: ry, w: rw, h: rh, r } => {
                let geo = if *r > 0.0 && rw.min(*rh) > 0.0 {
                    let adj = ((r / rw.min(*rh)) * 100000.0).round().min(50000.0) as i64;
                    format!("<a:prstGeom prst=\"roundRect\"><a:avLst><a:gd name=\"adj\" fmla=\"val {adj}\"/></a:avLst></a:prstGeom>")
                } else {
                    "<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>".into()
                };
                s += &format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{}\"{tip}/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{geo}{fill}{ln}</p:spPr>", attr(&nm), xfrm(px(*rx), py(*ry), rw * k, rh * k));
                s += &owned_text(c, sc, inner.get(&i), k);
                s += "</p:sp>";
            }
            Shape::Circle { cx, cy, r } => {
                s += &format!(
                    "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{}\"{tip}/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"ellipse\"><a:avLst/></a:prstGeom>{fill}{ln}</p:spPr>",
                    attr(&nm),
                    xfrm(px(cx - r), py(cy - r), 2.0 * r * k, 2.0 * r * k)
                );
                s += &owned_text(c, sc, inner.get(&i), k);
                s += "</p:sp>";
            }
            Shape::Path(segs) => {
                s += &path(id, &nm, &tip, segs, &px, &py, &fill, &ln, it.fill == Paint::None, it.stroke == Paint::None);
            }
            Shape::Text { x: tx, y: ty, text: t, size, font, anchor } => {
                let size = size * k;
                let tw = fonts::width(t, *font, size) + size * 0.5;
                let left = match anchor {
                    Anchor::Start => px(*tx),
                    Anchor::Middle => px(*tx) - tw / 2.0,
                    Anchor::End => px(*tx) - tw,
                };
                let top = py(*ty) - fonts::ascent(*font) * size;
                let al = match anchor {
                    Anchor::Start => Al::L,
                    Anchor::Middle => Al::C,
                    Anchor::End => Al::R,
                };
                let mut p = Para::new(vec![scene_run(t, *font, it.fill.rgb(c.pal))], size, c.pal.ink);
                p.align = al;
                p.lh = 1.2;
                let b = TextBox {
                    id,
                    name: nm,
                    descr: String::new(),
                    x: left,
                    y: top,
                    w: tw,
                    h: size * 1.25,
                    paras: &[p],
                    fill: None,
                    inset: (0.0, 0.0, 0.0, 0.0),
                    anchor: "t",
                    wrap: false,
                    ph: None,
                };
                s += &c.text_box(&b);
            }
        }
    }
    s
}

fn scene_run(t: &str, font: Font, color: Option<Rgb>) -> Run {
    let fam = match font {
        Font::Mono => Fam::Mono,
        Font::Serif | Font::SerifItalic | Font::SerifBold | Font::SerifBoldItalic => Fam::Serif,
        Font::Display => Fam::Display,
        Font::Math => Fam::Math,
        _ => Fam::Sans,
    };
    let mut r = Run::new(t, fam);
    r.bold = matches!(font, Font::SansSemi | Font::SansBold | Font::SerifBold | Font::SerifBoldItalic);
    r.italic = matches!(font, Font::SansItalic | Font::SerifItalic | Font::SerifBoldItalic);
    r.color = color;
    r
}

fn owned_text(c: &Ctx, sc: &Scene, idx: Option<&Vec<usize>>, k: f64) -> String {
    let Some(idx) = idx else {
        return String::new();
    };
    let mut ps = vec![];
    for &i in idx {
        if let Shape::Text { text: t, size, font, .. } = &sc.items[i].shape {
            let mut p = Para::new(vec![scene_run(t, *font, sc.items[i].fill.rgb(c.pal))], size * k, c.pal.ink);
            p.align = Al::C;
            p.lh = 1.2;
            ps.push(p);
        }
    }
    format!("<p:txBody><a:bodyPr wrap=\"none\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"ctr\" rtlCol=\"0\"><a:noAutofit/></a:bodyPr><a:lstStyle/>{}</p:txBody>", c.paras(&ps, false))
}

fn paint(p: &Palette, x: Paint, opacity: f64) -> String {
    match x.rgb(p) {
        None => "<a:noFill/>".into(),
        Some(c) if opacity < 1.0 => format!("<a:solidFill><a:srgbClr val=\"{}\"><a:alpha val=\"{}\"/></a:srgbClr></a:solidFill>", hex(c), (opacity.clamp(0.0, 1.0) * 100000.0).round() as i64),
        Some(c) => format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", hex(c)),
    }
}

#[allow(clippy::too_many_arguments)]
fn path(id: u32, nm: &str, tip: &str, segs: &[Seg], px: &dyn Fn(f64) -> f64, py: &dyn Fn(f64) -> f64, fill: &str, ln: &str, no_fill: bool, no_stroke: bool) -> String {
    let mut pts = vec![];
    for g in segs {
        match *g {
            Seg::M(a, b) | Seg::L(a, b) => pts.push((px(a), py(b))),
            Seg::C(a, b, c2, d, e, f) => pts.extend([(px(a), py(b)), (px(c2), py(d)), (px(e), py(f))]),
            Seg::Z => {}
        }
    }
    if pts.is_empty() {
        return String::new();
    }
    let x0 = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let y0 = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let x1 = pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let y1 = pts.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let (w, h) = (emu(x1 - x0).max(1), emu(y1 - y0).max(1));
    let pt = |a: f64, b: f64| format!("<a:pt x=\"{}\" y=\"{}\"/>", emu(a - x0).clamp(0, w), emu(b - y0).clamp(0, h));
    let mut d = String::new();
    for g in segs {
        match *g {
            Seg::M(a, b) => d += &format!("<a:moveTo>{}</a:moveTo>", pt(px(a), py(b))),
            Seg::L(a, b) => d += &format!("<a:lnTo>{}</a:lnTo>", pt(px(a), py(b))),
            Seg::C(a, b, c2, dd, e, f) => d += &format!("<a:cubicBezTo>{}{}{}</a:cubicBezTo>", pt(px(a), py(b)), pt(px(c2), py(dd)), pt(px(e), py(f))),
            Seg::Z => d += "<a:close/>",
        }
    }
    let mut pa = format!("<a:path w=\"{w}\" h=\"{h}\"");
    if no_fill {
        pa += " fill=\"none\"";
    }
    if no_stroke {
        pa += " stroke=\"0\"";
    }
    pa += ">";
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{}\"{tip}/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm>\
<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l=\"l\" t=\"t\" r=\"r\" b=\"b\"/><a:pathLst>{pa}{d}</a:path></a:pathLst></a:custGeom>{fill}{ln}</p:spPr></p:sp>",
        attr(nm),
        emu(x0),
        emu(y0)
    )
}
