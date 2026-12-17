//! Amatl core: source text to a checked semantic document.
//!
//! Nothing in this crate runs author code, reaches the network or reads a
//! file except through a [`assets::Loader`].

pub mod assets;
pub mod chart;
pub mod cite;
pub mod data;
pub mod diag;
pub mod diagram;
pub mod esc;
pub mod fonts;
pub mod frames;
pub mod ir;
pub mod math;
pub mod meta;
pub mod parse;
pub mod resolve;
pub mod scene;
pub mod theme;

pub use diag::{Diagnostic, Diags, Severity};
pub use ir::Document;

/// Parse and resolve a document.
pub fn compile(text: &str, loader: &dyn assets::Loader, theme: Option<&str>, diags: &Diags) -> Document {
    let mut doc = parse::document(text, loader, theme, diags);
    resolve::resolve(&mut doc, loader, diags);
    doc
}
