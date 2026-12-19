//! The semantic document model. Backends read this and nothing else.

use crate::data::Table;
use crate::diag::Span;
use crate::math::Math;
use crate::meta::Meta;
use crate::scene::Scene;
use std::collections::BTreeMap;

pub const IR_VERSION: u32 = 1;

#[derive(Debug, Clone)]
pub struct Document {
    pub meta: Meta,
    pub blocks: Vec<Block>,
    /// Deck mode only. `blocks` is empty then.
    pub slides: Vec<Slide>,
    pub footnotes: BTreeMap<String, Footnote>,
    /// Footnote labels in order of first use.
    pub footnote_order: Vec<String>,
    pub bibliography: Vec<BibItem>,
    pub labels: BTreeMap<String, Label>,
    /// True when numeric citations should align the first field.
    pub numeric_citations: bool,
    /// `@word` written in prose without brackets, with where it sits. The
    /// resolver warns when the word is a citation key.
    pub bare_at: Vec<(String, crate::diag::Span)>,
    /// Targets of Markdown links within the page, such as `[x](#eq:a)`,
    /// with where each link sits.
    pub anchor_links: Vec<(String, crate::diag::Span)>,
}

#[derive(Debug, Clone)]
pub struct Label {
    pub kind: LabelKind,
    pub number: String,
    pub span: Span,
    /// A heading's text, printed by references to a section with no number.
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelKind {
    Section,
    Slide,
    Appendix,
    Figure,
    Table,
    Equation,
    Theorem(TheoremKind),
}

impl LabelKind {
    pub fn word(self) -> &'static str {
        match self {
            LabelKind::Section => "Section",
            LabelKind::Slide => "Slide",
            LabelKind::Appendix => "Appendix",
            LabelKind::Figure => "Figure",
            LabelKind::Table => "Table",
            LabelKind::Equation => "Equation",
            LabelKind::Theorem(k) => k.word(),
        }
    }
    /// Text a cross-reference shows.
    pub fn refer(self, number: &str) -> String {
        match self {
            LabelKind::Equation => format!("Equation ({number})"),
            k => format!("{} {number}", k.word()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Footnote {
    pub body: Vec<Block>,
    pub span: Span,
    pub number: usize,
}

#[derive(Debug, Clone)]
pub struct BibItem {
    pub key: String,
    pub first_field: Vec<Inline>,
    pub content: Vec<Inline>,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub span: Span,
    pub id: Option<String>,
    pub kind: BlockKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TheoremKind {
    Theorem,
    Lemma,
    Proposition,
    Corollary,
    Definition,
    Example,
    Remark,
    Proof,
}

impl TheoremKind {
    pub fn word(self) -> &'static str {
        match self {
            TheoremKind::Theorem => "Theorem",
            TheoremKind::Lemma => "Lemma",
            TheoremKind::Proposition => "Proposition",
            TheoremKind::Corollary => "Corollary",
            TheoremKind::Definition => "Definition",
            TheoremKind::Example => "Example",
            TheoremKind::Remark => "Remark",
            TheoremKind::Proof => "Proof",
        }
    }
    pub fn italic_body(self) -> bool {
        matches!(
            self,
            TheoremKind::Theorem | TheoremKind::Lemma | TheoremKind::Proposition | TheoremKind::Corollary
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalloutKind {
    Note,
    Warning,
    Insight,
}

impl CalloutKind {
    pub fn word(self) -> &'static str {
        match self {
            CalloutKind::Note => "Note",
            CalloutKind::Warning => "Warning",
            CalloutKind::Insight => "Insight",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    None,
    Fade,
    Slide,
    Highlight,
    /// Matching elements travel between frames.
    Morph,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintPolicy {
    All,
    Final,
}

#[derive(Debug, Clone)]
pub struct Frame {
    pub title: String,
    pub blocks: Vec<Block>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ListItem {
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone)]
pub struct Asset {
    /// Path as written, relative to the document.
    pub path: String,
    pub format: AssetFormat,
    pub bytes: std::sync::Arc<Vec<u8>>,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetFormat {
    Png,
    Jpeg,
    Svg,
}

impl AssetFormat {
    pub fn mime(self) -> &'static str {
        match self {
            AssetFormat::Png => "image/png",
            AssetFormat::Jpeg => "image/jpeg",
            AssetFormat::Svg => "image/svg+xml",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            AssetFormat::Png => "png",
            AssetFormat::Jpeg => "jpeg",
            AssetFormat::Svg => "svg",
        }
    }
}

/// A chart or diagram. Backends draw it at the size they need.
#[derive(Debug, Clone)]
pub struct Visual {
    pub chart: Option<crate::chart::Chart>,
    pub diagram: Option<crate::diagram::DiagramSpec>,
    /// Unique per document, used for element ids.
    pub uid: usize,
}

impl Visual {
    /// Draw at a width, with labels at `size`, both in the same units.
    pub fn draw(&self, w: f64, h: Option<f64>, size: f64) -> Scene {
        match (&self.chart, &self.diagram) {
            (Some(c), _) => c.draw(w, h, size),
            (None, Some(d)) => d.draw(w, size),
            (None, None) => Scene::default(),
        }
    }
    /// The plotted columns of a chart's data, for companion tables.
    pub fn data(&self) -> Option<Table> {
        self.chart.as_ref().map(|c| c.grid.to_table())
    }
    pub fn describe(&self) -> String {
        match (&self.chart, &self.diagram) {
            (Some(c), _) => c.describe(),
            (None, Some(d)) => d.describe(),
            _ => String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum BlockKind {
    /// `unnumbered` comes from `{-}` or `{.unnumbered}` after the heading.
    Heading { level: u8, text: Vec<Inline>, number: Option<String>, layout: Option<String>, appendix: bool, unnumbered: bool },
    Para(Vec<Inline>),
    List { start: Option<u64>, items: Vec<ListItem> },
    Quote(Vec<Block>),
    Code { lang: String, text: String },
    Math { math: Math, number: Option<String> },
    Image { asset: Asset, alt: String, caption: Vec<Inline>, number: Option<String>, width: Option<f64> },
    /// A figure around other visual blocks.
    Figure { body: Vec<Block>, caption: Vec<Inline>, alt: String, number: Option<String> },
    Table { table: Table, caption: Vec<Inline>, number: Option<String> },
    Visual { visual: Box<Visual>, caption: Vec<Inline>, number: Option<String> },
    Theorem { kind: TheoremKind, title: Vec<Inline>, body: Vec<Block>, number: Option<String> },
    Callout { kind: CalloutKind, title: Vec<Inline>, body: Vec<Block> },
    Abstract(Vec<Block>),
    Animation {
        title: String,
        caption: Vec<Inline>,
        frames: Vec<Frame>,
        transition: Transition,
        duration_ms: u32,
        autoplay: bool,
        hold_ms: u32,
        print: PrintPolicy,
        number: Option<String>,
        uid: usize,
    },
    Reveal(Vec<Block>),
    Columns { ratio: Vec<f64>, cols: Vec<Vec<Block>> },
    Notes(Vec<Block>),
    Bibliography,
    AppendixStart,
    PageBreak,
    Rule,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Text(String),
    Emph(Vec<Inline>),
    Strong(Vec<Inline>),
    Strike(Vec<Inline>),
    Sup(Vec<Inline>),
    SmallCaps(Vec<Inline>),
    /// A plain run that groups other inlines.
    Span(Vec<Inline>),
    Code(String),
    Math(Math),
    Link { href: String, body: Vec<Inline> },
    /// Link to a label inside the document.
    Ref { target: String, text: String },
    /// Unresolved bracket reference, replaced during resolution.
    Pending { raw: String, span: Span },
    /// Resolved citation. `keys` are bibliography keys.
    Cite { keys: Vec<String>, body: Vec<Inline> },
    Footnote { label: String, number: usize },
    Image { asset: Box<AssetRef>, alt: String },
    SoftBreak,
    HardBreak,
}

#[derive(Debug, Clone)]
pub struct AssetRef(pub Asset);

impl PartialEq for AssetRef {
    fn eq(&self, o: &Self) -> bool {
        self.0.path == o.0.path
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlideLayout {
    Title,
    Section,
    Content,
    Statement,
    Figure,
}

#[derive(Debug, Clone)]
pub struct Slide {
    pub title: Vec<Inline>,
    pub layout: SlideLayout,
    pub blocks: Vec<Block>,
    pub notes: Vec<Block>,
    pub span: Span,
    pub id: Option<String>,
    /// 1-based number shown to the audience.
    pub number: usize,
}

/// Plain text of inline content, for titles, alt text and outlines.
pub fn plain(inl: &[Inline]) -> String {
    let mut s = String::new();
    for i in inl {
        match i {
            Inline::Text(t) | Inline::Code(t) => s += t,
            Inline::Emph(b) | Inline::Strong(b) | Inline::Strike(b) | Inline::Sup(b) | Inline::SmallCaps(b) | Inline::Span(b) => {
                s += &plain(b)
            }
            Inline::Math(m) => s += &m.plain(),
            Inline::Link { body, .. } | Inline::Cite { body, .. } => s += &plain(body),
            Inline::Ref { text, .. } => s += text,
            Inline::Pending { raw, .. } => s += raw,
            Inline::Footnote { .. } => {}
            Inline::Image { alt, .. } => s += alt,
            Inline::SoftBreak | Inline::HardBreak => s.push(' '),
        }
    }
    s
}

/// Visit every block, depth first, including nested ones.
pub fn walk<'a>(blocks: &'a [Block], f: &mut dyn FnMut(&'a Block)) {
    for b in blocks {
        f(b);
        match &b.kind {
            BlockKind::Quote(v) | BlockKind::Abstract(v) | BlockKind::Reveal(v) | BlockKind::Notes(v) => walk(v, f),
            BlockKind::Theorem { body, .. } | BlockKind::Callout { body, .. } | BlockKind::Figure { body, .. } => {
                walk(body, f)
            }
            BlockKind::List { items, .. } => items.iter().for_each(|i| walk(&i.blocks, f)),
            BlockKind::Columns { cols, .. } => cols.iter().for_each(|c| walk(c, f)),
            BlockKind::Animation { frames, .. } => frames.iter().for_each(|fr| walk(&fr.blocks, f)),
            _ => {}
        }
    }
}

pub fn walk_mut(blocks: &mut [Block], f: &mut dyn FnMut(&mut Block)) {
    for b in blocks {
        f(b);
        match &mut b.kind {
            BlockKind::Quote(v) | BlockKind::Abstract(v) | BlockKind::Reveal(v) | BlockKind::Notes(v) => {
                walk_mut(v, f)
            }
            BlockKind::Theorem { body, .. } | BlockKind::Callout { body, .. } | BlockKind::Figure { body, .. } => {
                walk_mut(body, f)
            }
            BlockKind::List { items, .. } => items.iter_mut().for_each(|i| walk_mut(&mut i.blocks, f)),
            BlockKind::Columns { cols, .. } => cols.iter_mut().for_each(|c| walk_mut(c, f)),
            BlockKind::Animation { frames, .. } => frames.iter_mut().for_each(|fr| walk_mut(&mut fr.blocks, f)),
            _ => {}
        }
    }
}

/// The inline runs a block owns directly.
pub fn inlines_mut(b: &mut Block) -> Vec<&mut Vec<Inline>> {
    match &mut b.kind {
        BlockKind::Heading { text, .. } => vec![text],
        BlockKind::Para(t) => vec![t],
        BlockKind::Image { caption, .. }
        | BlockKind::Figure { caption, .. }
        | BlockKind::Visual { caption, .. }
        | BlockKind::Animation { caption, .. } => vec![caption],
        BlockKind::Table { table, caption, .. } => {
            let mut v: Vec<&mut Vec<Inline>> = vec![caption];
            v.extend(table.head.iter_mut());
            v.extend(table.rows.iter_mut().flatten());
            v
        }
        BlockKind::Theorem { title, .. } | BlockKind::Callout { title, .. } => vec![title],
        _ => vec![],
    }
}

/// Visit inline nodes, depth first, allowing replacement.
pub fn walk_inlines_mut(v: &mut [Inline], f: &mut dyn FnMut(&mut Inline)) {
    for i in v {
        f(i);
        match i {
            Inline::Emph(b) | Inline::Strong(b) | Inline::Strike(b) | Inline::Sup(b) | Inline::SmallCaps(b) | Inline::Span(b) => {
                walk_inlines_mut(b, f)
            }
            Inline::Link { body, .. } | Inline::Cite { body, .. } => walk_inlines_mut(body, f),
            _ => {}
        }
    }
}
