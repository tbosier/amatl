//! Tables and CSV. Cells are data, never markup or formulas.

use crate::ir::{plain, Inline};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub head: Vec<Vec<Inline>>,
    pub rows: Vec<Vec<Vec<Inline>>>,
    pub align: Vec<Align>,
}

/// A rectangular block of text cells with named columns.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Grid {
    pub cols: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

pub const MAX_CELLS: usize = 200_000;

impl Grid {
    /// Every column needs its own name, or a chart could plot one column
    /// twice and drop another.
    pub fn check_names(&self) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        for c in &self.cols {
            if c.is_empty() {
                return Err("a column has no name; give each column a name in the header row".into());
            }
            if !seen.insert(c.as_str()) {
                return Err(format!("the column name `{c}` appears twice; give each column its own name"));
            }
        }
        Ok(())
    }

    pub fn from_csv(bytes: &[u8]) -> Result<Grid, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "the file is not UTF-8 text".to_string())?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut r = csv::ReaderBuilder::new().trim(csv::Trim::All).flexible(false).from_reader(text.as_bytes());
        let cols: Vec<String> = r.headers().map_err(|e| e.to_string())?.iter().map(str::to_string).collect();
        if cols.is_empty() || cols.iter().all(String::is_empty) {
            return Err("the file has no header row".into());
        }
        let mut rows = vec![];
        for rec in r.records() {
            let rec = rec.map_err(|e| e.to_string())?;
            rows.push(rec.iter().map(str::to_string).collect::<Vec<_>>());
            if rows.len() * cols.len() > MAX_CELLS {
                return Err(format!("the file has more than {MAX_CELLS} cells; summarize it before publishing"));
            }
        }
        Ok(Grid { cols, rows })
    }

    pub fn from_table(t: &Table) -> Grid {
        Grid {
            cols: t.head.iter().map(|c| plain(c).trim().to_string()).collect(),
            rows: t.rows.iter().map(|r| r.iter().map(|c| plain(c).trim().to_string()).collect()).collect(),
        }
    }

    pub fn to_table(&self) -> Table {
        let align = (0..self.cols.len())
            .map(|i| {
                let mut any = false;
                let numeric = self.rows.iter().filter(|r| !r[i].is_empty()).all(|r| {
                    any = true;
                    number(&r[i]).is_some()
                });
                if any && numeric {
                    Align::Right
                } else {
                    Align::Left
                }
            })
            .collect();
        let cell = |s: &String| vec![Inline::Text(s.clone())];
        Table {
            head: self.cols.iter().map(cell).collect(),
            rows: self.rows.iter().map(|r| r.iter().map(cell).collect()).collect(),
            align,
        }
    }

    /// The grid with only the columns `want` accepts, in their own order.
    pub fn keep(self, want: impl Fn(&String) -> bool) -> Grid {
        let on: Vec<bool> = self.cols.iter().map(want).collect();
        let pick = |r: Vec<String>| r.into_iter().zip(&on).filter(|(_, k)| **k).map(|(c, _)| c).collect();
        Grid { cols: pick(self.cols), rows: self.rows.into_iter().map(pick).collect() }
    }

    pub fn col(&self, name: &str) -> Option<usize> {
        self.cols.iter().position(|c| c == name)
    }
}

/// Read a number the way people write them: `1,200`, `-3.5`, `12%`, `$4.2`.
pub fn number(s: &str) -> Option<f64> {
    let t = s.trim().replace('\u{2212}', "-");
    let t = t.trim_end_matches('%').trim_start_matches('+');
    let (neg, t) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t),
    };
    let t = t.trim_start_matches(['$', '€', '£']);
    // A comma is only a thousands separator: 1,250 is a number, but 1,25
    // (a decimal comma) is not, rather than silently becoming 125.
    let t = if t.contains(',') {
        let (int, frac) = t.split_once('.').unwrap_or((t, ""));
        if frac.contains(',') {
            return None;
        }
        let groups: Vec<&str> = int.split(',').collect();
        let ok = (1..=3).contains(&groups[0].len()) && groups[1..].iter().all(|g| g.len() == 3) && int.chars().all(|c| c.is_ascii_digit() || c == ',');
        if !ok {
            return None;
        }
        t.replace(',', "")
    } else {
        t.to_string()
    };
    if t.is_empty() || !t.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let v: f64 = t.parse().ok()?;
    v.is_finite().then_some(if neg { -v } else { v })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(number("1,200"), Some(1200.0));
        assert_eq!(number("12,345,678.5"), Some(12345678.5));
        assert_eq!(number("1,25"), None);
        assert_eq!(number("12,34"), None);
        assert_eq!(number("1.234,56"), None);
        assert_eq!(number("1,234.5,6"), None);
        assert_eq!(number("−3.5"), Some(-3.5));
        assert_eq!(number("12%"), Some(12.0));
        assert_eq!(number("-$4"), Some(-4.0));
        for t in ["", "abc", "nan", "inf", "=1+1", "-", "1e999"] {
            assert_eq!(number(t), None, "{t}");
        }
    }

    #[test]
    fn every_column_needs_its_own_name() {
        for csv in ["x,a,a\n1,2,3\n", "x,,\n1,10,90\n", "x,\n1,2\n"] {
            assert!(Grid::from_csv(csv.as_bytes()).unwrap().check_names().is_err(), "{csv:?}");
        }
        assert!(Grid::from_csv(b"x,a,b\n1,2,3\n").unwrap().check_names().is_ok());
    }

    #[test]
    fn ragged_csv_is_an_error() {
        assert!(Grid::from_csv(b"a,b\n1,2\n3\n").is_err());
        assert!(Grid::from_csv(&[0xff, 0xfe]).is_err());
    }
}
