//! Layout of commutative diagrams. Given the size of every cell and label,
//! measured by the caller, this places them and draws the arrows. All
//! lengths are in em of the math around the diagram, with y pointing down.
//!
//! Proportions follow tikz-cd (separations, inner margins, label distance,
//! shifts, bends). Arrow tips are the outlines of the arrows in the bundled
//! math font, so a drawn arrow matches a typed `\to`.

use super::cd::{Arrow, Cd, Dash, LabelBody, LoopSide, Side, Tip};
use super::Math;
use crate::scene::{key_part, Seg};

/// Size of a piece of math: width, height above the baseline, depth below.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub w: f64,
    pub up: f64,
    pub down: f64,
}

/// Size of labels, the first script size of the math font.
pub const SCRIPT: f64 = 0.7;
/// Line thickness of the arrows in XCharter Math.
const LINE: f64 = 0.058;
/// Height of the math axis, where arrows between cells in a row run.
const AXIS: f64 = 0.28;
/// Clear space around a cell: 1ex and 0.85ex, as in tikz-cd.
const CELL_X: f64 = 0.45;
const CELL_Y: f64 = 0.38;
/// Distance from an arrow to its label: 0.5ex.
const LABEL_GAP: f64 = 0.22;
/// Half the distance between the lines of a double arrow.
const DOUBLE: f64 = 0.094;
/// One step of `shift left`.
const SHIFT: f64 = 0.25;
/// Half the gap an arrow gets where another crosses over it.
const CROSS: f64 = 0.26;
const BEND: f64 = 0.3915;

/// Math placed by the middle of its width and by its baseline.
#[derive(Debug, Clone)]
pub struct Text<'a> {
    pub math: &'a Math,
    pub x: f64,
    pub y: f64,
    pub size: Size,
    pub label: bool,
    /// Which edge stays put when a viewer sets the math a little wider or
    /// narrower: the left (-1), the middle (0) or the right (1).
    pub hold: i8,
    pub key: String,
}

/// A shape in the text color: a stroke of the given width, or a fill.
#[derive(Debug, Clone)]
pub struct Mark {
    pub segs: Vec<Seg>,
    pub stroke: Option<f64>,
    /// Lengths of a dash and a gap.
    pub dash: Option<(f64, f64)>,
    pub dotted: bool,
    /// Marks of one arrow share an index and a key.
    pub arrow: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Drawing<'a> {
    pub w: f64,
    pub h: f64,
    pub texts: Vec<Text<'a>>,
    pub marks: Vec<Mark>,
    /// One key per arrow: its ends and its label.
    pub keys: Vec<String>,
    /// Labels that still lie on another arrow or its label after the gaps
    /// grew, such as a label between two parallel arrows: (arrow, label).
    pub crossed: Vec<(usize, usize)>,
}

type V = (f64, f64);

fn add(a: V, b: V) -> V {
    (a.0 + b.0, a.1 + b.1)
}
fn sub(a: V, b: V) -> V {
    (a.0 - b.0, a.1 - b.1)
}
fn mul(a: V, k: f64) -> V {
    (a.0 * k, a.1 * k)
}
fn dot(a: V, b: V) -> f64 {
    a.0 * b.0 + a.1 * b.1
}
fn len(a: V) -> f64 {
    a.0.hypot(a.1)
}
fn unit(a: V) -> V {
    let l = len(a);
    if l < 1e-9 {
        (1.0, 0.0)
    } else {
        mul(a, 1.0 / l)
    }
}
/// The left of a direction of travel, on a page with y pointing down.
fn left(d: V) -> V {
    (d.1, -d.0)
}
/// Turn counterclockwise, as seen on the page.
fn turn(d: V, degrees: f64) -> V {
    let (s, c) = degrees.to_radians().sin_cos();
    (d.0 * c + d.1 * s, d.1 * c - d.0 * s)
}

#[derive(Debug, Clone, Copy)]
struct Curve {
    p: [V; 4],
    straight: bool,
}

