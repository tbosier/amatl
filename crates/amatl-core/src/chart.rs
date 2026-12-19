//! Declarative charts of supplied data. Nothing here computes a statistic: the
//! compiler maps numbers to marks and refuses input it cannot show honestly.

use crate::data::{number, Grid};
use crate::fonts::{width, wrap, Font};
use crate::scene::{Anchor, Item, Paint, Scene, Seg, Shape};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartType {
    Line,
    Scatter,
    Bar,
    /// Point estimates, with an interval when low and high are given.
    Dot,
    /// Supplied bin labels and counts.
    Histogram,
    Heatmap,
}

impl ChartType {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "line" => Self::Line,
            "scatter" => Self::Scatter,
            "bar" => Self::Bar,
            "dot" => Self::Dot,
            "histogram" => Self::Histogram,
            "heatmap" => Self::Heatmap,
            _ => return None,
        })
    }
    pub fn word(self) -> &'static str {
        match self {
            Self::Line => "Line chart",
            Self::Scatter => "Scatter plot",
            Self::Bar => "Bar chart",
            Self::Dot => "Dot plot",
            Self::Histogram => "Histogram",
            Self::Heatmap => "Heatmap",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChartSpec {
    pub ty: ChartType,
    pub x: String,
    pub y: Vec<String>,
    pub series: Option<String>,
    pub low: Option<String>,
    pub high: Option<String>,
    pub title: String,
    pub x_label: String,
    pub y_label: String,
    pub x_min: Option<f64>,
    pub x_max: Option<f64>,
    pub y_min: Option<f64>,
    pub y_max: Option<f64>,
    pub highlight: Vec<String>,
    pub horizontal: bool,
    pub stack: bool,
    pub hline: Vec<(f64, String)>,
    pub vline: Vec<(String, String)>,
    pub unit: String,
    /// Value labels on bars: `Some` when the author said, `None` to let
    /// the chart decide (labels when there are few bars to label).
    pub values: Option<bool>,
    /// Height as a fraction of width.
    pub aspect: f64,
    pub alt: String,
    /// Columns that name the frame or the point, never plotted by default.
    pub aside: Vec<String>,
}

impl ChartSpec {
    pub fn new(ty: ChartType) -> Self {
        ChartSpec {
            ty,
            x: String::new(),
            y: vec![],
            series: None,
            low: None,
            high: None,
            title: String::new(),
            x_label: String::new(),
            y_label: String::new(),
            x_min: None,
            x_max: None,
            y_min: None,
            y_max: None,
            highlight: vec![],
            horizontal: false,
            stack: false,
            hline: vec![],
            vline: vec![],
            unit: String::new(),
            values: None,
            aspect: 0.56,
            alt: String::new(),
            aside: vec![],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
    pub lo: f64,
    pub hi: f64,
    /// Identity across animation frames, within the series.
    pub id: usize,
}

#[derive(Debug, Clone)]
pub struct Series {
    pub name: String,
    /// Aligned with categories for categorical charts. None is a gap.
    pub pts: Vec<Option<Pt>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XKind {
    Category,
    Number,
    /// Days since 1970.
    Date,
}

#[derive(Debug, Clone)]
pub struct Chart {
    pub spec: ChartSpec,
    pub kind: XKind,
    pub cats: Vec<String>,
    pub series: Vec<Series>,
    /// The plotted columns, as written in the data.
    pub grid: Grid,
    /// The series of every frame when the chart is one frame of an
    /// animation; empty otherwise. Scales and the legend are computed from
    /// all of them, so they hold still.
    pub frames: std::sync::Arc<Vec<Vec<Series>>>,
    /// Point ids are unique in each frame, so a point keeps its identity
    /// when it changes series.
    pub roams: bool,
}

pub const MAX_SERIES: usize = 5;
const MAX_POINTS: usize = 20_000;
/// Each series has a place for every category, filled or not.
const MAX_SLOTS: usize = 1_000_000;

/// Days since 1970 for YYYY-MM or YYYY-MM-DD.
pub fn date(s: &str) -> Option<f64> {
    let p: Vec<&str> = s.split('-').collect();
    if !(2..=3).contains(&p.len()) || p[0].len() != 4 {
        return None;
    }
    let y: i64 = p[0].parse().ok()?;
    let m: i64 = p[1].parse().ok()?;
    let d: i64 = p.get(2).map_or(Ok(1), |d| d.parse()).ok()?;
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=12).contains(&m) || d < 1 || d > days[(m - 1) as usize] {
        return None;
    }
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146097 + doe - 719468) as f64)
}

fn civil(days: f64) -> (i64, i64, i64) {
    let z = days as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Check the data against the spec. Errors are sentences for the author.
/// The largest value a chart draws. The distance between two values must
/// fit in a float, so the axis can be measured.
pub const MAX_VALUE: f64 = 1e300;

/// The first value too large to draw: the option or the column and row that
/// holds it, and its text. Columns not named are checked too when y is not.
pub fn too_large(spec: &ChartSpec, grid: &Grid) -> Option<(String, String)> {
    let big = |v: f64| v.abs() > MAX_VALUE;
    for (k, v) in [("x-min", spec.x_min), ("x-max", spec.x_max), ("y-min", spec.y_min), ("y-max", spec.y_max)] {
        if v.is_some_and(big) {
            return Some((k.into(), fmt(v.unwrap())));
        }
    }
    if let Some((v, _)) = spec.hline.iter().find(|(v, _)| big(*v)) {
        return Some(("hline".into(), fmt(*v)));
    }
    // Exactly the columns the chart measures, once x and y are known. An x
    // of categories is not measured, and a column left out is not drawn.
    let mut spec = spec.clone();
    if defaults(&mut spec, grid).is_err() {
        return None;
    }
    let x = grid.cols.iter().position(|c| *c == spec.x);
    let numeric_x = x.is_some_and(|i| {
        matches!(spec.ty, ChartType::Scatter | ChartType::Line) && grid.rows.iter().all(|r| r.get(i).is_some_and(|v| number(v).is_some()))
    });
    let measured: std::collections::HashSet<&str> =
        spec.y.iter().chain(&spec.low).chain(&spec.high).map(String::as_str).chain(numeric_x.then_some(spec.x.as_str())).collect();
    for (i, c) in grid.cols.iter().enumerate() {
        if !measured.contains(c.as_str()) {
            continue;
        }
        for (r, row) in grid.rows.iter().enumerate() {
            if row.get(i).and_then(|v| number(v)).is_some_and(big) {
                return Some((format!("row {} of `{c}`", r + 1), row[i].clone()));
            }
        }
    }
    None
}

/// Fill in x and y when the author left them out: x is the first column,
/// and y the columns after it.
fn defaults(spec: &mut ChartSpec, grid: &Grid) -> Result<(), String> {
    if spec.x.is_empty() {
        spec.x = grid.cols.iter().find(|c| !spec.aside.contains(c)).ok_or("no column is left for the x axis; set x=column")?.clone();
    }
    if spec.y.is_empty() {
        // Only the columns after x, as documented: a column before it (often an
        // identifier) is never published unless y names it.
        let skip = [Some(&spec.x), spec.series.as_ref(), spec.low.as_ref(), spec.high.as_ref()];
        let after = grid.cols.iter().position(|c| *c == spec.x).map_or(0, |i| i + 1);
        spec.y = grid.cols[after..].iter().filter(|c| !skip.contains(&Some(c)) && !spec.aside.contains(c)).cloned().collect();
        if spec.series.is_some() || spec.low.is_some() || matches!(spec.ty, ChartType::Heatmap | ChartType::Histogram) {
            spec.y.truncate(1);
        }
    }
    if spec.y.is_empty() {
        return Err(format!("no column after `{}` to plot; set y=column (a column before x is plotted only when y names it)", spec.x));
    }
    Ok(())
}

pub fn build(spec: ChartSpec, grid: Grid) -> Result<Chart, String> {
    let rows: Vec<usize> = (0..grid.rows.len()).collect();
    let mut c = assemble(spec, &grid, &rows)?;
    for s in &mut c.series {
        s.pts.iter_mut().enumerate().for_each(|(k, p)| p.iter_mut().for_each(|p| p.id = k));
    }
    // The outputs print this grid as a data table, so only the plotted columns
    // stay: a column the chart leaves out may be one nobody meant to publish.
    // Animated charts keep theirs the same way, in frames.rs.
    let used: std::collections::HashSet<&String> = std::iter::once(&c.spec.x).chain(&c.spec.y).chain([&c.spec.series, &c.spec.low, &c.spec.high].into_iter().flatten()).collect();
    c.grid = grid.keep(|col| used.contains(col));
    Ok(c)
}

/// Chart some rows of a grid. The axis kind, the categories and the series
/// come from every row, so charts of different rows agree on them. Each
/// point's `id` is its row; `grid` is left for the caller to fill.
pub(crate) fn assemble(mut spec: ChartSpec, grid: &Grid, rows: &[usize]) -> Result<Chart, String> {
    // One lookup table, so that a very wide file costs time in proportion
    // to its size.
    let index: std::collections::HashMap<&str, usize> = grid.cols.iter().enumerate().map(|(i, c)| (c.as_str(), i)).collect();
    let col = |name: &str| -> Result<usize, String> {
        index.get(name).copied().ok_or_else(|| {
            let hint = match crate::diag::suggest(name, grid.cols.iter().map(String::as_str)) {
                Some(n) => format!("; did you mean `{n}`?"),
                None => format!("; the columns are {}", grid.cols.join(", ")),
            };
            format!("the data has no column `{name}`{hint}")
        })
    };
    grid.check_names()?;
    if grid.rows.is_empty() {
        return Err("the data has no rows".into());
    }
    if grid.rows.len() > MAX_POINTS {
        return Err(format!(
            "the data has {} rows and a chart shows at most {MAX_POINTS}; aggregate it before publishing",
            grid.rows.len()
        ));
    }
    defaults(&mut spec, grid)?;
    let mut named = std::collections::HashSet::new();
    if let Some(y) = spec.y.iter().find(|y| !named.insert(y.as_str())) {
        return Err(format!("y names the column `{y}` twice"));
    }
    // Too many series is known before any column is read.
    if spec.series.is_none() && spec.y.len() > MAX_SERIES && spec.ty != ChartType::Heatmap && spec.highlight.is_empty() {
        return Err(format!(
            "{} series is more than a reader can tell apart; keep {MAX_SERIES}, or name one with highlight=",
            spec.y.len()
        ));
    }
    if spec.low.is_some() != spec.high.is_some() {
        return Err("low and high come together: set both columns".into());
    }
    let xi = col(&spec.x)?;
    let num = |row: usize, c: usize| -> Result<Option<f64>, String> {
        let cell = &grid.rows[row][c];
        if cell.is_empty() || cell == "NA" {
            return Ok(None);
        }
        number(cell)
            .map(Some)
            .ok_or_else(|| format!("row {} of `{}` is \"{cell}\", which is not a number", row + 1, grid.cols[c]))
    };
    let xs: Vec<&str> = grid.rows.iter().map(|r| r[xi].as_str()).collect();
    let all_num = xs.iter().all(|s| number(s).is_some());
    let all_date = xs.iter().all(|s| date(s).is_some());
    let kind = match spec.ty {
        ChartType::Bar | ChartType::Histogram | ChartType::Heatmap | ChartType::Dot => XKind::Category,
        ChartType::Scatter => {
            if let Some(bad) = xs.iter().position(|s| number(s).is_none()) {
                return Err(format!("row {} of `{}` is \"{}\", which is not a number", bad + 1, spec.x, xs[bad]));
            }
            XKind::Number
        }
        ChartType::Line if all_date => XKind::Date,
        // One bad date among good ones would turn a time axis into evenly
        // spaced labels without a word, so it is an error instead.
        ChartType::Line if xs.iter().any(|s| date(s).is_some()) => {
            let bad = xs.iter().position(|s| date(s).is_none()).unwrap_or(0);
            return Err(format!("row {} of `{}` is \"{}\", which is not a date (the other rows are dates, written YYYY-MM-DD or YYYY-MM)", bad + 1, spec.x, xs[bad]));
        }
        ChartType::Line if all_num => XKind::Number,
        ChartType::Line => XKind::Category,
    };
    let mut seen = std::collections::HashSet::new();
    let cats: Vec<String> = xs.iter().filter(|s| seen.insert(**s)).map(|s| s.to_string()).collect();
    if kind == XKind::Category && cats.len() > 400 {
        return Err("more than 400 categories on the x axis".into());
    }
    let xval = |row: usize| -> f64 {
        match kind {
            XKind::Category => cats.iter().position(|c| c == xs[row]).unwrap() as f64,
            XKind::Number => number(xs[row]).unwrap(),
            XKind::Date => date(xs[row]).unwrap(),
        }
    };
    let lo = spec.low.as_deref().map(col).transpose()?;
    let hi = spec.high.as_deref().map(col).transpose()?;
    let pt = |row: usize, c: usize| -> Result<Option<Pt>, String> {
        let Some(y) = num(row, c)? else { return Ok(None) };
        // A missing bound is an error: drawing it at the estimate would show
        // an interval of zero width that the data never claimed.
        let bound = |c: Option<usize>, which: &str| -> Result<f64, String> {
            match c {
                Some(c) => num(row, c)?.ok_or_else(|| format!("row {}: the value is {y} but its {which} bound is empty", row + 1)),
                None => Ok(y),
            }
        };
        let l = bound(lo, "low")?;
        let h = bound(hi, "high")?;
        if l > h || y < l || y > h {
            return Err(format!("row {}: the value {y} is not between low ({l}) and high ({h})", row + 1));
        }
        Ok(Some(Pt { x: xval(row), y, lo: l, hi: h, id: row }))
    };
    let mut series: Vec<Series> = vec![];
    match &spec.series {
        Some(s) => {
            if spec.y.len() > 1 {
                return Err("use one y column together with series=".into());
            }
            let si = col(s)?;
            let yi = col(&spec.y[0])?;
            let mut at = std::collections::HashMap::new();
            for r in &grid.rows {
                at.entry(r[si].as_str()).or_insert_with(|| {
                    series.push(Series { name: r[si].clone(), pts: vec![] });
                    series.len() - 1
                });
            }
            for &row in rows {
                let p = pt(row, yi)?;
                series[at[grid.rows[row][si].as_str()]].pts.push(p);
            }
        }
        None => {
            for y in &spec.y {
                let yi = col(y)?;
                let pts = rows.iter().map(|&r| pt(r, yi)).collect::<Result<Vec<_>, _>>()?;
                series.push(Series { name: y.clone(), pts });
            }
        }
    }
    if series.len() > MAX_SERIES && spec.ty != ChartType::Heatmap && spec.highlight.is_empty() {
        return Err(format!(
            "{} series is more than a reader can tell apart; keep {MAX_SERIES}, or name one with highlight=",
            series.len()
        ));
    }
    if kind == XKind::Category {
        if series.len() * cats.len() > MAX_SLOTS {
            return Err(format!("{} series of {} categories is too much to draw; aggregate the data before publishing", series.len(), cats.len()));
        }
        for s in &mut series {
            let mut slots: Vec<Option<Pt>> = vec![None; cats.len()];
            for p in s.pts.iter().flatten() {
                let slot = &mut slots[p.x as usize];
                if slot.is_some() {
                    return Err(format!("`{}` has more than one value for \"{}\"", s.name, cats[p.x as usize]));
                }
                *slot = Some(*p);
            }
            if spec.ty == ChartType::Line {
                // Only an empty cell breaks a line. A category with no row
                // for this series, here or in this frame, is left out, so
                // the line joins the rows around it. An empty cell breaks
                // the line between two values when it lies between them on
                // the axis or in the file, so the gap stays where it was
                // written. A point's id is still its row here.
                let yi = col(spec.series.as_ref().map_or(&s.name, |_| &spec.y[0]))?;
                let si = spec.series.as_deref().map(col).transpose()?;
                let empty: Vec<(usize, usize)> = rows
                    .iter()
                    .filter(|&&row| {
                        let r = &grid.rows[row];
                        si.is_none_or(|c| r[c] == s.name) && (r[yi].is_empty() || r[yi] == "NA")
                    })
                    .map(|&row| (xval(row) as usize, row))
                    .collect();
                let between = |a: &Pt, b: &Pt| {
                    let (c0, c1) = (a.x as usize, b.x as usize);
                    let (r0, r1) = (a.id.min(b.id), a.id.max(b.id));
                    empty.iter().any(|&(c, r)| (c0 < c && c < c1) || (r0 < r && r < r1))
                };
                let mut pts: Vec<Option<Pt>> = vec![];
                let mut last: Option<Pt> = None;
                for p in slots.into_iter().flatten() {
                    if last.is_some_and(|l| between(&l, &p)) {
                        pts.push(None);
                    }
                    pts.push(Some(p));
                    last = Some(p);
                }
                s.pts = pts;
            } else {
                s.pts = slots;
            }
        }
    } else if spec.ty == ChartType::Line {
        for s in &mut series {
            // A line joins neighboring rows that have values, in file order,
            // and an empty cell breaks it. Rows out of order are sorted, but
            // only when nothing is empty: sorting would move a gap away from
            // the rows around it.
            let mut known: Vec<Pt> = s.pts.iter().flatten().copied().collect();
            if known.windows(2).any(|w| w[1].x < w[0].x) {
                if s.pts.iter().any(Option::is_none) {
                    return Err(format!("`{}` has empty values and its rows are not in order of `{}`; sort the rows so the gaps stay where they are", s.name, spec.x));
                }
                known.sort_by(|a, b| a.x.total_cmp(&b.x));
                s.pts = known.into_iter().map(Some).collect();
            }
        }
    }
    if series.iter().all(|s| s.pts.iter().all(Option::is_none)) {
        return Err("every value is empty".into());
    }
    let from_zero = matches!(spec.ty, ChartType::Bar | ChartType::Histogram);
    if from_zero && (spec.y_min.is_some_and(|v| v > 0.0) || spec.y_max.is_some_and(|v| v < 0.0)) {
        return Err("bars are read by length, so their axis always includes zero; use type=dot instead".into());
    }
    if spec.stack && (spec.ty != ChartType::Bar || spec.horizontal) {
        return Err("stack=true works only with vertical bar charts".into());
    }
    if spec.stack && (spec.low.is_some() || spec.high.is_some()) {
        // An interval belongs to one series' value, not to its place in a
        // stack, so stacked bars cannot show one honestly.
        return Err("stacked bars cannot show intervals; drop low= and high=, or unstack the bars".into());
    }
    if spec.stack && series.iter().any(|s| s.pts.iter().flatten().any(|p| p.y < 0.0)) {
        return Err("negative values cannot be stacked".into());
    }
    if spec.stack {
        let rows = series.iter().map(|s| s.pts.len()).max().unwrap_or(0);
        let top = (0..rows).map(|c| series.iter().filter_map(|s| s.pts.get(c).copied().flatten()).map(|p| p.y).sum::<f64>()).fold(0.0, f64::max);
        // A small tolerance, so 0.1 + 0.2 fits under y-max=0.3.
        if spec.y_max.is_some_and(|v| v < top - 1e-9 * top.abs().max(1.0)) {
            return Err(format!("y-max would cut off the stacked bars, which reach {}", fmt(top)));
        }
    }
    if let (Some(a), Some(b)) = (spec.y_min, spec.y_max) {
        if a >= b {
            return Err("y-min must be below y-max".into());
        }
    }
    let all = || series.iter().flat_map(|s| s.pts.iter().flatten());
    let lo_all = all().map(|p| p.lo).fold(f64::MAX, f64::min);
    let hi_all = all().map(|p| p.hi).fold(f64::MIN, f64::max);
    if spec.y_min.is_some_and(|v| v > lo_all) || (!spec.stack && spec.y_max.is_some_and(|v| v < hi_all)) {
        return Err(format!("the y range would hide data, which runs from {} to {}", fmt(lo_all), fmt(hi_all)));
    }
    if spec.x_min.is_some() || spec.x_max.is_some() {
        if kind != XKind::Number || !matches!(spec.ty, ChartType::Line | ChartType::Scatter) {
            return Err("x-min and x-max need a line or scatter chart with numbers on the x axis".into());
        }
        if matches!((spec.x_min, spec.x_max), (Some(a), Some(b)) if a >= b) {
            return Err("x-min must be below x-max".into());
        }
        let (a, b) = all().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
        if spec.x_min.is_some_and(|v| v > a) || spec.x_max.is_some_and(|v| v < b) {
            return Err(format!("the x range would hide data, which runs from {} to {}", fmt(a), fmt(b)));
        }
    }
    for h in &spec.highlight {
        if !series.iter().any(|s| s.name == *h) && !cats.contains(h) {
            return Err(format!("highlight=\"{h}\" matches no series or category"));
        }
    }
    Ok(Chart { spec, kind, cats, series, grid: Grid::default(), frames: Default::default(), roams: false })
}

/// A readable number: thousands separators, no trailing zeros.
pub fn fmt(v: f64) -> String {
    let a = v.abs();
    if a >= 1e15 || (a > 0.0 && a < 1e-4) {
        return format!("{v:e}").replace('e', "×10^");
    }
    let dec = if a >= 100.0 {
        0
    } else if a >= 1.0 {
        2
    } else {
        4
    };
    trim(&format!("{a:.dec$}"), v < 0.0, true)
}

fn trim(s: &str, neg: bool, strip: bool) -> String {
    let (int, frac) = s.split_once('.').unwrap_or((s, ""));
    let frac = if strip { frac.trim_end_matches('0') } else { frac };
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if !frac.is_empty() {
        out.push('.');
        out += frac;
    }
    if neg && out.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        out.insert(0, '−');
    }
    out
}

/// The unit a compact label divides by.
fn unit(v: f64) -> (f64, &'static str) {
    if v.abs() >= 1e9 {
        (1e9, "B")
    } else if v.abs() >= 1e6 {
        (1e6, "M")
    } else if v.abs() >= 1e3 {
        (1e3, "K")
    } else {
        (1.0, "")
    }
}

/// As many decimals as the step needs: a step of 0.25 prints 0.25, not 0.2.
/// The scaled step must be a whole number of at least 1: a step of 1e-7
/// is not "0" at zero decimals.
fn decimals(step: f64) -> usize {
    (0..=20)
        .find(|k| {
            let s = step * 10f64.powi(*k);
            s.round() >= 1.0 && (s - s.round()).abs() < 1e-6 * s
        })
        .unwrap_or(20) as usize
}

/// Whether ticks this far from zero read better as 125K than as 125,000.
/// Not when the step is too fine for the short form: ticks 1 apart at
/// 125,000 would need 125.101K, and with fewer decimals all read 125K.
fn short_ticks(ticks: &[f64], step: f64) -> bool {
    let big = ticks.iter().map(|t| t.abs()).fold(0.0, f64::max);
    big >= 10_000.0 && decimals(step / unit(big).0) <= 2
}

/// A tick as a power of ten, with the digits the step needs: 2.5×10^299.
fn sci(v: f64, step: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let e = v.abs().log10().floor();
    let p = (e - step.abs().log10().floor()).clamp(0.0, 16.0) as usize;
    let s = format!("{:.*e}", p, v.abs());
    let (m, x) = s.split_once('e').unwrap_or((&s, "0"));
    let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.') } else { m };
    format!("{}{m}×10^{}", if v < 0.0 { "−" } else { "" }, x.replace('-', "−"))
}

fn tick_label(v: f64, step: f64, compact: bool) -> String {
    // Steps this large or small would print hundreds of digits, and labels
    // that wide leave the plot no room.
    if !(1e-12..1e15).contains(&step) {
        return sci(v, step);
    }
    if compact {
        let (d, u) = unit(v);
        // Ticks are whole steps, so the step's decimals show every tick
        // exactly; trailing zeros go, so 1.0M is 1M.
        let dec = decimals(step / d).min(20);
        return format!("{}{u}", trim(&format!("{:.*}", dec, (v / d).abs()), v < 0.0, true));
    }
    trim(&format!("{:.*}", decimals(step), v.abs()), v < 0.0, false)
}

/// Round values from `lo` to `hi`: always at least two, at most 41.
fn ticks(lo: f64, hi: f64, want: usize) -> (Vec<f64>, f64) {
    let (lo, hi) = if lo.is_finite() && hi.is_finite() { (lo.min(hi), lo.max(hi)) } else { (0.0, 1.0) };
    // Far from zero a step must still change the value: a range of 0 at
    // 1.7 billion would give a step that adds nothing.
    // The floor is far above the spacing of floats and far below any range
    // that data measure: 1.7 billion seconds still get ticks 0.01 apart.
    let span = (hi - lo).max(lo.abs().max(hi.abs()) * 1e-12).max(1e-300);
    let raw = span / want.max(1) as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw * 0.999).unwrap_or(mag * 10.0);
    // Counted in floats: a ratio past the range of an integer must not wrap.
    let a = (lo / step).floor();
    let b = (hi / step).ceil().max(a + 1.0);
    let n = (b - a).min(40.0) as usize;
    let mut t: Vec<f64> = (0..=n).map(|i| (a + i as f64) * step).collect();
    t.dedup();
    if t.len() < 2 {
        // The numbers are too large for the step to show: use the ends.
        t = vec![lo, if hi > lo { hi } else { lo + lo.abs().max(1.0) }];
    }
    (t, step)
}

