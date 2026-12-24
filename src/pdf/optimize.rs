use anyhow::{Context, Result};
use lopdf::Document;
use std::path::Path;

/// Lossless Optimization: menghapus objek tidak terpakai dan mengompresi stream PDF.
pub fn optimize_pdf_lossless(input_path: &Path, output_path: &Path) -> Result<(u64, u64)> {
    let before_size = std::fs::metadata(input_path)?.len();
    let mut doc = Document::load(input_path)
        .with_context(|| format!("Gagal membuka PDF: {}", input_path.display()))?;
    if doc.is_encrypted() {
        anyhow::bail!("PDF terenkripsi tidak dapat dioptimasi.");
    }

    doc.prune_objects();
    doc.delete_zero_length_streams();
    doc.compress();

    let parent = output_path.parent().unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    doc.save_to(&mut tmp)?;
    tmp.persist(output_path)?;

    let after_size = std::fs::metadata(output_path)?.len();
    Ok((before_size, after_size))
}