impl Curve {
    fn line(a: V, b: V) -> Curve {
        let d = sub(b, a);
        Curve { p: [a, add(a, mul(d, 1.0 / 3.0)), add(a, mul(d, 2.0 / 3.0)), b], straight: true }
    }
    fn at(&self, t: f64) -> V {
        let u = 1.0 - t;
        let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        self.p.iter().zip(k).fold((0.0, 0.0), |s, (p, k)| add(s, mul(*p, k)))
    }
    fn dir(&self, t: f64) -> V {
        let h = 1e-3;
        unit(sub(self.at((t + h).min(1.0)), self.at((t - h).max(0.0))))
    }
    /// The part between two parameters, shifted sideways by `off`.
    fn part(&self, a: f64, b: f64, off: f64) -> Vec<Seg> {
        let shift = |t: f64| add(self.at(t), mul(left(self.dir(t)), off));
        let (p0, p3) = (shift(a), shift(b));
        if self.straight {
            return vec![Seg::M(p0.0, p0.1), Seg::L(p3.0, p3.1)];
        }
        // Hermite form, in pieces short enough that a line drawn beside a
        // tight bend keeps its distance.
        let slope = |t: f64, h: f64| {
            let u = 1.0 - t;
            let q = [sub(self.p[1], self.p[0]), sub(self.p[2], self.p[1]), sub(self.p[3], self.p[2])];
            mul(add(add(mul(q[0], u * u), mul(q[1], 2.0 * u * t)), mul(q[2], t * t)), h)
        };
        let n = if off == 0.0 { 1 } else { 8 };
        let h = (b - a) / f64::from(n);
        let mut v = vec![Seg::M(p0.0, p0.1)];
        for i in 0..n {
            let (s, e) = (a + h * f64::from(i), a + h * f64::from(i + 1));
            let (q0, q3) = (shift(s), if i + 1 == n { p3 } else { shift(e) });
            // A sideways shift stretches or shrinks the tangent.
            let k = |t: f64| 1.0 - off * self.bend_at(t);
            let (c1, c2) = (add(q0, mul(slope(s, h), k(s))), sub(q3, mul(slope(e, h), k(e))));
            v.push(Seg::C(c1.0, c1.1, c2.0, c2.1, q3.0, q3.1));
        }
        v
    }
    /// Curvature, positive when the curve turns left.
    fn bend_at(&self, t: f64) -> f64 {
        let (u, q) = (1.0 - t, [sub(self.p[1], self.p[0]), sub(self.p[2], self.p[1]), sub(self.p[3], self.p[2])]);
        let d1 = mul(add(add(mul(q[0], u * u), mul(q[1], 2.0 * u * t)), mul(q[2], t * t)), 3.0);
        let d2 = mul(add(mul(sub(q[1], q[0]), u), mul(sub(q[2], q[1]), t)), 6.0);
        let l = len(d1);
        if l < 1e-9 {
            return 0.0;
        }
        // With y pointing down, a left turn has a negative cross product.
        -(d1.0 * d2.1 - d1.1 * d2.0) / (l * l * l)
    }
    fn length(&self, a: f64, b: f64) -> f64 {
        let n = 24;
        (0..n).map(|i| {
            let t = |i: usize| a + (b - a) * i as f64 / n as f64;
            len(sub(self.at(t(i + 1)), self.at(t(i))))
        }).sum()
    }
    /// Parameter at a distance `d` along the curve from its start.
    fn param(&self, d: f64) -> f64 {
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..24 {
            let m = (lo + hi) / 2.0;
            if self.length(0.0, m) < d {
                lo = m;
            } else {
                hi = m;
            }
        }
        lo
    }
    fn moved(mut self, by: V) -> Curve {
        self.p.iter_mut().for_each(|p| *p = add(*p, by));
        self
    }
}