impl Chart {
    /// What the chart is, in a few words: "Line chart of loss by step".
    pub fn name(&self) -> String {
        let s = &self.spec;
        let y = if !s.y_label.is_empty() {
            s.y_label.clone()
        } else if self.frames.is_empty() {
            s.y[0].clone()
        } else {
            s.y.join(", ")
        };
        let x = if s.x_label.is_empty() { s.x.as_str() } else { &s.x_label };
        format!("{} of {y} by {x}", s.ty.word())
    }

    /// Generated description used when the author gives none.
    pub fn describe(&self) -> String {
        if !self.spec.alt.is_empty() {
            return self.spec.alt.clone();
        }
        let s = &self.spec;
        let all: Vec<&Pt> = self.series.iter().flat_map(|x| x.pts.iter().flatten()).collect();
        let lo = all.iter().map(|p| p.y).fold(f64::MAX, f64::min);
        let hi = all.iter().map(|p| p.y).fold(f64::MIN, f64::max);
        // A series that is absent from this frame is not part of its picture.
        let here = |x: &&Series| self.frames.is_empty() || x.pts.iter().any(Option::is_some);
        let names: Vec<&str> = self.series.iter().filter(here).map(|x| x.name.as_str()).collect();
        let mut d = self.name();
        if self.series.len() > 1 && s.ty != ChartType::Heatmap {
            d += &format!(" for {}", names.join(", "));
        }
        if s.stack {
            let top = self.totals(&self.series).fold(0.0, f64::max);
            return d + &format!(". Stacked totals reach {}.", fmt(top));
        }
        d + &format!(". Values run from {} to {}.", fmt(lo), fmt(hi))
    }

