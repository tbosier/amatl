//! PowerPoint output. Placeholder until the native writer lands in this branch.

use amatl_core::diag::Diagnostic;
use amatl_core::ir::Document;

pub fn pptx(_doc: &Document) -> Result<(Vec<u8>, Vec<Diagnostic>), String> {
    Err("PowerPoint output is not built yet".into())
}