/// A box given by its edges.
#[derive(Debug, Clone, Copy)]
struct Rect {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

impl Rect {
    fn holds(&self, p: V) -> bool {
        p.0 > self.x0 && p.0 < self.x1 && p.1 > self.y0 && p.1 < self.y1
    }
    /// Does a short line touch the box?
    fn meets(&self, a: V, b: V) -> bool {
        let (mut lo, mut hi) = (0.0f64, 1.0f64);
        for (p, d, min, max) in [(a.0, b.0 - a.0, self.x0, self.x1), (a.1, b.1 - a.1, self.y0, self.y1)] {
            if d.abs() < 1e-12 {
                if p < min || p > max {
                    return false;
                }
                continue;
            }
            let (t0, t1) = ((min - p) / d, (max - p) / d);
            lo = lo.max(t0.min(t1));
            hi = hi.min(t0.max(t1));
        }
        lo <= hi
    }
    /// Where a ray from `c`, inside the box, leaves it.
    fn exit(&self, c: V, d: V) -> V {
        let tx = if d.0 > 1e-9 { (self.x1 - c.0) / d.0 } else if d.0 < -1e-9 { (self.x0 - c.0) / d.0 } else { f64::INFINITY };
        let ty = if d.1 > 1e-9 { (self.y1 - c.1) / d.1 } else if d.1 < -1e-9 { (self.y0 - c.1) / d.1 } else { f64::INFINITY };
        add(c, mul(d, tx.min(ty).max(0.0)))
    }
}

/// How far from the line of an arrow the ink of its shaft reaches.
fn half_line(a: &Arrow) -> f64 {
    LINE / 2.0 + if a.double { DOUBLE } else { 0.0 }
}

/// How far a bent arrow rises over the line between its ends.
fn bulge(a: &Arrow, length: f64) -> f64 {
    0.75 * BEND * length.max(0.0) * a.bend.abs().to_radians().sin()
}

const LOOP_H: f64 = 1.25;

/// Lay a diagram out. `sizes` holds the cells in reading order (with zero
/// for empty ones), then the labels in the order of the arrows.
pub fn draw<'a>(cd: &'a Cd, sizes: &[Size]) -> Drawing<'a> {
    let (nr, nc) = (cd.rows.len(), cd.rows.first().map_or(0, Vec::len));
    let size = |i: usize| sizes.get(i).copied().unwrap_or_default();
    // An empty cell is a point on the axis.
    let cell = |r: usize, c: usize| match &cd.rows[r][c] {
        Some(_) => size(r * nc + c),
        None => Size { w: 0.0, up: AXIS, down: -AXIS },
    };
    let mut next = nr * nc;
    let labels: Vec<Vec<Size>> = cd
        .arrows
        .iter()
        .map(|a| {
            a.labels
                .iter()
                .map(|l| {
                    next += 1;
                    match l.body {
                        LabelBody::Math(_) => size(next - 1),
                        LabelBody::Corner(..) => Size { w: 0.4, up: 0.2, down: 0.2 },
                    }
                })
                .collect()
        })
        .collect();

    let half: Vec<f64> = (0..nc).map(|c| (0..nr).map(|r| cell(r, c).w / 2.0 + CELL_X).fold(0.0, f64::max)).collect();
    let up: Vec<f64> = (0..nr).map(|r| (0..nc).map(|c| cell(r, c).up).fold(f64::MIN, f64::max) + CELL_Y - AXIS).collect();
    let down: Vec<f64> = (0..nr).map(|r| (0..nc).map(|c| cell(r, c).down).fold(f64::MIN, f64::max) + CELL_Y + AXIS).collect();

    // Distances between neighboring column centers and row axes. They start
    // at what tikz-cd would use and grow where a label needs more room.
    let mut dx: Vec<f64> = (1..nc).map(|c| half[c - 1] + cd.col_sep + half[c]).collect();
    let mut dy: Vec<f64> = (1..nr).map(|r| down[r - 1] + cd.row_sep + cd.extra.get(r - 1).copied().unwrap_or(0.0) + up[r]).collect();
    for _ in 0..3 {
        grow(cd, &labels, &cell, &mut dx, &mut dy);
    }
    let plan = {
        let first = arrange(cd, &labels, &cell, &dx, &dy);
        // Slanted arrows can still meet a label. Open the gaps around the
        // meeting a little at a time. Where that does not help, the label
        // sits on a crossing the author chose, so leave the grid alone.
        let mut found = meetings(cd, &first);
        let mut open = None;
        for _ in 0..16 {
            if found.is_empty() {
                break;
            }
            let last = open.as_ref().unwrap_or(&first);
            for (p, _) in &found {
                for (d, at, v) in [(&mut dx, &last.xs, p.0), (&mut dy, &last.ys, p.1)] {
                    if let Some(i) = (0..d.len()).find(|&i| v < at[i + 1]) {
                        d[i] += 0.12;
                    }
                }
            }
            let next = arrange(cd, &labels, &cell, &dx, &dy);
            found = meetings(cd, &next);
            open = Some(next);
        }
        match open {
            Some(p) if found.is_empty() => p,
            _ => first,
        }
    };
    let crossed: Vec<(usize, usize)> = meetings(cd, &plan).into_iter().map(|(_, at)| at).collect();
    let center = |(r, c): (usize, usize)| (plan.xs[c], plan.ys[r]);

    let mut out = Drawing { crossed, ..Default::default() };
    let mut seen = std::collections::HashMap::new();
    let mut unique = |k: String| {
        let k: String = k.chars().take(80).collect();
        let n: &mut usize = seen.entry(k.clone()).or_default();
        *n += 1;
        if *n == 1 {
            k
        } else {
            format!("{k} #{n}")
        }
    };
    // Each name or label is one part of a key: the signs that join parts
    // (`>`, `:`, `,` and `#`) are escaped inside it, so two different arrows
    // never get the same key.
    let part = |s: String| key_part(s).replace(',', "%2C").replace('#', "%23");
    let name = |(r, c): (usize, usize)| part(cd.rows[r][c].as_ref().map_or(format!("{r}.{c}"), Math::plain));
    for (r, row) in cd.rows.iter().enumerate() {
        for (c, m) in row.iter().enumerate() {
            if let Some(m) = m {
                let (x, y) = center((r, c));
                out.texts.push(Text { math: m, x, y: y + AXIS, size: cell(r, c), label: false, hold: 0, key: unique(format!("cd {}", part(m.plain()))) });
            }
        }
    }

    let curves = &plan.curves;
    for (i, (a, curve)) in cd.arrows.iter().zip(curves).enumerate() {
        let text: Vec<String> = a.labels.iter().map(|l| match &l.body { LabelBody::Math(m) => part(m.plain()), _ => "corner".into() }).collect();
        let key = unique(format!("cd {} > {}: {}", name(a.from), name(a.to), text.join(", ")));
        let mut holes: Vec<Rect> = vec![];
        for (j, (l, s)) in a.labels.iter().zip(&labels[i]).enumerate() {
            let (mid, hold) = plan.labels[i][j];
            let (hw, hh) = (s.w / 2.0, (s.up + s.down) / 2.0);
            if l.side == Side::Over && !a.phantom {
                let m = 0.16;
                holes.push(Rect { x0: mid.0 - hw - m, x1: mid.0 + hw + m, y0: mid.1 - hh - m, y1: mid.1 + hh + m });
            }
            match &l.body {
                LabelBody::Math(m) => out.texts.push(Text { math: m, x: mid.0, y: mid.1 - hh + s.up, size: *s, label: !l.full, hold, key: format!("{key} #label{j}") }),
                LabelBody::Corner(sx, sy) => {
                    let (hx, hy) = (f64::from(*sx) * 0.19, f64::from(*sy) * 0.19);
                    let (x, y) = mid;
                    let segs = vec![Seg::M(x - hx, y + hy), Seg::L(x + hx, y + hy), Seg::L(x + hx, y - hy)];
                    out.marks.push(Mark { segs, stroke: Some(0.045), dash: None, dotted: false, arrow: i });
                }
            }
        }
        if !a.phantom {
            // An arrow from the same object meets this one at the object,
            // which is not a crossing, so only its later part counts.
            let over: Vec<(&Curve, bool)> = cd.arrows[i + 1..]
                .iter()
                .zip(&curves[i + 1..])
                .filter(|(b, _)| b.crossing && !b.phantom)
                .map(|(b, c)| (c, [b.from, b.to].iter().any(|e| *e == a.from || *e == a.to)))
                .collect();
            stroke(a, curve, i, &holes, &over, &mut out.marks);
        }
        out.keys.push(key);
    }
    settle(&mut out);
    out
}

/// Where everything goes for given distances between columns and rows.
struct Plan {
    xs: Vec<f64>,
    ys: Vec<f64>,
    curves: Vec<Curve>,
    /// Middle of each label, and which edge to hold.
    labels: Vec<Vec<(V, i8)>>,
    boxes: Vec<Vec<Rect>>,
}