    /// The series of every frame that shares this chart's scales.
    fn groups(&self) -> &[Vec<Series>] {
        if self.frames.is_empty() {
            std::slice::from_ref(&self.series)
        } else {
            &self.frames
        }
    }

    /// Every point the scales must hold, in this frame and the others.
    fn scale_pts(&self) -> impl Iterator<Item = &Pt> {
        self.groups().iter().flatten().flat_map(|x| x.pts.iter().flatten())
    }

    /// The height of each stacked bar.
    fn totals<'a>(&'a self, series: &'a [Series]) -> impl Iterator<Item = f64> + 'a {
        (0..self.cats.len()).map(|c| series.iter().filter_map(|x| x.pts.get(c).copied().flatten()).map(|p| p.y).sum())
    }

    /// Whether `highlight` names a series. When it names only categories,
    /// every series keeps its color and the other categories go gray.
    fn picks_series(&self) -> bool {
        self.series.iter().any(|s| self.spec.highlight.contains(&s.name))
    }

    /// Whether this chart lights marks by category: bars and dots do.
    fn picks_cats(&self) -> bool {
        matches!(self.spec.ty, ChartType::Bar | ChartType::Histogram | ChartType::Dot) && self.cats.iter().any(|c| self.spec.highlight.contains(c))
    }

