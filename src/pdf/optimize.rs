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
    tmp.persist_noclobber(output_path)?;

    let after_size = std::fs::metadata(output_path)?.len();
    Ok((before_size, after_size))
}

use lopdf::{Object, Stream};
use std::sync::atomic::{AtomicBool, Ordering};

fn smaller(s: &Stream, q: u8) -> Option<Vec<u8>> {
    use image::{codecs::jpeg::JpegEncoder, DynamicImage, GrayImage, RgbImage};
    let d = &s.dict;
    let name = |key: &[u8]| d.get(key).ok()?.as_name().ok();
    if name(b"Subtype")? != b"Image"
        || d.get(b"BitsPerComponent").ok()?.as_i64().ok()? != 8
        || [
            "Decode",
            "DecodeParms",
            "SMask",
            "Mask",
            "ImageMask",
            "F",
            "SMaskInData",
        ]
        .iter()
        .any(|k| d.has(k.as_bytes()))
    {
        return None;
    }
    let gray = match name(b"ColorSpace")? {
        b"DeviceRGB" => false,
        b"DeviceGray" => true,
        _ => return None,
    };
    let dim = |k: &[u8]| u32::try_from(d.get(k).ok()?.as_i64().ok()?).ok();
    let (w, h) = (dim(b"Width")?, dim(b"Height")?);
    if !(65536..=40000000).contains(&(u64::from(w) * u64::from(h))) {
        return None;
    }
    let img = match name(b"Filter") {
        Some(b"DCTDecode") => {
            image::load_from_memory_with_format(&s.content, image::ImageFormat::Jpeg).ok()?
        }
        Some(b"FlateDecode") | None => {
            let raw = if d.has(b"Filter") {
                s.decompressed_content().ok()?
            } else {
                s.content.clone()
            };
            if gray {
                DynamicImage::ImageLuma8(GrayImage::from_raw(w, h, raw)?)
            } else {
                DynamicImage::ImageRgb8(RgbImage::from_raw(w, h, raw)?)
            }
        }
        _ => return None,
    };
    if img.width() != w
        || img.height() != h
        || img.color().channel_count() != if gray { 1 } else { 3 }
    {
        return None;
    }
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, q)
        .encode_image(&img)
        .ok()?;
    (bytes.len() < s.content.len()).then_some(bytes)
}

pub fn shrink_images(input: &Path, out: &Path, q: u8, cancel: &AtomicBool) -> Result<(u64, u64)> {
    let before = input.metadata()?.len();
    let mut doc = Document::load(input)?;
    anyhow::ensure!(!doc.is_encrypted(), "PDF terkunci.");
    let mut changed = false;
    for obj in doc.objects.values_mut() {
        anyhow::ensure!(!cancel.load(Ordering::Relaxed), "Dibatalkan.");
        if let Object::Stream(s) = obj {
            if let Some(jpeg) = smaller(s, q) {
                s.set_content(jpeg);
                s.dict.set("Filter", "DCTDecode");
                changed = true;
            }
        }
    }
    anyhow::ensure!(
        changed,
        "Tidak ada gambar yang bisa diperkecil. Salinan tidak dibuat."
    );
    let mut tmp = tempfile::NamedTempFile::new_in(out.parent().unwrap_or(Path::new(".")))?;
    doc.save_to(&mut tmp)?;
    let after = tmp.as_file().metadata()?.len();
    anyhow::ensure!(
        after < before,
        "Ukuran tidak berkurang. Salinan tidak dibuat."
    );
    anyhow::ensure!(!cancel.load(Ordering::Relaxed), "Dibatalkan.");
    tmp.persist_noclobber(out)?;
    Ok((before, after))
}
