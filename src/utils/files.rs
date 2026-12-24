use std::path::{Path, PathBuf};

/// Menghasilkan nama file unik jika file tujuan sudah ada (menghindari overwrite).
pub fn unique_output_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let candidate = dir.join(format!("{}.{}", stem, ext));
    if !candidate.exists() {
        return candidate;
    }
    for idx in 1..10_000 {
        let next = dir.join(format!("{}_{}.{}", stem, idx, ext));
        if !next.exists() {
            return next;
        }
    }
    dir.join(format!("{}_out.{}", stem, ext))
}

pub fn is_pdf_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

pub fn is_office_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "doc" | "docx" | "rtf" | "xls" | "xlsx" | "xlsm" | "ppt" | "pptx"
            )
        })
        .unwrap_or(false)
}