    /// A category named in `highlight` that this kind of chart cannot show,
    /// since its marks are not drawn one per category.
    pub fn unshown_highlight(&self) -> Option<&str> {
        if matches!(self.spec.ty, ChartType::Bar | ChartType::Histogram | ChartType::Dot) {
            return None;
        }
        self.spec.highlight.iter().find(|h| self.cats.contains(h) && !self.series.iter().any(|s| s.name == **h)).map(String::as_str)
    }

    fn lit(&self, i: usize) -> bool {
        !self.picks_series() || self.series.len() == 1 || self.spec.highlight.contains(&self.series[i].name)
    }

    /// The color of a lit mark, and of the series in the legend. With a
    /// category in `highlight` every series keeps its own color, so a bar
    /// lit by its category matches the legend; gray means not named.
    fn paint(&self, i: usize) -> Paint {
        if !self.picks_series() || self.picks_cats() {
            return Paint::Series(i.min(4) as u8);
        }
        match self.spec.highlight.iter().position(|h| *h == self.series[i].name) {
            Some(p) => Paint::Series(p.min(4) as u8),
            None if self.series.len() == 1 => Paint::Series(0),
            None => Paint::Line,
        }
    }

    /// Draw at a given size. `size` is the label size in the same units.
    pub fn draw(&self, w: f64, h: Option<f64>, size: f64) -> Scene {
        let h = h.unwrap_or(w * self.spec.aspect).max(size * 12.0);
        let mut s = Scene { w, h, title: self.spec.title.clone(), desc: self.describe(), ..Default::default() };
        if s.title.is_empty() {
            s.title = self.spec.ty.word().into();
        }
        match self.spec.ty {
            ChartType::Heatmap => self.heatmap(&mut s, size),
            ChartType::Dot => self.hbars(&mut s, size, true),
            ChartType::Bar if self.spec.horizontal => self.hbars(&mut s, size, false),
            _ => self.xy(&mut s, size),
        }
        s
    }

    /// Title and unit line. Returns the y where the plot may start.
    fn header(&self, s: &mut Scene, size: f64, extra: &str) -> f64 {
        let mut y = 0.0;
        if !self.spec.title.is_empty() {
            for l in wrap(&self.spec.title, Font::SansSemi, size * 1.12, s.w) {
                y += size * 1.35;
                s.text(0.0, y, &l, size * 1.12, Font::SansSemi, Anchor::Start, Paint::Ink);
            }
            y += size * 0.3;
        }
        let mut unit = self.spec.y_label.clone();
        if !self.spec.unit.is_empty() {
            unit = if unit.is_empty() { self.spec.unit.clone() } else { format!("{unit} ({})", self.spec.unit) };
        }
        if !extra.is_empty() {
            unit = if unit.is_empty() { extra.to_string() } else { format!("{unit}; {extra}") };
        }
        if !unit.is_empty() {
            for l in wrap(&unit, Font::Sans, size, s.w) {
                y += size * 1.25;
                s.text(0.0, y, &l, size, Font::Sans, Anchor::Start, Paint::Muted);
            }
            y += size * 0.3;
        }
        y
    }

    /// Legend row with swatches shaped like the marks. Returns the new y.
    fn legend(&self, s: &mut Scene, y: f64, size: f64, marks: bool) -> f64 {
        let (mut x, mut y) = (0.0, y + size * 1.25);
        for (i, se) in self.series.iter().enumerate() {
            let tw = width(&se.name, Font::Sans, size);
            if x > 0.0 && x + size * 1.3 + tw > s.w {
                x = 0.0;
                y += size * 1.45;
            }
            let p = self.paint(i);
            if marks {
                marker(s, i, x + size * 0.45, y - size * 0.34, size * 0.4, p);
            } else if self.spec.ty == ChartType::Line {
                s.line(x, y - size * 0.34, x + size * 0.9, y - size * 0.34, p, (size / 6.0).max(1.1));
            } else {
                s.push(Shape::Rect { x, y: y - size * 0.76, w: size * 0.82, h: size * 0.82, r: 0.0 }).fill(p);
            }
            s.text(x + size * 1.2, y, &se.name, size, Font::Sans, Anchor::Start, Paint::Ink);
            x += size * 1.2 + tw + size * 1.5;
        }
        y + size * 0.55
    }