fn arrange(cd: &Cd, labels: &[Vec<Size>], cell: &dyn Fn(usize, usize) -> Size, dx: &[f64], dy: &[f64]) -> Plan {
    let sum = |d: &[f64]| {
        let mut v = vec![0.0];
        d.iter().for_each(|x| v.push(v[v.len() - 1] + x));
        v
    };
    let (xs, ys) = (sum(dx), sum(dy));
    let center = |(r, c): (usize, usize)| (xs[c], ys[r]);
    let around = |(r, c): (usize, usize)| {
        let (s, (x, y)) = (cell(r, c), center((r, c)));
        Rect { x0: x - s.w / 2.0 - CELL_X, x1: x + s.w / 2.0 + CELL_X, y0: y + AXIS - s.up - CELL_Y, y1: y + AXIS + s.down + CELL_Y }
    };
    let curves: Vec<Curve> = cd.arrows.iter().map(|a| route(a, &center, &around)).collect();
    let (mut mids, mut boxes) = (vec![], vec![]);
    for ((a, curve), ls) in cd.arrows.iter().zip(&curves).zip(labels) {
        let m: Vec<(V, i8)> = a.labels.iter().zip(ls).map(|(l, s)| beside(a, curve, l.side, l.pos, *s)).collect();
        boxes.push(
            m.iter()
                .zip(ls)
                .map(|((p, _), s)| {
                    let (hw, hh) = (s.w / 2.0, (s.up + s.down) / 2.0);
                    Rect { x0: p.0 - hw, x1: p.0 + hw, y0: p.1 - hh, y1: p.1 + hh }
                })
                .collect(),
        );
        mids.push(m);
    }
    Plan { xs, ys, curves, labels: mids, boxes }
}

/// The middle of a label on one side of its arrow, or on it.
fn beside(a: &Arrow, curve: &Curve, side: Side, pos: f64, s: Size) -> (V, i8) {
    let p = curve.at(pos);
    if side == Side::Over {
        return (p, 0);
    }
    let d = curve.dir(pos);
    let n = if side == Side::Left { left(d) } else { mul(left(d), -1.0) };
    let clear = LABEL_GAP + half_line(a) - LINE / 2.0;
    // As in TikZ, the nearest edge of the label faces a level or upright
    // arrow, and the nearest corner a slanted one.
    let pick = |v: f64| if v.abs() < 0.05 { 0.0 } else { v.signum() };
    let (px, py) = (pick(n.0), pick(n.1));
    (add(p, (px * (s.w / 2.0 + clear), py * ((s.up + s.down) / 2.0 + clear))), -px as i8)
}

/// Middles of labels that touch another arrow or label.
fn meetings(cd: &Cd, plan: &Plan) -> Vec<(V, (usize, usize))> {
    const STEPS: u32 = 24;
    let lines: Vec<Vec<V>> = plan.curves.iter().map(|c| (0..=STEPS).map(|i| c.at(f64::from(i) / f64::from(STEPS))).collect()).collect();
    let mut out = vec![];
    for i in (0..cd.arrows.len()).filter(|&i| !cd.arrows[i].phantom) {
        for (j, b) in plan.boxes[i].iter().enumerate() {
            let m = 0.06;
            let b = Rect { x0: b.x0 - m, x1: b.x1 + m, y0: b.y0 - m, y1: b.y1 + m };
            let line = |k: usize| k != i && !cd.arrows[k].phantom && lines[k].windows(2).any(|w| b.meets(w[0], w[1]));
            let label = |k: usize| k != i && !cd.arrows[k].phantom && plan.boxes[k].iter().any(|o| o.x0 < b.x1 && o.x1 > b.x0 && o.y0 < b.y1 && o.y1 > b.y0);
            if (0..cd.arrows.len()).any(|k| line(k) || label(k)) {
                out.push((plan.labels[i][j].0, (i, j)));
            }
        }
    }
    out
}

