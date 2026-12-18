//! One data file as the frames of one animated chart. A column says which
//! frame each row belongs to. Every frame becomes an ordinary chart that
//! draws only its own rows on scales computed from all of them.

use crate::chart::{self, Chart, ChartSpec, ChartType, XKind};
use crate::data::{number, Grid};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// An animation, written by hand or made from a column, holds this many.
pub const MAX_FRAMES: usize = 60;
/// Every frame draws a slot for each category of each series and spells out
/// their names, so a small file could ask for a very large page.
const MAX_SLOTS: usize = 200_000;
const MAX_NAMES: usize = 2_000_000;

/// The columns that split a file into frames.
#[derive(Debug, Clone, Default)]
pub struct FrameSpec {
    pub frame: String,
    pub id: Option<String>,
    /// A column of titles, or a template with `{}` where the value goes.
    pub title: Option<String>,
    /// Marks move between frames, so it matters which point is which.
    pub morph: bool,
}

#[derive(Debug)]
pub struct Framed {
    /// A title and a chart for each frame, in playing order.
    pub frames: Vec<(String, Chart)>,
    pub warning: Option<String>,
}

/// A problem, and the option it is about (empty for the chart as a whole).
pub type Problem = (&'static str, String);

/// Split the grid into one chart per value of the frame column.
pub fn split(mut spec: ChartSpec, by: &FrameSpec, grid: &Grid) -> Result<Framed, Problem> {
    use ChartType::*;
    // Named one by one, so a new chart type is refused until someone has
    // looked at how its frames share their scales.
    if !matches!(spec.ty, Line | Scatter | Bar | Dot | Histogram | Heatmap) {
        return Err(("frame", format!("a {} cannot be split into frames", spec.ty.word().to_lowercase())));
    }
    grid.check_names().map_err(|e| ("", e))?;
    let col = |opt: &'static str, name: &str| -> Result<usize, Problem> {
        grid.col(name).ok_or_else(|| {
            let hint = match crate::diag::suggest(name, grid.cols.iter().map(String::as_str)) {
                Some(n) => format!("did you mean `{n}`?"),
                None => format!("the columns are {}", grid.cols.join(", ")),
            };
            (opt, format!("the data has no column `{name}`; {hint}"))
        })
    };
    let fi = col("frame", &by.frame)?;
    let ii = by.id.as_deref().map(|c| col("id", c)).transpose()?;
    let ti = match by.title.as_deref() {
        Some(t) if !t.contains("{}") => Some(col("frame-title", t).map_err(|(o, e)| (o, format!("{e}. A title can also be a pattern such as \"Day {{}}\"")))?),
        _ => None,
    };
    spec.aside = [Some(fi), ii, ti].into_iter().flatten().map(|c| grid.cols[c].clone()).collect();
    let empty = |s: &str| s.is_empty() || s == "NA";

    // The rows of each frame.
    let mut at: HashMap<&str, usize> = HashMap::new();
    let mut split: Vec<(&str, Vec<usize>)> = vec![];
    for (r, row) in grid.rows.iter().enumerate() {
        let v = row[fi].as_str();
        if empty(v) {
            return Err(("frame", format!("row {} has no value in `{}`, so it belongs to no frame", r + 1, by.frame)));
        }
        let k = *at.entry(v).or_insert_with(|| {
            split.push((v, vec![]));
            split.len() - 1
        });
        split[k].1.push(r);
        if split.len() > MAX_FRAMES {
            return Err(("frame", format!("`{}` has more than {MAX_FRAMES} different values, and an animation holds at most {MAX_FRAMES} frames", by.frame)));
        }
    }
    if split.len() < 2 {
        return Err(("frame", format!("an animation needs at least two frames, and `{}` has {} different value{}", by.frame, split.len(), if split.len() == 1 { "" } else { "s" })));
    }
    // Numbers and dates play in rising order, whatever order the rows are in.
    for read in [number as fn(&str) -> Option<f64>, chart::date] {
        if split.iter().all(|(v, _)| read(v).is_some()) {
            split.sort_by(|a, b| read(a.0).unwrap().total_cmp(&read(b.0).unwrap()));
            break;
        }
    }

    if let (None, Some(t)) = (ti, by.title.as_deref()) {
        let n = t.matches("{}").count();
        if split.iter().map(|(v, _)| t.len() + n * v.len()).sum::<usize>() > MAX_NAMES {
            return Err(("frame-title", "the frame titles are too long".into()));
        }
    }
    let titles = split
        .iter()
        .map(|(v, rows)| match (ti, by.title.as_deref()) {
            (Some(c), _) => {
                let mut found = rows.iter().map(|r| grid.rows[*r][c].as_str()).filter(|t| !t.is_empty());
                let first = found.next().unwrap_or(v);
                match found.find(|t| *t != first) {
                    Some(other) => Err(("frame-title", format!("frame \"{v}\" has two titles, \"{first}\" and \"{other}\"; give all its rows the same one"))),
                    None => Ok(first.to_string()),
                }
            }
            (None, Some(t)) => Ok(t.replace("{}", v)),
            (None, None) => Ok(v.to_string()),
        })
        .collect::<Result<Vec<String>, Problem>>()?;

    // A number for each id. Marks carry the number, not the id.
    let mut ids: Vec<usize> = vec![];
    let mut roams = false;
    if let (Some(c), Some(name)) = (ii, &by.id) {
        if !matches!(spec.ty, Line | Scatter) {
            return Err(("id", format!("id= works with line and scatter charts; a {} matches its marks by category and series", spec.ty.word().to_lowercase())));
        }
        let si = spec.series.as_deref().map(|s| col("", s)).transpose()?;
        let mut numbers: HashMap<&str, usize> = HashMap::new();
        let (mut in_series, mut in_frame) = (HashMap::new(), HashSet::new());
        roams = spec.ty == Scatter;
        for (r, row) in grid.rows.iter().enumerate() {
            let v = row[c].as_str();
            if empty(v) {
                return Err(("id", format!("row {} has no value in `{name}`, so its point cannot be followed", r + 1)));
            }
            let s = si.map_or("", |s| row[s].as_str());
            if let Some(first) = in_series.insert((row[fi].as_str(), s, v), r) {
                let whose = if s.is_empty() { String::new() } else { format!(" in series \"{s}\"") };
                return Err(("id", format!("rows {} and {} both have `{name}` \"{v}\"{whose} in frame \"{}\"; an id names one point", first + 1, r + 1, row[fi])));
            }
            roams &= in_frame.insert((row[fi].as_str(), v));
            let next = numbers.len();
            ids.push(*numbers.entry(v).or_insert(next));
        }
    }

    let mut charts: Vec<Chart> = vec![];
    for (v, rows) in &split {
        let c = chart::assemble(spec.clone(), grid, rows).map_err(|e| ("", format!("{e} (frame \"{v}\")")))?;
        if charts.is_empty() {
            let cats = if c.kind == XKind::Category { c.cats.len().max(1) } else { 1 };
            let names: usize = c.series.iter().map(|s| &s.name).chain(&c.cats).map(String::len).sum();
            if c.series.len() * cats * split.len() > MAX_SLOTS || names * split.len() > MAX_NAMES {
                return Err(("frame", format!("{} frames of {} series and {cats} categories is too much to draw; aggregate the data before publishing", split.len(), c.series.len())));
            }
        }
        charts.push(c);
    }
    // With several value columns each row is a point in every one of them.
    roams &= charts[0].spec.y.len() == 1;
    let warning = if ii.is_some() { None } else { identify(&mut charts).filter(|_| by.morph) };
    for p in charts.iter_mut().flat_map(|c| &mut c.series).flat_map(|s| s.pts.iter_mut().flatten()) {
        if ii.is_some() {
            p.id = ids[p.id];
        }
    }

    let all = Arc::new(charts.iter().map(|c| c.series.clone()).collect::<Vec<_>>());
    for (c, (_, rows)) in charts.iter_mut().zip(&split) {
        c.frames = all.clone();
        c.roams = roams;
        c.grid = plotted(&c.spec, grid, rows);
    }
    Ok(Framed { frames: titles.into_iter().zip(charts).collect(), warning })
}