    fn xy(&self, s: &mut Scene, size: f64) {
        let spec = &self.spec;
        let bars = matches!(spec.ty, ChartType::Bar | ChartType::Histogram);
        let multi = self.series.len() > 1;
        let pts = || self.scale_pts();
        let mut lo = pts().map(|p| p.lo).fold(f64::MAX, f64::min);
        let mut hi = pts().map(|p| p.hi).fold(f64::MIN, f64::max);
        if spec.stack {
            hi = self.groups().iter().flat_map(|g| self.totals(g)).fold(0.0, f64::max);
        }
        for (v, _) in &spec.hline {
            lo = lo.min(*v);
            hi = hi.max(*v);
        }
        if bars || (spec.ty == ChartType::Line && lo >= 0.0 && lo < hi * 0.5) {
            lo = lo.min(0.0);
            hi = hi.max(0.0);
        }
        lo = spec.y_min.unwrap_or(lo);
        hi = spec.y_max.unwrap_or(hi);
        if hi <= lo {
            hi = lo + lo.abs().max(1.0) * 0.1;
        }
        let want = ((s.h / size / 4.6) as usize).clamp(2, 6);
        let (mut yt, step) = ticks(lo, hi, want);
        if spec.y_min.is_some() {
            yt.retain(|t| *t >= lo - step * 1e-6);
        } else {
            lo = yt[0];
        }
        if spec.y_max.is_some() {
            yt.retain(|t| *t <= hi + step * 1e-6);
        } else {
            hi = *yt.last().unwrap();
        }
        let compact = short_ticks(&yt, step);
        let labels: Vec<String> = yt.iter().map(|t| tick_label(*t, step, compact)).collect();
        let note = if !bars && lo > 0.0 { format!("axis starts at {}", fmt(lo)) } else { String::new() };
        let mut top = self.header(s, size, &note);

        let left = labels.iter().map(|l| width(l, Font::Sans, size)).fold(0.0, f64::max) + size * 0.7;
        let mut right = size * 0.8;
        let bottom_space = size * if spec.x_label.is_empty() { 2.0 } else { 3.5 };
        // Direct labels at line ends when they do not collide; a legend otherwise.
        let mut direct: Vec<usize> = vec![];
        let mut legend = multi;
        if multi && spec.ty == ChartType::Line {
            let est = |v: f64| (s.h - bottom_space) - (v - lo) / (hi - lo) * (s.h - bottom_space - top - size);
            let ends = |g: &[Series]| {
                let mut v: Vec<(usize, f64)> =
                    g.iter().enumerate().filter_map(|(i, x)| x.pts.iter().rev().flatten().next().map(|p| (i, est(p.y)))).collect();
                v.sort_by(|a, b| a.1.total_cmp(&b.1));
                v
            };
            // Every frame decides together, so the legend never comes and goes.
            // A series missing from a frame has no end to label, so then too
            // the names go in a legend.
            let used: Vec<usize> = (0..self.series.len()).filter(|i| self.groups().iter().any(|g| g[*i].pts.iter().any(Option::is_some))).collect();
            let clash = self.groups().iter().map(|g| ends(g)).any(|e| e.len() < used.len() || e.windows(2).any(|w| w[1].1 - w[0].1 < size * 1.3));
            let lw = used.iter().map(|i| width(&self.series[*i].name, Font::SansSemi, size)).fold(0.0, f64::max);
            if !clash && lw < s.w * 0.24 {
                right = lw + size * 1.2;
                direct = ends(&self.series).into_iter().map(|e| e.0).collect();
                legend = false;
            }
        }
        if legend {
            top = self.legend(s, top, size, spec.ty == ChartType::Scatter);
        }
        top += size * 0.8;
        let bottom = s.h - bottom_space;
        let (pl, pr) = (left, s.w - right);
        let sy = |v: f64| bottom - (v - lo) / (hi - lo) * (bottom - top);

        for (t, l) in yt.iter().zip(&labels) {
            let y = sy(*t);
            let base = *t == 0.0 || (*t == yt[0] && lo > 0.0);
            s.line(pl, y, pr, y, if base { Paint::Muted } else { Paint::Line }, 0.75).key(format!("grid:{l}"));
            s.text(pl - size * 0.55, y + size * 0.35, l, size, Font::Sans, Anchor::End, Paint::Muted)
                .key(format!("tick:{l}"));
        }
        let n_cat = self.cats.len().max(1) as f64;
        let (xlo, xhi) = match self.kind {
            XKind::Category => (0.0, n_cat),
            _ => {
                let mut a = pts().map(|p| p.x).fold(f64::MAX, f64::min);
                let mut b = pts().map(|p| p.x).fold(f64::MIN, f64::max);
                if spec.ty == ChartType::Scatter {
                    if b <= a {
                        // Every point at one x: center them.
                        let pad = a.abs().max(1.0) * 0.1;
                        (a, b) = (a - pad, b + pad);
                    }
                    let (t, _) = ticks(a, b, 6);
                    a = t[0];
                    b = *t.last().unwrap();
                }
                a = spec.x_min.unwrap_or(a);
                b = spec.x_max.unwrap_or(b);
                if b <= a {
                    b = a + 1.0;
                }
                (a, b)
            }
        };
        let line_cat = self.kind == XKind::Category && !bars;
        let sx = |v: f64| {
            if line_cat {
                pl + (v + 0.5) / n_cat * (pr - pl)
            } else {
                pl + (v - xlo) / (xhi - xlo) * (pr - pl)
            }
        };
        let baseline = bottom + size * 1.4;
        // A tick label centered on a tick at the edge would hang off the
        // chart; there it is set flush with the edge instead.
        let sw = s.w;
        let tick = |s: &mut Scene, x: f64, l: &str| {
            let half = width(l, Font::Sans, size) / 2.0;
            let (x, a) = if x + half > sw {
                (sw, Anchor::End)
            } else if x - half < 0.0 {
                (0.0, Anchor::Start)
            } else {
                (x, Anchor::Middle)
            };
            s.text(x, baseline, l, size, Font::Sans, a, Paint::Muted);
        };
        match self.kind {
            XKind::Category => {
                let slot = (pr - pl) / n_cat;
                let widest = self.cats.iter().map(|c| width(c, Font::Sans, size)).fold(0.0, f64::max);
                let every = if widest + size * 0.5 <= slot {
                    1
                } else if self.cats.len() <= 10 {
                    0
                } else {
                    ((widest + size) / slot).ceil() as usize
                };
                for (i, c) in self.cats.iter().enumerate() {
                    let cx = pl + (i as f64 + 0.5) * slot;
                    if every == 0 {
                        for (k, l) in wrap(c, Font::Sans, size * 0.9, slot - size * 0.3).iter().take(2).enumerate() {
                            s.text(cx, baseline + k as f64 * size, l, size * 0.9, Font::Sans, Anchor::Middle, Paint::Muted);
                        }
                    } else if i % every == 0 {
                        s.text(cx, baseline, c, size, Font::Sans, Anchor::Middle, Paint::Muted);
                    }
                }
            }
            XKind::Number => {
                let mut want = (((pr - pl) / (size * 6.5)) as usize).clamp(2, 9);
                // Where a label lands, set flush at an edge as `tick` does.
                let place = |v: f64, l: &str| {
                    let (x, w) = (sx(v), width(l, Font::Sans, size));
                    if x + w / 2.0 > sw {
                        (sw - w, sw)
                    } else if x - w / 2.0 < 0.0 {
                        (0.0, w)
                    } else {
                        (x - w / 2.0, x + w / 2.0)
                    }
                };
                let clear = |shown: &[(f64, String)]| shown.windows(2).all(|w| place(w[1].0, &w[1].1).0 - place(w[0].0, &w[0].1).1 >= size * 0.5);
                // Long labels, such as 1,700,000,000.11, get fewer ticks so
                // that they do not run into each other.
                let labels = loop {
                    let (t, st) = ticks(xlo, xhi, want);
                    let year = xlo >= 1500.0 && xhi <= 2200.0 && st >= 1.0;
                    let compact = !year && short_ticks(&t, st);
                    let shown: Vec<(f64, String)> = t
                        .iter()
                        .filter(|v| **v >= xlo - st * 1e-6 && **v <= xhi + st * 1e-6)
                        .map(|v| (*v, if year { format!("{v}") } else { tick_label(*v, st, compact) }))
                        .collect();
                    if want <= 2 || clear(&shown) {
                        break shown;
                    }
                    want -= 1;
                };
                // Still too wide: leave out each label that would touch the one before.
                let mut end = f64::MIN;
                let labels: Vec<&(f64, String)> = labels
                    .iter()
                    .filter(|(v, l)| {
                        let (a, b) = place(*v, l);
                        let keep = a >= end + size * 0.5;
                        if keep {
                            end = b;
                        }
                        keep
                    })
                    .collect();
                for (v, l) in labels {
                    tick(s, sx(*v), l);
                    s.line(sx(*v), bottom, sx(*v), bottom + size * 0.3, Paint::Muted, 0.75);
                }
            }
            XKind::Date => {
                let want = (((pr - pl) / (size * 7.5)) as usize).clamp(2, 8);
                for (v, l) in date_ticks(xlo, xhi, want) {
                    tick(s, sx(v), &l);
                    s.line(sx(v), bottom, sx(v), bottom + size * 0.3, Paint::Muted, 0.75);
                }
            }
        }
        if !spec.x_label.is_empty() {
            let y = s.h - size * 0.35;
            s.text(pr, y, &spec.x_label, size, Font::Sans, Anchor::End, Paint::Muted);
        }
        for (v, l) in &spec.hline {
            let y = sy(*v);
            s.line(pl, y, pr, y, Paint::Ink, 1.0).dash(true).key(format!("ref:{l}"));
            if !l.is_empty() {
                s.text(pr, y - size * 0.45, l, size, Font::SansItalic, Anchor::End, Paint::Ink);
            }
        }
        for (v, l) in &spec.vline {
            let pos = match self.kind {
                XKind::Category => self.cats.iter().position(|c| c == v).map(|i| i as f64),
                XKind::Number => number(v),
                XKind::Date => date(v),
            };
            if let Some(p) = pos.filter(|p| self.kind == XKind::Category || (*p >= xlo && *p <= xhi)) {
                let x = sx(p) + if bars { (pr - pl) / n_cat * 0.5 } else { 0.0 };
                s.line(x, top - size * 0.3, x, bottom, Paint::Ink, 1.0).dash(true);
                let end = x + width(l, Font::SansItalic, size) + size > pr;
                let (tx, an) = if end { (x - size * 0.4, Anchor::End) } else { (x + size * 0.4, Anchor::Start) };
                s.text(tx, top + size * 0.6, l, size, Font::SansItalic, an, Paint::Ink);
            }
        }
        let xname = |p: &Pt| match self.kind {
            XKind::Category => self.cats[p.x as usize].clone(),
            XKind::Number => fmt(p.x).replace(',', ""),
            XKind::Date => {
                let (y, m, d) = civil(p.x);
                format!("{d} {} {y}", MONTHS[(m - 1) as usize])
            }
        };
        let tip = |se: &Series, p: &Pt| {
            let iv = if p.lo < p.hi { format!(" ({} to {})", fmt(p.lo), fmt(p.hi)) } else { String::new() };
            format!("{}, {}: {}{iv}", se.name, xname(p), fmt(p.y))
        };
        match spec.ty {
            ChartType::Bar | ChartType::Histogram => {
                let slot = (pr - pl) / n_cat;
                let groups = if spec.stack { 1.0 } else { self.series.len() as f64 };
                let band = if spec.ty == ChartType::Histogram {
                    slot - (s.w / 500.0).max(0.6)
                } else {
                    (slot * 0.7).min(size * 6.0 * groups)
                };
                let gap = if groups > 1.0 { (size * 0.15).min(band / groups * 0.2) } else { 0.0 };
                let bw = (band - gap * (groups - 1.0)) / groups;
                let mut base = vec![0.0; self.cats.len()];
                for (i, se) in self.series.iter().enumerate() {
                    for (c, p) in se.pts.iter().enumerate() {
                        let Some(p) = p else { continue };
                        let x0 = pl + c as f64 * slot + (slot - band) / 2.0;
                        let x = if spec.stack { x0 } else { x0 + i as f64 * (bw + gap) };
                        let (a, b) = if spec.stack { (base[c], base[c] + p.y) } else { (0.0, p.y) };
                        base[c] = b;
                        let (y1, y2) = (sy(a.max(b)), sy(a.min(b)));
                        let gap_px = if spec.stack && a > 0.0 { 1.0 } else { 0.0 };
                        let cat = &self.cats[c];
                        let lit = spec.highlight.is_empty()
                            || spec.highlight.contains(&se.name)
                            || spec.highlight.contains(cat);
                        let paint = if !lit {
                            Paint::Line
                        } else if multi {
                            self.paint(i)
                        } else {
                            Paint::Series(0)
                        };
                        s.push(Shape::Rect { x, y: y1, w: bw, h: (y2 - y1 - gap_px).max(0.0), r: 0.0 })
                            .fill(paint)
                            .key(format!("bar:{}:{}", part(&se.name), part(cat)))
                            .tip(tip(se, p));
                        if p.lo < p.hi {
                            whisker(s, x + bw / 2.0, sy(p.lo), sy(p.hi), (bw * 0.25).min(size * 0.4), &format!("{}:{}", part(&se.name), part(cat)));
                        } else if !spec.stack
                            && spec.values.unwrap_or(!multi && self.cats.len() <= 8 && spec.ty == ChartType::Bar)
                        {
                            let l = fmt(p.y);
                            if width(&l, Font::Sans, size) < slot / groups {
                                let y = if p.y < 0.0 { y2 + size * 1.15 } else { y1 - size * 0.4 };
                                s.text(x + bw / 2.0, y, &l, size, Font::Sans, Anchor::Middle, Paint::Ink)
                                    .key(format!("val:{}:{}", part(&se.name), part(cat)));
                            }
                        }
                    }
                }
            }
            ChartType::Line => {
                // Frames may have different numbers of points, so say which
                // point each corner of a line is.
                let framed = !self.frames.is_empty();
                let corner = |p: &Pt| p.id as u32;
                if spec.low.is_some() {
                    for (i, se) in self.series.iter().enumerate() {
                        for (r, run) in runs(&se.pts).iter().enumerate() {
                            // A point with no neighbor has a band of no width,
                            // which draws nothing: give it the width of its dot.
                            let half = if run.len() == 1 { (size / 6.0).max(1.1) * 1.8 } else { 0.0 };
                            let ends = |p: &Pt| if run.len() == 1 { vec![sx(p.x) - half, sx(p.x) + half] } else { vec![sx(p.x)] };
                            let mut path = vec![];
                            for p in run {
                                for x in ends(p) {
                                    path.push(if path.is_empty() { Seg::M(x, sy(p.hi)) } else { Seg::L(x, sy(p.hi)) });
                                }
                            }
                            for p in run.iter().rev() {
                                for x in ends(p).into_iter().rev() {
                                    path.push(Seg::L(x, sy(p.lo)));
                                }
                            }
                            path.push(Seg::Z);
                            let it = s.push(Shape::Path(path)).fill(self.paint(i)).opacity(0.18).key(format!("band:{}:{r}", part(&se.name)));
                            if framed {
                                let n = if run.len() == 1 { 2 } else { 1 };
                                let hi = run.iter().flat_map(|p| std::iter::repeat_n(corner(p) * 2, n));
                                let lo = run.iter().rev().flat_map(|p| std::iter::repeat_n(corner(p) * 2 + 1, n));
                                it.corners = hi.chain(lo).collect();
                            }
                        }
                    }
                }
                let sw = (size / 6.0).max(1.1);
                let mut order: Vec<usize> = (0..self.series.len()).collect();
                order.sort_by_key(|i| (self.lit(*i), std::cmp::Reverse(*i)));
                for i in order {
                    let se = &self.series[i];
                    for (r, run) in runs(&se.pts).iter().enumerate() {
                        let path = run
                            .iter()
                            .enumerate()
                            .map(|(k, p)| if k == 0 { Seg::M(sx(p.x), sy(p.y)) } else { Seg::L(sx(p.x), sy(p.y)) })
                            .collect();
                        let it = s.push(Shape::Path(path)).stroke(self.paint(i), sw).key(format!("line:{}:{r}", part(&se.name)));
                        if framed {
                            it.corners = run.iter().map(corner).collect();
                        }
                    }
                    let few = self.groups().iter().all(|g| g[i].pts.len() <= 12);
                    // The end gets a dot only when a direct label hangs off it.
                    let last = se.pts.iter().rposition(Option::is_some).filter(|_| direct.contains(&i));
                    for (k, p) in se.pts.iter().enumerate() {
                        let Some(p) = p else { continue };
                        // A point with no neighbor has no line to show it.
                        let gap = |k: Option<usize>| k.and_then(|k| se.pts.get(k)).is_none_or(Option::is_none);
                        let alone = gap(k.checked_sub(1)) && gap(Some(k + 1));
                        if few || alone || Some(k) == last {
                            // The dot at a labeled end stays on the end.
                            let key = if few || Some(k) != last { format!("pt:{}:{}", part(&se.name), part(&p.id)) } else { format!("end:{}", se.name) };
                            s.push(Shape::Circle { cx: sx(p.x), cy: sy(p.y), r: sw * 1.8 })
                                .fill(self.paint(i))
                                .stroke(Paint::Paper, sw * 0.8)
                                .key(key)
                                .tip(tip(se, p));
                        } else {
                            // Invisible target so every value can still be inspected.
                            s.push(Shape::Circle { cx: sx(p.x), cy: sy(p.y), r: sw * 2.5 })
                                .fill(Paint::Paper)
                                .opacity(0.0)
                                .tip(tip(se, p));
                        }
                    }
                }
                for i in &direct {
                    let se = &self.series[*i];
                    if let Some(p) = se.pts.iter().rev().flatten().next() {
                        let (font, paint) =
                            if self.lit(*i) { (Font::SansSemi, Paint::Ink) } else { (Font::Sans, Paint::Muted) };
                        s.text(pr + size * 0.7, sy(p.y) + size * 0.35, &se.name, size, font, Anchor::Start, paint)
                            .key(format!("name:{}", se.name));
                    }
                }
            }
            ChartType::Scatter => {
                let r = (size * 0.34).max(1.6);
                for (i, se) in self.series.iter().enumerate() {
                    for p in se.pts.iter().flatten() {
                        let key = if self.roams { format!(":{}", part(&p.id)) } else { format!("{}:{}", part(&se.name), part(&p.id)) };
                        if p.lo < p.hi {
                            whisker(s, sx(p.x), sy(p.lo), sy(p.hi), r * 0.8, &key);
                        }
                        let t = format!("{} ({}, {})", se.name, fmt(p.x), fmt(p.y));
                        marker(s, i, sx(p.x), sy(p.y), r, self.paint(i)).key(format!("pt:{key}")).tip(t);
                    }
                }
            }
            _ => {}
        }
    }