/// Widen gaps so that labels fit their arrows and do not meet what is next
/// to them.
fn grow(cd: &Cd, labels: &[Vec<Size>], cell: &dyn Fn(usize, usize) -> Size, dx: &mut [f64], dy: &mut [f64]) {
    let (nr, nc) = (cd.rows.len(), cd.rows.first().map_or(0, Vec::len));
    let spread = |d: &mut [f64], need: f64| {
        let more = need - d.iter().sum::<f64>();
        if more > 0.0 {
            let k = more / d.len() as f64;
            d.iter_mut().for_each(|x| *x += k);
        }
    };
    // Reach of level arrows and labels above and below each row, and of
    // upright ones left and right of each column, row by row.
    let mut above = vec![0.0f64; nr];
    let mut below = vec![0.0f64; nr];
    let mut lefts = vec![vec![0.0f64; nc]; nr];
    let mut rights = vec![vec![0.0f64; nc]; nr];
    for (a, ls) in cd.arrows.iter().zip(labels) {
        let ((r0, c0), (r1, c1)) = (a.from, a.to);
        if let Some(side) = a.loop_side {
            let l = ls.iter().map(|s| match side { LoopSide::Above | LoopSide::Below => s.up + s.down, _ => s.w }).fold(0.0, f64::max);
            let (s, reach) = (cell(r0, c0), LOOP_H + l + LABEL_GAP);
            match side {
                LoopSide::Above => above[r0] = above[r0].max(s.up - AXIS + CELL_Y + reach),
                LoopSide::Below => below[r0] = below[r0].max(s.down + AXIS + CELL_Y + reach),
                LoopSide::Left if c0 > 0 => dx[c0 - 1] = dx[c0 - 1].max(s.w / 2.0 + CELL_X + reach + cell(r0, c0 - 1).w / 2.0 + CELL_X),
                LoopSide::Right if c0 + 1 < nc => dx[c0] = dx[c0].max(s.w / 2.0 + CELL_X + reach + cell(r0, c0 + 1).w / 2.0 + CELL_X),
                _ => {}
            }
            continue;
        }
        let level = r0 == r1;
        if !level && c0 != c1 {
            continue;
        }
        // Along the arrow: a label is no longer than the shaft.
        let (s0, s1) = (cell(r0, c0), cell(r1, c1));
        let (lo, hi) = if level { (c0.min(c1), c0.max(c1)) } else { (r0.min(r1), r0.max(r1)) };
        let ends = if level {
            (s0.w + s1.w) / 2.0 + 2.0 * CELL_X
        } else {
            let (top, bottom) = if r0 < r1 { (s0, s1) } else { (s1, s0) };
            top.down + AXIS + bottom.up - AXIS + 2.0 * CELL_Y
        };
        for (l, s) in a.labels.iter().zip(ls) {
            if matches!(l.body, LabelBody::Corner(..)) {
                continue;
            }
            let along = if level { s.w } else { s.up + s.down };
            let room = match l.side {
                Side::Over if a.phantom => 0.2,
                // Enough shaft on both sides to read as an arrow.
                Side::Over => 1.5,
                _ => 0.15,
            };
            let off = (2.0 * l.pos.min(1.0 - l.pos)).clamp(0.5, 1.0);
            let need = ends + along / off + room;
            spread(if level { &mut dx[lo..hi] } else { &mut dy[lo..hi] }, need);
        }
        // Across the arrow.
        let total: f64 = if level { dx[lo..hi].iter().sum() } else { dy[lo..hi].iter().sum() };
        let rise = bulge(a, total - ends);
        let (mut on_left, mut on_right) = (half_line(a), half_line(a));
        if a.bend > 0.0 {
            on_left += rise;
        } else {
            on_right += rise;
        }
        on_left += a.shift * SHIFT;
        on_right -= a.shift * SHIFT;
        let (bl, br) = (on_left, on_right);
        for (l, s) in a.labels.iter().zip(ls) {
            let across = if level { s.up + s.down } else { s.w };
            match l.side {
                Side::Left => on_left = on_left.max(bl + LABEL_GAP + across),
                Side::Right => on_right = on_right.max(br + LABEL_GAP + across),
                Side::Over => {
                    on_left = on_left.max(bl + across / 2.0);
                    on_right = on_right.max(br + across / 2.0);
                }
            }
        }
        if level {
            // Travelling right, the left side is up.
            let (u, d) = if c1 > c0 { (on_left, on_right) } else { (on_right, on_left) };
            above[r0] = above[r0].max(u);
            below[r0] = below[r0].max(d);
        } else {
            let (l, r) = if r1 < r0 { (on_left, on_right) } else { (on_right, on_left) };
            for row in lefts.iter_mut().take(hi).skip(lo) {
                row[c0] = row[c0].max(l);
            }
            for row in rights.iter_mut().take(hi).skip(lo) {
                row[c0] = row[c0].max(r);
            }
        }
    }
    let clear = 0.3;
    for r in 1..nr {
        dy[r - 1] = dy[r - 1].max(below[r - 1] + above[r] + clear);
    }
    for row in 0..nr {
        // Neighbors in this band are the columns with upright arrows.
        let cols: Vec<usize> = (0..nc).filter(|&c| lefts[row][c] > 0.0 || rights[row][c] > 0.0).collect();
        for w in cols.windows(2) {
            spread(&mut dx[w[0]..w[1]], rights[row][w[0]] + lefts[row][w[1]] + clear);
        }
    }
}

/// The path of an arrow, from the edge of one cell to the edge of the other.
fn route(a: &Arrow, center: &dyn Fn((usize, usize)) -> V, around: &dyn Fn((usize, usize)) -> Rect) -> Curve {
    let (p, q) = (center(a.from), center(a.to));
    let (bp, bq) = (around(a.from), around(a.to));
    if let Some(side) = a.loop_side {
        let out = match side {
            LoopSide::Above => (0.0, -1.0),
            LoopSide::Below => (0.0, 1.0),
            LoopSide::Left => (-1.0, 0.0),
            LoopSide::Right => (1.0, 0.0),
        };
        // Leave and return 0.5em apart, clockwise, with the label outside.
        let mid = bp.exit(p, out);
        let n = mul(left(out), 0.22);
        let (s, e) = (add(mid, n), sub(mid, n));
        let reach = LOOP_H / 0.75;
        let c1 = add(s, add(mul(out, reach), mul(n, 2.4)));
        let c2 = add(e, sub(mul(out, reach), mul(n, 2.4)));
        return Curve { p: [s, c1, c2, e], straight: false };
    }
    let d = unit(sub(q, p));
    let aside = mul(left(d), a.shift * SHIFT);
    if a.bend == 0.0 {
        let (mut s, mut e) = (bp.exit(p, d), bq.exit(q, mul(d, -1.0)));
        // Cells with no room between them still get a short arrow that
        // points the right way.
        if dot(sub(e, s), d) < 0.3 {
            let m = mul(add(s, e), 0.5);
            (s, e) = (sub(m, mul(d, 0.15)), add(m, mul(d, 0.15)));
        }
        return Curve::line(s, e).moved(aside);
    }
    let (out, back) = (turn(d, a.bend), turn(mul(d, -1.0), -a.bend));
    let (s, e) = (bp.exit(p, out), bq.exit(q, back));
    let k = BEND * len(sub(e, s));
    Curve { p: [s, add(s, mul(out, k)), add(e, mul(back, k)), e], straight: false }.moved(aside)
}

