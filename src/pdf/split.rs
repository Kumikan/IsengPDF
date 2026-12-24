use crate::pdf::extract::{build_pdf_from_sources, MergeSource};
use crate::utils::files::unique_output_path;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn split_pdf_groups(
    input_pdf: &Path,
    groups: &[Vec<u32>],
    output_dir: &Path,
) -> Result<Vec<PathBuf>> {
    let stem = input_pdf
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "split".to_string());

    let mut generated = Vec::with_capacity(groups.len());
    for (idx, pages) in groups.iter().enumerate() {
        let part_stem = format!("{}_part{:03}", stem, idx + 1);
        let out_file = unique_output_path(output_dir, &part_stem, "pdf");
        let src = MergeSource {
            path: input_pdf.to_path_buf(),
            pages: pages.clone(),
        };
        build_pdf_from_sources(&[src], &out_file)?;
        generated.push(out_file);
    }
    Ok(generated)
}