    /// Horizontal bars, or dots with intervals.
    fn hbars(&self, s: &mut Scene, size: f64, dots: bool) {
        let spec = &self.spec;
        let multi = self.series.len() > 1;
        let pts = || self.scale_pts();
        let mut lo = pts().map(|p| p.lo).fold(f64::MAX, f64::min);
        let mut hi = pts().map(|p| p.hi).fold(f64::MIN, f64::max);
        for (v, _) in &spec.hline {
            lo = lo.min(*v);
            hi = hi.max(*v);
        }
        if !dots || (lo >= 0.0 && lo < hi * 0.5) {
            lo = lo.min(0.0);
            hi = hi.max(0.0);
        }
        lo = spec.y_min.unwrap_or(lo);
        hi = spec.y_max.unwrap_or(hi);
        if hi <= lo {
            hi = lo + 1.0;
        }
        let label_w = self.cats.iter().map(|c| width(c, Font::Sans, size)).fold(0.0, f64::max).min(s.w * 0.4);
        let want = (((s.w - label_w) / (size * 7.0)) as usize).clamp(2, 6);
        let (xt, step) = ticks(lo, hi, want);
        if spec.y_min.is_none() {
            lo = xt[0];
        }
        if spec.y_max.is_none() {
            hi = *xt.last().unwrap();
        }
        let note = if lo > 0.0 { format!("axis starts at {}", fmt(lo)) } else { String::new() };
        let mut top = self.header(s, size, &note);
        if multi {
            top = self.legend(s, top, size, dots);
        }
        top += size * 0.5;
        let bottom = s.h - size * if spec.x_label.is_empty() { 1.8 } else { 3.3 };
        let pl = label_w + size * 0.9;
        let pr = s.w - size * 2.6;
        let sx = |v: f64| pl + (v - lo) / (hi - lo) * (pr - pl);
        let compact = short_ticks(&xt, step);
        for t in xt.iter().filter(|t| **t >= lo - 1e-9 && **t <= hi + 1e-9) {
            let l = tick_label(*t, step, compact);
            s.line(sx(*t), top, sx(*t), bottom, if *t == 0.0 { Paint::Muted } else { Paint::Line }, 0.75)
                .key(format!("grid:{l}"));
            s.text(sx(*t), bottom + size * 1.35, &l, size, Font::Sans, Anchor::Middle, Paint::Muted)
                .key(format!("tick:{l}"));
        }
        for (v, l) in &spec.hline {
            s.line(sx(*v), top, sx(*v), bottom, Paint::Ink, 1.0).dash(true);
            if !l.is_empty() {
                s.text(sx(*v) + size * 0.4, top + size * 0.3, l, size, Font::SansItalic, Anchor::Start, Paint::Ink);
            }
        }
        let slot = (bottom - top) / self.cats.len() as f64;
        let groups = self.series.len() as f64;
        for (c, cat) in self.cats.iter().enumerate() {
            let cy = top + (c as f64 + 0.5) * slot;
            let lines = wrap(cat, Font::Sans, size, label_w + 0.5);
            let lh = (lines.len() as f64 - 1.0) * size * 1.15;
            let named = spec.highlight.contains(cat);
            for (k, l) in lines.iter().enumerate() {
                let font = if named { Font::SansSemi } else { Font::Sans };
                let y = cy + size * 0.35 - lh / 2.0 + k as f64 * size * 1.15;
                s.text(pl - size * 0.7, y, l, size, font, Anchor::End, Paint::Ink).key(format!("cat:{cat}:{k}"));
            }
            let band = (slot * 0.66).min(size * 2.2 * groups);
            let bh = band / groups;
            for (i, se) in self.series.iter().enumerate() {
                let Some(p) = se.pts[c] else { continue };
                let y = cy - band / 2.0 + (i as f64 + 0.5) * bh;
                let lit = spec.highlight.is_empty() || named || spec.highlight.contains(&se.name);
                let paint = match (lit, dots, multi) {
                    (false, true, _) => Paint::Muted,
                    (false, false, _) => Paint::Line,
                    (true, _, true) => self.paint(i),
                    (true, _, false) => Paint::Series(0),
                };
                let iv = if p.lo < p.hi { format!(" ({} to {})", fmt(p.lo), fmt(p.hi)) } else { String::new() };
                let t = format!("{}, {cat}: {}{iv}", se.name, fmt(p.y));
                if dots {
                    if p.lo < p.hi {
                        s.line(sx(p.lo), y, sx(p.hi), y, paint, (size / 5.5).max(1.2))
                            .key(format!("iv:{}:{}", part(&se.name), part(cat)));
                    }
                    marker(s, i, sx(p.y), y, size * 0.42, paint).key(format!("pt:{}:{}", part(&se.name), part(cat))).tip(t);
                } else {
                    let (a, b) = (sx(0f64.max(lo)), sx(p.y));
                    s.push(Shape::Rect { x: a.min(b), y: y - bh * 0.45, w: (b - a).abs(), h: bh * 0.9, r: 0.0 })
                        .fill(paint)
                        .key(format!("bar:{}:{}", part(&se.name), part(cat)))
                        .tip(t);
                    if p.lo < p.hi {
                        s.line(sx(p.lo), y, sx(p.hi), y, Paint::Ink, 1.1).key(format!("iv:{}:{}", part(&se.name), part(cat)));
                    } else if spec.values.unwrap_or(groups <= 3.0 && self.cats.len() as f64 * groups <= 24.0) {
                        let l = fmt(p.y);
                        let (tx, an) =
                            if p.y < 0.0 { (b - size * 0.4, Anchor::End) } else { (b + size * 0.4, Anchor::Start) };
                        s.text(tx, y + size * 0.35, &l, size, Font::Sans, an, Paint::Ink)
                            .key(format!("val:{}:{}", part(&se.name), part(cat)));
                    }
                }
            }
        }
        if !spec.x_label.is_empty() {
            let y = s.h - size * 0.35;
            s.text(pr, y, &spec.x_label, size, Font::Sans, Anchor::End, Paint::Muted);
        }
    }