/// A tip outline from the math font. The tip is at the origin and points
/// along +x; y is across.
fn tip_shape(t: Tip, double: bool) -> Vec<Vec<Seg>> {
    let poly = |pts: &[V]| {
        let mut v: Vec<Seg> = pts.iter().enumerate().map(|(i, p)| if i == 0 { Seg::M(p.0, p.1) } else { Seg::L(p.0, p.1) }).collect();
        v.push(Seg::Z);
        v
    };
    let head = |x: f64| poly(&[(x, 0.0), (x - 0.209, 0.155), (x - 0.209, 0.121), (x - 0.119, 0.029), (x - 0.119, -0.029), (x - 0.209, -0.121), (x - 0.209, -0.155)]);
    match t {
        Tip::None => vec![],
        Tip::Arrow if double => vec![poly(&[
            (0.0, 0.0), (-0.317, 0.279), (-0.317, 0.218), (-0.234, 0.123), (-0.182, 0.065), (-0.122, 0.0),
            (-0.182, -0.065), (-0.234, -0.123), (-0.317, -0.218), (-0.317, -0.279),
        ])],
        Tip::Arrow => vec![head(0.0)],
        Tip::Two => vec![head(0.0), head(-0.259)],
        // The rest sit at the start, with the arrow leaving along -x.
        Tip::Tail => vec![poly(&[(0.0, 0.155), (-0.17, 0.029), (-0.17, -0.029), (0.0, -0.155), (0.0, -0.121), (-0.09, -0.029), (-0.09, 0.029), (0.0, 0.121)])],
        Tip::Bar => {
            let h = if double { 0.21 } else { 0.155 };
            vec![poly(&[(0.0, h), (-0.05, h), (-0.05, -h), (0.0, -h)])]
        }
        Tip::Hook { swap } => {
            // The left of the arrow, where the hook of ↪ sits, is at +y here.
            let k = if swap { -1.0 } else { 1.0 };
            let c = |a: V, b: V, e: V| Seg::C(-a.0, k * a.1, -b.0, k * b.1, -e.0, k * e.1);
            vec![vec![
                Seg::M(0.0, k * 0.092),
                c((0.0, 0.023), (0.053, -0.029), (0.142, -0.029)),
                Seg::L(-0.142, k * 0.029),
                c((0.085, 0.029), (0.058, 0.065), (0.058, 0.102)),
                c((0.058, 0.139), (0.085, 0.175), (0.142, 0.175)),
                Seg::L(-0.142, k * 0.213),
                c((0.053, 0.213), (0.0, 0.161), (0.0, 0.092)),
                Seg::Z,
            ]]
        }
    }
}

/// How much of the shaft a tip replaces, with a little overlap.
fn trim(t: Tip, double: bool) -> f64 {
    match t {
        Tip::None => 0.0,
        Tip::Arrow if double => 0.19,
        Tip::Arrow | Tip::Two => 0.1,
        Tip::Tail => 0.12,
        Tip::Bar => 0.02,
        Tip::Hook { .. } => 0.13,
    }
}

fn tip(t: Tip, double: bool, at: V, d: V, arrow: usize, out: &mut Vec<Mark>) {
    let n = left(d);
    // +y in a tip outline is to the right of the direction it points.
    let f = |x: f64, y: f64| add(at, add(mul(d, x), mul(n, -y)));
    for shape in tip_shape(t, double) {
        let segs = shape
            .into_iter()
            .map(|g| match g {
                Seg::M(x, y) => Seg::M(f(x, y).0, f(x, y).1),
                Seg::L(x, y) => Seg::L(f(x, y).0, f(x, y).1),
                Seg::C(a, b, c, e, x, y) => Seg::C(f(a, b).0, f(a, b).1, f(c, e).0, f(c, e).1, f(x, y).0, f(x, y).1),
                Seg::Z => Seg::Z,
            })
            .collect();
        out.push(Mark { segs, stroke: None, dash: None, dotted: false, arrow });
    }
}

fn stroke(a: &Arrow, curve: &Curve, arrow: usize, holes: &[Rect], over: &[(&Curve, bool)], out: &mut Vec<Mark>) {
    let total = curve.length(0.0, 1.0);
    let t0 = curve.param(trim(a.start, a.double));
    let t1 = curve.param(total - trim(a.end, a.double));
    let ends = [curve.at(0.0), curve.at(1.0)];
    let mut lines: Vec<(V, V)> = vec![];
    for (c, shared) in over {
        let pts: Vec<V> = (0..=40).map(|i| c.at(f64::from(i) / 40.0)).collect();
        let far = |p: V| !shared || ends.iter().all(|e| len(sub(p, *e)) > 0.6);
        lines.extend(pts.windows(2).filter(|w| far(w[0]) && far(w[1])).map(|w| (w[0], w[1])));
    }
    let hidden = |t: f64| {
        let p = curve.at(t);
        holes.iter().any(|r| r.holds(p)) || lines.iter().any(|w| near(p, w.0, w.1, CROSS))
    };
    // Visible stretches, with each edge found by halving.
    let n = if holes.is_empty() && over.is_empty() { 1 } else { 160 };
    let at = |i: usize| t0 + (t1 - t0) * i as f64 / n as f64;
    let edge = |mut a: f64, mut b: f64| {
        let ha = hidden(a);
        for _ in 0..16 {
            let m = (a + b) / 2.0;
            if hidden(m) == ha {
                a = m;
            } else {
                b = m;
            }
        }
        a
    };
    let mut parts = vec![];
    let mut start = (n == 1 || !hidden(t0)).then_some(t0);
    for i in 1..=n {
        let (p, t) = (at(i - 1), at(i));
        match (start, n > 1 && hidden(t)) {
            (Some(s), true) => {
                parts.push((s, edge(p, t)));
                start = None;
            }
            (None, false) => start = Some(edge(p, t)),
            _ => {}
        }
    }
    parts.extend(start.map(|s| (s, t1)));
    for (s, e) in parts {
        let l = curve.length(s, e);
        if l < 0.02 {
            continue;
        }
        // Whole dashes, so a line starts and ends with ink.
        let dash = match a.dash {
            Dash::Solid => None,
            Dash::Dashed => Some((0.3, 0.17)),
            Dash::Dotted => Some((LINE, 0.12)),
        }
        .map(|(on, off)| {
            let k = ((l - on) / (on + off)).round().max(1.0);
            (on, ((l - on) / k - on).max(0.02))
        });
        for off in if a.double { vec![DOUBLE, -DOUBLE] } else { vec![0.0] } {
            out.push(Mark { segs: curve.part(s, e, off), stroke: Some(LINE), dash, dotted: a.dash == Dash::Dotted, arrow });
        }
    }
    // A tip on a bent arrow points along its last stretch.
    let reach = curve.param(0.15);
    tip(a.start, a.double, curve.at(0.0), unit(sub(curve.at(0.0), curve.at(reach))), arrow, out);
    let reach = curve.param(total - 0.15);
    tip(a.end, a.double, curve.at(1.0), unit(sub(curve.at(1.0), curve.at(reach))), arrow, out);
}

