use crate::pdf::extract::{build_pdf_from_sources, MergeSource};
use anyhow::Result;
use std::path::Path;

pub fn merge_pdfs(sources: &[MergeSource], output_path: &Path) -> Result<()> {
    build_pdf_from_sources(sources, output_path)
}