    fn heatmap(&self, s: &mut Scene, size: f64) {
        let top0 = self.header(s, size, "");
        let vals: Vec<f64> = self.scale_pts().map(|p| p.y).collect();
        let lo = self.spec.y_min.unwrap_or(vals.iter().copied().fold(f64::MAX, f64::min));
        let hi = self.spec.y_max.unwrap_or(vals.iter().copied().fold(f64::MIN, f64::max));
        let t = |v: f64| if hi > lo { (v - lo) / (hi - lo) } else { 0.5 };
        let label_w = self.series.iter().map(|x| width(&x.name, Font::Sans, size)).fold(0.0, f64::max).min(s.w * 0.35);
        let pl = label_w + size * 0.8;
        let top = top0 + size * 0.6;
        let bottom = s.h - size * if self.spec.x_label.is_empty() { 1.8 } else { 3.3 };
        let cw = (s.w - pl) / self.cats.len() as f64;
        let ch = (bottom - top) / self.series.len() as f64;
        for (r, se) in self.series.iter().enumerate() {
            let y = top + r as f64 * ch;
            s.text(pl - size * 0.6, y + ch / 2.0 + size * 0.35, &se.name, size, Font::Sans, Anchor::End, Paint::Ink);
            for (c, p) in se.pts.iter().enumerate() {
                let Some(p) = p else { continue };
                let x = pl + c as f64 * cw;
                s.push(Shape::Rect { x, y, w: (cw - 1.0).max(0.5), h: (ch - 1.0).max(0.5), r: 0.0 })
                    .fill(Paint::Ramp(t(p.y)))
                    .key(format!("cell:{}:{}", part(&se.name), part(&self.cats[c])))
                    .tip(format!("{}, {}: {}", se.name, self.cats[c], fmt(p.y)));
                let l = fmt(p.y);
                if width(&l, Font::Sans, size) < cw - size * 0.5 && ch > size * 1.4 {
                    let paint = Paint::OnRamp(t(p.y));
                    s.text(x + cw / 2.0, y + ch / 2.0 + size * 0.35, &l, size, Font::Sans, Anchor::Middle, paint);
                }
            }
        }
        let widest = self.cats.iter().map(|c| width(c, Font::Sans, size)).fold(0.0, f64::max);
        let every = ((widest + size * 0.6) / cw).ceil().max(1.0) as usize;
        for (c, cat) in self.cats.iter().enumerate().filter(|(c, _)| c % every == 0) {
            let x = pl + (c as f64 + 0.5) * cw;
            s.text(x, bottom + size * 1.35, cat, size, Font::Sans, Anchor::Middle, Paint::Muted);
        }
        if !self.spec.x_label.is_empty() {
            let (x, y) = (s.w, s.h - size * 0.35);
            s.text(x, y, &self.spec.x_label, size, Font::Sans, Anchor::End, Paint::Muted);
        }
    }
}

/// Consecutive known points; a gap stays a gap.
fn runs(pts: &[Option<Pt>]) -> Vec<Vec<Pt>> {
    let mut out: Vec<Vec<Pt>> = vec![];
    let mut open = false;
    for p in pts {
        match p {
            Some(p) if open => out.last_mut().unwrap().push(*p),
            Some(p) => {
                out.push(vec![*p]);
                open = true;
            }
            None => open = false,
        }
    }
    out
}

use crate::scene::key_part as part;

fn whisker(s: &mut Scene, x: f64, y1: f64, y2: f64, cap: f64, key: &str) {
    s.line(x, y1, x, y2, Paint::Ink, 1.1).key(format!("iv:{key}"));
    s.line(x - cap, y1, x + cap, y1, Paint::Ink, 1.1).key(format!("lo:{key}"));
    s.line(x - cap, y2, x + cap, y2, Paint::Ink, 1.1).key(format!("hi:{key}"));
}

/// A different shape per series, so color is never the only cue.
fn marker(s: &mut Scene, i: usize, x: f64, y: f64, r: f64, p: Paint) -> &mut Item {
    let poly = |pts: &[(f64, f64)]| {
        let mut v: Vec<Seg> = pts
            .iter()
            .enumerate()
            .map(|(k, (a, b))| if k == 0 { Seg::M(x + a * r, y + b * r) } else { Seg::L(x + a * r, y + b * r) })
            .collect();
        v.push(Seg::Z);
        Shape::Path(v)
    };
    let shape = match i % 5 {
        0 => Shape::Circle { cx: x, cy: y, r },
        1 => poly(&[(-0.88, -0.88), (0.88, -0.88), (0.88, 0.88), (-0.88, 0.88)]),
        2 => poly(&[(0.0, -1.2), (1.1, 0.8), (-1.1, 0.8)]),
        3 => poly(&[(0.0, -1.25), (1.25, 0.0), (0.0, 1.25), (-1.25, 0.0)]),
        _ => poly(&[(0.0, 1.2), (1.1, -0.8), (-1.1, -0.8)]),
    };
    s.push(shape).fill(p).stroke(Paint::Paper, r * 0.3)
}