fn near(p: V, a: V, b: V, d: f64) -> bool {
    let ab = sub(b, a);
    let l2 = ab.0 * ab.0 + ab.1 * ab.1;
    let ap = sub(p, a);
    let t = if l2 > 0.0 { ((ap.0 * ab.0 + ap.1 * ab.1) / l2).clamp(0.0, 1.0) } else { 0.0 };
    len(sub(p, add(a, mul(ab, t)))) < d
}

/// Move everything so the drawing starts at the origin, and set its size.
fn settle(d: &mut Drawing) {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut see = |x: f64, y: f64| {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    };
    for t in &d.texts {
        see(t.x - t.size.w / 2.0, t.y - t.size.up);
        see(t.x + t.size.w / 2.0, t.y + t.size.down);
    }
    for m in &d.marks {
        let sw = m.stroke.unwrap_or(0.0) / 2.0;
        let mut last = (0.0, 0.0);
        for g in &m.segs {
            match *g {
                Seg::M(x, y) | Seg::L(x, y) => {
                    see(x - sw, y - sw);
                    see(x + sw, y + sw);
                    last = (x, y);
                }
                Seg::C(a, b, c, e, x, y) => {
                    let k = Curve { p: [last, (a, b), (c, e), (x, y)], straight: false };
                    for i in 0..=24 {
                        let p = k.at(f64::from(i) / 24.0);
                        see(p.0 - sw, p.1 - sw);
                        see(p.0 + sw, p.1 + sw);
                    }
                    last = (x, y);
                }
                Seg::Z => {}
            }
        }
    }
    if x1 < x0 {
        return;
    }
    let pad = 0.05;
    let (mx, my) = (pad - x0, pad - y0);
    d.w = x1 - x0 + 2.0 * pad;
    d.h = y1 - y0 + 2.0 * pad;
    for t in &mut d.texts {
        t.x += mx;
        t.y += my;
    }
    for m in &mut d.marks {
        for g in &mut m.segs {
            *g = match *g {
                Seg::M(x, y) => Seg::M(x + mx, y + my),
                Seg::L(x, y) => Seg::L(x + mx, y + my),
                Seg::C(a, b, c, e, x, y) => Seg::C(a + mx, b + my, c + mx, e + my, x + mx, y + my),
                Seg::Z => Seg::Z,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::parse;

    const CELL: Size = Size { w: 0.7, up: 0.68, down: 0.0 };

    fn drawing(body: &str, label: Size, check: impl Fn(&Drawing)) {
        let m = parse(&format!("\\begin{{tikzcd}}{body}\\end{{tikzcd}}")).unwrap();
        let cd = m.diagram().unwrap();
        let cells = cd.rows.len() * cd.rows[0].len();
        let n = cd.arrows.iter().map(|a| a.labels.len()).sum::<usize>();
        let mut sizes = vec![CELL; cells];
        sizes.extend(vec![label; n]);
        check(&draw(cd, &sizes));
    }
    fn ends(m: &Mark) -> (V, V) {
        let p = |g: &Seg| match *g {
            Seg::M(x, y) | Seg::L(x, y) | Seg::C(_, _, _, _, x, y) => (x, y),
            Seg::Z => unreachable!(),
        };
        (p(&m.segs[0]), p(m.segs.last().unwrap()))
    }

    #[test]
    fn arrows_stop_short_of_the_cells() {
        drawing(r#"A \arrow[r, "f"] & B"#, Size { w: 0.4, up: 0.5, down: 0.1 }, |d| {
            let (a, b) = (&d.texts[0], &d.texts[1]);
            let (s, e) = ends(&d.marks[0]);
            assert!((s.0 - (a.x + 0.35 + CELL_X)).abs() < 1e-6);
            assert!(e.0 < b.x - 0.35 - CELL_X);
            assert!((s.1 - (a.y - AXIS)).abs() < 1e-6, "on the axis");
            let f = &d.texts[2];
            assert!(f.y + f.size.down < s.1 - LINE, "the label clears the shaft");
        });
    }

    #[test]
    fn a_long_label_pushes_the_grid_apart() {
        drawing(r#"A \arrow[r, "f"] & B"#, Size { w: 6.0, up: 0.5, down: 0.1 }, |d| {
            let (s, e) = ends(&d.marks[0]);
            assert!(e.0 - s.0 + 0.1 >= 6.0);
        });
        drawing(r#"A \arrow[d, "f"] & B \arrow[d, "g"'] \\ C & D"#, Size { w: 3.0, up: 0.5, down: 0.1 }, |d| {
            let (f, g) = (&d.texts[4], &d.texts[5]);
            assert!(f.x + 1.5 < g.x - 1.5, "labels between two upright arrows do not meet");
        });
    }

    #[test]
    fn a_slanted_arrow_does_not_run_through_a_label() {
        let body = r#"A \arrow[dr, "\delta" description] & B \arrow[d, "b"'] \\ C & D"#;
        let m = parse(&format!("\\begin{{tikzcd}}{body}\\end{{tikzcd}}")).unwrap();
        let cd = m.diagram().unwrap();
        let labels = [Size { w: 0.4, up: 0.5, down: 0.0 }, Size { w: 1.3, up: 0.5, down: 0.2 }].map(|s| vec![s]);
        let cell = |_: usize, _: usize| CELL;
        assert!(!meetings(cd, &arrange(cd, &labels, &cell, &[4.0], &[3.2])).is_empty(), "they meet at the usual distance");
        let mut sizes = vec![CELL; 4];
        sizes.extend(labels.iter().flatten());
        let d = draw(cd, &sizes);
        let (delta, b) = (&d.texts[4], &d.texts[5]);
        assert!(delta.x + 0.2 < b.x - 0.65 || delta.y < b.y - 0.5 || b.y + 0.2 < delta.y - 0.5);
    }

    #[test]
    fn a_label_on_the_arrow_and_a_crossing_cut_it() {
        drawing(r#"A \arrow[r, "f" description] & B"#, Size { w: 0.4, up: 0.5, down: 0.1 }, |d| {
            let shafts: Vec<_> = d.marks.iter().filter(|m| m.stroke.is_some()).collect();
            assert_eq!(shafts.len(), 2);
            let f = &d.texts[2];
            assert!(ends(shafts[0]).1 .0 < f.x - 0.2 && ends(shafts[1]).0 .0 > f.x + 0.2);
        });
        drawing(r#"A \arrow[dr] & B \arrow[dl, crossing over] \\ C & D"#, CELL, |d| {
            assert_eq!(d.marks.iter().filter(|m| m.stroke.is_some() && m.arrow == 0).count(), 2);
            assert_eq!(d.marks.iter().filter(|m| m.stroke.is_some() && m.arrow == 1).count(), 1);
        });
    }

    #[test]
    fn parallel_arrows_and_bends_keep_their_sides() {
        drawing(r#"A \arrow[r, shift left, "f"] \arrow[r, shift right, "g"'] & B"#, Size { w: 0.4, up: 0.5, down: 0.1 }, |d| {
            let shafts: Vec<_> = d.marks.iter().filter(|m| m.stroke.is_some()).collect();
            let (up, down) = (ends(shafts[0]).0 .1, ends(shafts[1]).0 .1);
            assert!((down - up - 2.0 * SHIFT).abs() < 1e-6);
            assert!(d.texts[2].y < up && d.texts[3].y > down);
        });
        drawing(r#"A \arrow[r, bend left] & B \arrow[l, bend left]"#, CELL, |d| {
            let mid = |m: &Mark| match m.segs[1] {
                Seg::C(_, b, _, e, _, _) => (b + e) / 2.0,
                _ => panic!(),
            };
            let shafts: Vec<_> = d.marks.iter().filter(|m| m.stroke.is_some()).collect();
            assert!(mid(shafts[0]) < d.texts[0].y - AXIS && mid(shafts[1]) > d.texts[0].y - AXIS);
        });
    }

    #[test]
    fn nothing_is_drawn_outside_the_canvas_or_at_nan() {
        let body = r#"A \arrow[loop, "e"] \arrow[r, hook', bend left=90, "f"] \arrow[dr, two heads, tail, dotted] & \\ B \arrow[u, mapsto, Rightarrow] \arrow[loop left] & C \arrow[l, equal, dashed, shift left=20]"#;
        drawing(body, Size { w: 1.0, up: 0.5, down: 0.1 }, |d| {
            let inside = |(x, y): V| assert!(x >= 0.0 && y >= 0.0 && x <= d.w && y <= d.h, "{x} {y}");
            for m in &d.marks {
                for k in pieces(&m.segs) {
                    assert!(k.p.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
                    (0..=32).for_each(|i| inside(k.at(f64::from(i) / 32.0)));
                }
            }
            for t in &d.texts {
                inside((t.x - t.size.w / 2.0, t.y - t.size.up));
                inside((t.x + t.size.w / 2.0, t.y + t.size.down));
            }
        });
    }

    /// Each stretch of a path as a curve.
    fn pieces(segs: &[Seg]) -> Vec<Curve> {
        let (mut last, mut v) = ((0.0, 0.0), vec![]);
        for g in segs {
            match *g {
                Seg::M(x, y) => last = (x, y),
                Seg::L(x, y) => {
                    v.push(Curve::line(last, (x, y)));
                    last = (x, y);
                }
                Seg::C(a, b, c, e, x, y) => {
                    v.push(Curve { p: [last, (a, b), (c, e), (x, y)], straight: false });
                    last = (x, y);
                }
                Seg::Z => {}
            }
        }
        v
    }

    #[test]
    fn a_bent_double_line_keeps_its_two_lines_apart() {
        drawing(r#"A \arrow[r, equal, bend left=90] & B"#, CELL, |d| {
            let lines: Vec<Vec<V>> = d.marks.iter().filter(|m| m.stroke.is_some()).map(|m| pieces(&m.segs).iter().flat_map(|k| (0..8).map(|i| k.at(f64::from(i) / 8.0)).collect::<Vec<_>>()).collect()).collect();
            assert_eq!(lines.len(), 2);
            for p in &lines[0] {
                let gap = lines[1].iter().map(|q| len(sub(*p, *q))).fold(f64::MAX, f64::min);
                assert!((gap - 2.0 * DOUBLE).abs() < 0.03, "{gap}");
            }
        });
    }

    #[test]
    fn cells_with_no_room_still_get_an_arrow_the_right_way() {
        drawing(r#"[column sep=0em] A & B \lar"#, CELL, |d| {
            let tip = d.marks.iter().find(|m| m.stroke.is_none()).unwrap();
            let Seg::M(x, _) = tip.segs[0] else { panic!() };
            let shaft = d.marks.iter().find(|m| m.stroke.is_some()).unwrap();
            let Seg::M(x0, _) = shaft.segs[0] else { panic!() };
            assert!(x < x0, "the head is at the left: {x} {x0}");
        });
    }

    #[test]
    fn crossing_over_cuts_an_arrow_from_the_same_object() {
        drawing("[row sep=3em] & C & \\\\ A \\arrow[rr, bend left=60] \\arrow[ur, crossing over] & & B", CELL, |d| {
            let first = d.marks.iter().filter(|m| m.arrow == 0 && m.stroke.is_some()).count();
            assert_eq!(first, 2, "the bent arrow is cut in two");
        });
    }
}