/// Number the points when the author named no id column: on a line by their
/// place on the x axis, and in a scatter plot by their order in the series.
/// Returns a warning when that cannot tell which point is which.
fn identify(charts: &mut [Chart]) -> Option<String> {
    let name = |c: &Chart, i: usize| c.series[i].name.clone();
    let ty = charts[0].spec.ty;
    if ty == ChartType::Line {
        let bits = |x: f64| (x + 0.0).to_bits();
        let mut place: HashMap<u64, usize> = HashMap::new();
        let mut twice = None;
        for c in charts.iter() {
            for (i, s) in c.series.iter().enumerate() {
                let mut seen = HashSet::new();
                for p in s.pts.iter().flatten() {
                    let next = place.len();
                    place.entry(bits(p.x)).or_insert(next);
                    if !seen.insert(bits(p.x)) {
                        twice = twice.or(Some(name(c, i)));
                    }
                }
            }
        }
        if twice.is_none() {
            for p in charts.iter_mut().flat_map(|c| &mut c.series).flat_map(|s| s.pts.iter_mut().flatten()) {
                p.id = place[&bits(p.x)];
            }
            return None;
        }
        number_rows(charts);
        return twice.map(|s| format!("`{s}` has several points at one place on the x axis, so it is not clear which point moves where"));
    }
    number_rows(charts);
    if ty != ChartType::Scatter {
        return None;
    }
    (0..charts[0].series.len()).find_map(|i| {
        let mut n = charts.iter().map(|c| c.series[i].pts.len()).filter(|n| *n > 0);
        let first = n.next()?;
        let other = n.find(|k| *k != first)?;
        Some(format!("`{}` has {first} rows in one frame and {other} in another, so it is not clear which point moves where", name(&charts[0], i)))
    })
}

fn number_rows(charts: &mut [Chart]) {
    for s in charts.iter_mut().flat_map(|c| &mut c.series) {
        for (k, p) in s.pts.iter_mut().enumerate() {
            if let Some(p) = p {
                p.id = k;
            }
        }
    }
}

/// The rows of one frame, with only the columns its chart draws.
fn plotted(spec: &ChartSpec, grid: &Grid, rows: &[usize]) -> Grid {
    let ys: std::collections::HashSet<&String> = spec.y.iter().collect();
    let used = |c: &&String| **c == spec.x || ys.contains(*c) || [&spec.series, &spec.low, &spec.high].into_iter().flatten().any(|u| u == *c);
    let keep: Vec<usize> = (0..grid.cols.len()).filter(|i| used(&&grid.cols[*i])).collect();
    let take = |row: &[String]| keep.iter().map(|i| row[*i].clone()).collect::<Vec<_>>();
    Grid { cols: take(&grid.cols), rows: rows.iter().map(|r| take(&grid.rows[*r])).collect() }
}