fn date_ticks(lo: f64, hi: f64, want: usize) -> Vec<(f64, String)> {
    let (y0, m0, _) = civil(lo);
    let (y1, _, _) = civil(hi);
    let months = (hi - lo) / 30.44;
    if months < 1.5 {
        let st = ((hi - lo) / want as f64).ceil().max(1.0);
        let mut v = lo.ceil();
        let mut out = vec![];
        while v <= hi && out.len() < 40 {
            let (_, m, d) = civil(v);
            out.push((v, format!("{} {d}", MONTHS[(m - 1) as usize])));
            v += st;
        }
        return out;
    }
    let step = [1, 2, 3, 6, 12, 24, 60, 120].into_iter().find(|s| months / *s as f64 <= want as f64).unwrap_or(240);
    let mut out = vec![];
    let mut y = if step > 12 { y0 / (step / 12) * (step / 12) } else { y0 };
    let mut m = if step >= 12 { 1 } else { (m0 - 1) / step * step + 1 };
    let mut last_year = i64::MIN;
    while y <= y1 && out.len() < 60 {
        let v = date(&format!("{y:04}-{m:02}")).unwrap_or(lo);
        if v >= lo - 1.0 && v <= hi + 1.0 {
            let l = if step >= 12 {
                format!("{y}")
            } else if y != last_year {
                format!("{} {y}", MONTHS[(m - 1) as usize])
            } else {
                MONTHS[(m - 1) as usize].to_string()
            };
            last_year = y;
            out.push((v, l));
        }
        m += step;
        while m > 12 {
            m -= 12;
            y += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ink, Palette};

    fn grid(t: &str) -> Grid {
        Grid::from_csv(t.as_bytes()).unwrap()
    }

    #[test]
    fn impossible_dates_are_not_dates() {
        assert!(date("2025-02-30").is_none());
        assert!(date("2023-02-29").is_none());
        assert!(date("2024-02-29").is_some());
        assert!(date("2025-04-31").is_none());
        assert_eq!(date("2025-03-01").unwrap() - date("2025-02-28").unwrap(), 1.0);
        let mut spec = ChartSpec::new(ChartType::Line);
        spec.x = "d".into();
        spec.y = vec!["v".into()];
        let e = build(spec.clone(), grid("d,v\n2025-02-27,1\n2025-02-30,2\n2025-03-03,3\n")).unwrap_err();
        assert!(e.contains("row 2") && e.contains("not a date"), "{e}");
        assert_eq!(build(spec, grid("d,v\n2025-02-27,1\n2025-03-03,3\n")).unwrap().kind, XKind::Date);
    }

    #[test]
    fn gaps_and_bounds_are_never_invented() {
        let mut spec = ChartSpec::new(ChartType::Line);
        spec.x = "x".into();
        spec.y = vec!["y".into()];
        let e = build(spec.clone(), grid("x,y\n3,1\n1,NA\n2,2\n")).unwrap_err();
        assert!(e.contains("not in order"), "{e}");
        // File order with gaps is kept as written: the line runs 1 to 3,
        // then breaks.
        let c = build(spec.clone(), grid("x,y\n1,10\n3,30\n2,NA\n")).unwrap();
        assert_eq!(runs(&c.series[0].pts).len(), 1);
        let c = build(spec.clone(), grid("x,y\n3,1\n1,3\n2,2\n")).unwrap();
        let xs: Vec<f64> = c.series[0].pts.iter().flatten().map(|p| p.x).collect();
        assert_eq!(xs, [1.0, 2.0, 3.0]);
        let mut dot = ChartSpec::new(ChartType::Dot);
        dot.x = "g".into();
        dot.y = vec!["y".into()];
        dot.low = Some("lo".into());
        dot.high = Some("hi".into());
        let e = build(dot, grid("g,y,lo,hi\na,1,0,2\nb,1,,2\n")).unwrap_err();
        assert!(e.contains("low bound is empty"), "{e}");
    }

    #[test]
    fn no_text_hangs_off_the_chart() {
        let mut spec = ChartSpec::new(ChartType::Line);
        spec.x = "n".into();
        spec.y = vec!["p".into()];
        let c = build(spec, grid("n,p\n40,0.1\n2000,0.9\n")).unwrap();
        for w in [240.0, 320.0, 480.0] {
            let sc = c.draw(w, None, 9.0);
            for it in &sc.items {
                if let Shape::Text { x, text, size, font, anchor, .. } = &it.shape {
                    let tw = crate::fonts::width(text, *font, *size);
                    let (a, b) = match anchor {
                        Anchor::Start => (*x, x + tw),
                        Anchor::Middle => (x - tw / 2.0, x + tw / 2.0),
                        Anchor::End => (x - tw, *x),
                    };
                    assert!(a >= -0.5 && b <= w + 0.5, "{text:?} spans {a:.1}..{b:.1} in width {w}");
                }
            }
        }
    }

    #[test]
    fn tick_labels_carry_the_step_decimals() {
        assert_eq!(tick_label(0.25, 0.25, false), "0.25");
        assert_eq!(tick_label(0.75, 0.25, false), "0.75");
        assert_eq!(tick_label(0.5, 0.25, false), "0.50");
        assert_eq!(tick_label(7.5, 2.5, false), "7.5");
        assert_eq!(tick_label(2000.0, 500.0, false), "2,000");
        assert_eq!(tick_label(0.2, 0.2, false), "0.2");
        assert_eq!(tick_label(3e-7, 1e-7, false), "0.0000003");
        assert_ne!(tick_label(2e-13, 2e-13, false), tick_label(4e-13, 2e-13, false));
    }

    #[test]
    fn nonnumeric_cells_name_the_row() {
        let e = build(ChartSpec::new(ChartType::Line), grid("x,y\n1,2\n2,oops\n")).unwrap_err();
        assert!(e.contains("row 2") && e.contains("oops"), "{e}");
    }

    #[test]
    fn bars_refuse_a_cropped_axis() {
        let mut s = ChartSpec::new(ChartType::Bar);
        s.y_min = Some(5.0);
        assert!(build(s, grid("x,y\na,10\nb,12\n")).unwrap_err().contains("zero"));
    }

    #[test]
    fn a_range_may_not_hide_data() {
        let mut s = ChartSpec::new(ChartType::Line);
        s.y_max = Some(5.0);
        assert!(build(s, grid("x,y\n1,10\n2,12\n")).unwrap_err().contains("hide"));
    }

    #[test]
    fn a_fixed_x_range_keeps_the_scale_and_the_data() {
        let spec = |a, b| {
            let mut s = ChartSpec::new(ChartType::Scatter);
            (s.x_min, s.x_max) = (a, b);
            s
        };
        // The same point lands in the same place whatever else is plotted.
        let place = |csv: &str| {
            let mut s = spec(Some(0.0), Some(8.0));
            (s.y_min, s.y_max) = (Some(0.0), Some(8.0));
            let c = build(s, grid(csv)).unwrap();
            let svg = c.draw(400.0, None, 10.0).svg(&Palette::light(&ink("texotli").unwrap()), false, "a");
            let at = svg.find("<circle").expect("a dot");
            svg[at..at + 40].to_string()
        };
        assert_eq!(place("x,y\n1,1\n2,2\n"), place("x,y\n1,1\n7,7\n"));
        assert!(build(spec(None, Some(5.0)), grid("x,y\n1,1\n7,7\n")).unwrap_err().contains("hide"));
        assert!(build(spec(Some(8.0), Some(2.0)), grid("x,y\n1,1\n")).unwrap_err().contains("below"));
        assert!(build(spec(Some(0.0), None), grid("x,y\na,1\nb,7\n")).is_err());
    }

    #[test]
    fn cropped_line_axis_says_so() {
        let c = build(ChartSpec::new(ChartType::Line), grid("x,y\n1,90\n2,100\n")).unwrap();
        let svg = c.draw(400.0, None, 10.0).svg(&Palette::light(&ink("texotli").unwrap()), false, "a");
        assert!(svg.contains("axis starts at"), "{svg}");
    }

    #[test]
    fn stacks_refuse_intervals_and_round_sums_fit() {
        let mut spec = ChartSpec::new(ChartType::Bar);
        spec.stack = true;
        spec.y_max = Some(0.3);
        assert!(build(spec.clone(), grid("g,a,b\nx,0.1,0.2\n")).is_ok());
        spec.y_max = Some(0.29);
        assert!(build(spec.clone(), grid("g,a,b\nx,0.1,0.2\n")).is_err());
        spec.y_max = None;
        spec.y = vec!["v".into()];
        spec.low = Some("lo".into());
        spec.high = Some("hi".into());
        let e = build(spec, grid("g,v,lo,hi\nx,2,1,10\n")).unwrap_err();
        assert!(e.contains("intervals"), "{e}");
    }

    #[test]
    fn a_stacked_chart_describes_its_totals() {
        let mut spec = ChartSpec::new(ChartType::Bar);
        spec.stack = true;
        let c = build(spec, grid("g,a,b\nx,1,2\ny,4,5\n")).unwrap();
        assert!(c.describe().contains("reach 9"), "{}", c.describe());
    }

    #[test]
    fn values_option_is_obeyed_both_ways() {
        let labels = |horizontal: bool, values: Option<bool>, csv: &str| {
            let mut spec = ChartSpec::new(ChartType::Bar);
            spec.horizontal = horizontal;
            spec.values = values;
            let c = build(spec, grid(csv)).unwrap();
            c.draw(480.0, None, 10.0).items.iter().filter(|it| it.key.starts_with("val:")).count()
        };
        let one = "g,v\na,1\nb,2\n";
        let many: String = std::iter::once("g,v".to_string()).chain((0..40).map(|i| format!("c{i},{i}"))).collect::<Vec<_>>().join("\n") + "\n";
        assert_eq!(labels(true, None, &many), 0, "default, forty horizontal bars");
        let four = "g,p,q,r,s\na,1,2,3,4\nb,2,3,4,5\n";
        for h in [false, true] {
            assert_eq!(labels(h, None, one), 2, "default, one series, horizontal={h}");
            assert_eq!(labels(h, Some(false), one), 0, "values=false, horizontal={h}");
            assert_eq!(labels(h, None, four), 0, "default, four series, horizontal={h}");
            assert_eq!(labels(h, Some(true), four), 8, "values=true, horizontal={h}");
        }
    }

    #[test]
    fn missing_values_leave_gaps() {
        let c = build(ChartSpec::new(ChartType::Line), grid("x,y\n1,1\n2,\n3,3\n4,4\n")).unwrap();
        assert_eq!(runs(&c.series[0].pts).len(), 2);
    }

    #[test]
    fn too_many_series_is_refused() {
        let g = grid("x,a,b,c,d,e,f\n1,1,1,1,1,1,1\n2,2,2,2,2,2,2\n");
        assert!(build(ChartSpec::new(ChartType::Line), g).is_err());
    }

    #[test]
    fn dates_round_trip() {
        for t in ["2024-02-29", "1970-01-01", "1999-12-31"] {
            let (y, m, d) = civil(date(t).unwrap());
            assert_eq!(format!("{y:04}-{m:02}-{d:02}"), t);
        }
    }

    #[test]
    fn formats() {
        assert_eq!(fmt(1234567.0), "1,234,567");
        assert_eq!(fmt(0.25), "0.25");
        assert_eq!(fmt(-3.10), "−3.1");
        assert_eq!(tick_label(0.5, 0.5, false), "0.5");
        assert_eq!(tick_label(-0.5, 0.5, false), "−0.5");
        assert_eq!(tick_label(20000.0, 10000.0, true), "20K");
    }

    #[test]
    fn every_type_draws_inside_its_box() {
        for (ty, data) in [
            (ChartType::Line, "x,a,b\n1,1,4\n2,3,2\n3,2,6\n"),
            (ChartType::Scatter, "x,y\n1,1\n2,3\n3,2\n"),
            (ChartType::Bar, "x,y\nalpha,1\nbeta,-3\ngamma,2\n"),
            (ChartType::Dot, "x,y,lo,hi\nalpha,1,0,2\nbeta,3,1,5\n"),
            (ChartType::Histogram, "bin,n\n0-1,4\n1-2,9\n"),
            (ChartType::Heatmap, "x,r,v\na,p,1\nb,p,2\na,q,3\nb,q,4\n"),
        ] {
            let mut sp = ChartSpec::new(ty);
            if ty == ChartType::Dot {
                sp.low = Some("lo".into());
                sp.high = Some("hi".into());
            }
            if ty == ChartType::Heatmap {
                sp.series = Some("r".into());
            }
            let c = build(sp, grid(data)).unwrap();
            for w in [320.0, 720.0] {
                let s = c.draw(w, None, 11.0);
                for it in &s.items {
                    if let Shape::Rect { x, y, w: rw, h, .. } = it.shape {
                        assert!(x >= -0.5 && x + rw <= w + 0.5 && y >= -0.5 && y + h <= s.h + 0.5, "{ty:?} {it:?}");
                    }
                }
            }
        }
    }
}
