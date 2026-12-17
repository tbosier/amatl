//! The slide plan shared by the web deck, the slide PDF and PowerPoint: how
//! tall each chart may be so that it fits on its slide with the title and the
//! text around it. Sizes are slide units (the slide is 960 by 540).

use amatl_core::fonts::{wrap, Font};
use amatl_core::ir::*;
use std::collections::HashMap;

pub const SLIDE_H: f64 = 540.0;
pub const TOP: f64 = 52.0;
pub const BOTTOM: f64 = 58.0;
pub const BODY: f64 = 26.0;
pub const GAP: f64 = 18.0;
/// Charts never get shorter than this; below it the slide overflows and the
/// author is told.
pub const MIN_CHART: f64 = 140.0;

fn lines(text: &str, font: Font, size: f64, width: f64) -> f64 {
    wrap(text, font, size, width * 0.965).len() as f64
}

fn title_h(s: &Slide, width: f64) -> f64 {
    if s.title.is_empty() {
        return 0.0;
    }
    let size = if s.layout == SlideLayout::Figure { 28.0 } else { 40.0 };
    let below = if s.layout == SlideLayout::Figure { 14.0 } else { 28.0 };
    lines(&plain(&s.title), Font::Display, size, width) * size * 1.1 + below
}

/// Height of the text-like part of a block (zero for charts, which are what
/// we are solving for), and the number of charts in it with their captions.
fn measure(b: &Block, width: f64) -> (f64, usize, f64) {
    let line = BODY * 1.28;
    let cap = |c: &[Inline], n: &Option<String>| {
        if c.is_empty() && n.is_none() {
            0.0
        } else {
            lines(&plain(c), Font::Sans, 17.0, width) * 17.0 * 1.28 + 8.0
        }
    };
    match &b.kind {
        BlockKind::Para(v) => (lines(&plain(v), Font::Sans, BODY, width) * line + GAP, 0, 0.0),
        BlockKind::Heading { text, .. } => (lines(&plain(text), Font::SansSemi, BODY, width) * line + GAP, 0, 0.0),
        BlockKind::List { items, .. } => {
            let mut h = GAP;
            for it in items {
                for x in &it.blocks {
                    h += measure(x, width - BODY * 1.1).0 - GAP + BODY * 0.3;
                }
            }
            (h, 0, 0.0)
        }
        BlockKind::Quote(v) | BlockKind::Abstract(v) | BlockKind::Reveal(v) => sum(v, width),
        BlockKind::Theorem { body, .. } | BlockKind::Callout { body, .. } => {
            let (h, n, c) = sum(body, width - 36.0);
            (h + BODY * 1.2 + 28.0, n, c)
        }
        BlockKind::Code { text, .. } => (text.lines().count() as f64 * BODY * 0.72 * 1.35 + 24.0 + GAP, 0, 0.0),
        BlockKind::Math { math, .. } if math.diagram().is_some() => {
            // As the slide writer sizes it, without the room for a number.
            let h = math.diagram().map_or(0.0, |c| {
                let d = crate::cd::drawing(c);
                d.h * (BODY * crate::cd::slide_scale(&d)).min(width / d.w.max(0.01))
            });
            (h + GAP, 0, 0.0)
        }
        BlockKind::Math { .. } => (BODY * 2.6 + GAP, 0, 0.0),
        BlockKind::Table { table, caption, number } => ((table.rows.len() + usize::from(!table.head.is_empty())) as f64 * 39.0 + GAP + cap(caption, number), 0, 0.0),
        BlockKind::Visual { visual, caption, number } => {
            if visual.chart.is_some() {
                (GAP - 10.0, 1, cap(caption, number))
            } else {
                (260.0 + cap(caption, number), 0, 0.0)
            }
        }
        BlockKind::Image { caption, number, .. } => (200.0 + cap(caption, number), 0, 0.0),
        BlockKind::Figure { body, caption, number, .. } => {
            let (h, n, c) = sum(body, width);
            (h, n, c + cap(caption, number))
        }
        BlockKind::Animation { frames, caption, number, .. } => {
            // Frames show one at a time; plan for the tallest.
            let mut best = (0.0, 0, 0.0);
            for f in frames {
                let m = sum(&f.blocks, width);
                if m.0 + m.2 > best.0 + best.2 || m.1 > best.1 {
                    best = m;
                }
            }
            (best.0 + 15.0 * 1.28 + 10.0, best.1, best.2 + cap(caption, number))
        }
        BlockKind::Columns { ratio, cols } => {
            let total: f64 = ratio.iter().sum::<f64>().max(0.001);
            let mut best = (0.0, 0, 0.0);
            for (k, c) in cols.iter().enumerate() {
                let w = (width - 32.0 * (cols.len() as f64 - 1.0)) * ratio.get(k).copied().unwrap_or(1.0) / total;
                let m = sum(c, w);
                if m.0 + m.2 > best.0 + best.2 {
                    best = m;
                }
            }
            (best.0 + GAP, best.1.max(cols.iter().map(|c| sum(c, width).1).max().unwrap_or(0)), best.2)
        }
        BlockKind::Bibliography => (0.0, 0, 0.0),
        _ => (0.0, 0, 0.0),
    }
}

fn sum(v: &[Block], width: f64) -> (f64, usize, f64) {
    let mut t = (0.0, 0, 0.0);
    for b in v {
        let m = measure(b, width);
        t.0 += m.0;
        t.1 += m.1;
        t.2 += m.2;
    }
    t
}

/// The tallest each chart may be, by visual uid, in slide units.
pub fn chart_caps(doc: &Document, slide_w: f64) -> HashMap<usize, f64> {
    let width = slide_w - 128.0;
    let mut out = HashMap::new();
    for s in &doc.slides {
        let room = SLIDE_H - TOP - BOTTOM - title_h(s, width);
        let (text, n, caps) = sum(&s.blocks, width);
        if n == 0 {
            continue;
        }
        let lone = s.blocks.len() == 1;
        let avail = room - text - caps - 8.0 * n as f64;
        let cap = if lone { avail } else { avail.min(330.0 * n as f64) };
        let each = (cap / n as f64).max(MIN_CHART);
        walk(&s.blocks, &mut |b| {
            if let BlockKind::Visual { visual, .. } = &b.kind {
                out.insert(visual.uid, each);
            }
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_shrinks_for_text_below_it() {
        let alone = crate::tests::doc("---\nkind: deck\n---\n\n# T\n\n::: chart {type=bar x=k y=v}\n| k | v |\n|---|---|\n| a | 1 |\n:::\n");
        let with_text = crate::tests::doc("---\nkind: deck\n---\n\n# T\n\n::: chart {type=bar x=k y=v}\n| k | v |\n|---|---|\n| a | 1 |\n:::\n\nOne sentence under the chart that takes a full line or more of the slide width here.\n");
        let a = *chart_caps(&alone, 960.0).values().next().unwrap();
        let b = *chart_caps(&with_text, 960.0).values().next().unwrap();
        assert!(b < a - 40.0, "{a} {b}");
        assert!(b + 124.0 + 2.0 * 33.3 <= 482.0 + 1.0, "{b}");
    }
}
