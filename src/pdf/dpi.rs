use crate::state::RasterFormat;
use anyhow::{Context, Result};
use image::codecs::jpeg::JpegEncoder;
use image::DynamicImage;
use lopdf::{Document, Object, Stream};
use pdfium_render::prelude::*;
use std::io::Cursor;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

pub fn is_pdfium_available() -> bool {
    bind_pdfium().is_ok()
}

pub(crate) fn bind_pdfium() -> Result<&'static Pdfium> {
    static ENGINE: std::sync::OnceLock<Result<Pdfium, String>> = std::sync::OnceLock::new();
    ENGINE
        .get_or_init(|| load_engine().map_err(|err| format!("{err:#}")))
        .as_ref()
        .map_err(|err| anyhow::anyhow!("{err}"))
}

fn load_engine() -> Result<Pdfium> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::io::Write;
    let bytes = include_bytes!("../../assets/pdfium.dll").as_slice();
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    let dir = std::path::PathBuf::from(
        std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA tidak tersedia")?,
    )
    .join("PDFToolkit")
    .join(format!("{:016x}", hash.finish()));
    std::fs::create_dir_all(&dir)?;
    let dll = dir.join("pdfium.dll");
    if !dll.exists() {
        let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
        temp.write_all(bytes)?;
        if let Err(err) = temp.persist_noclobber(&dll) {
            if err.error.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(err.error.into());
            }
        }
    }
    anyhow::ensure!(
        std::fs::read(&dll)?.as_slice() == bytes,
        "Isi cache PDFium berbeda: {}",
        dll.display()
    );
    let bindings = Pdfium::bind_to_library(&dll).map_err(|err| anyhow::anyhow!("PDFium: {err}"))?;
    Ok(Pdfium::new(bindings))
}

/// Mode A: Rasterize PDF -> PDF pada target DPI dengan mempertahankan ukuran fisik halaman (points).
pub fn rasterize_pdf_to_pdf<F>(
    input_path: &Path,
    output_path: &Path,
    pages: &[u32],
    target_dpi: u32,
    format: RasterFormat,
    jpeg_quality: u8,
    grayscale: bool,
    cancel_flag: &AtomicBool,
    mut on_page: F,
) -> Result<()>
where
    F: FnMut(usize, usize),
{
    let pdfium = bind_pdfium()?;
    let src_doc = pdfium
        .load_pdf_from_file(input_path, None)
        .map_err(|e| anyhow::anyhow!("PDFium gagal memuat file: {:?}", e))?;

    let mut out_doc = Document::with_version("1.7");
    let pages_id = out_doc.new_object_id();
    let mut kids = Vec::new();

    let total = pages.len();
    for (idx, &page_num) in pages.iter().enumerate() {
        if cancel_flag.load(Ordering::SeqCst) {
            anyhow::bail!("Operasi dibatalkan oleh pengguna.");
        }
        on_page(idx + 1, total);

        let page_idx = (page_num - 1) as u16;
        let page = src_doc
            .pages()
            .get(page_idx)
            .map_err(|e| anyhow::anyhow!("Halaman {} tidak valid: {:?}", page_num, e))?;

        let width_pts = page.width().value;
        let height_pts = page.height().value;

        let target_px_w = ((width_pts / 72.0) * target_dpi as f32).round().max(1.0) as i32;
        let target_px_h = ((height_pts / 72.0) * target_dpi as f32).round().max(1.0) as i32;

        anyhow::ensure!(
            i64::from(target_px_w) * i64::from(target_px_h) <= 100_000_000,
            "Resolusi terlalu tinggi. Kurangi DPI."
        );
        let render_cfg = PdfRenderConfig::new()
            .set_target_width(target_px_w)
            .set_target_height(target_px_h);

        let bitmap = page
            .render_with_config(&render_cfg)
            .map_err(|e| anyhow::anyhow!("Gagal render halaman {}: {:?}", page_num, e))?;

        let mut dyn_img = bitmap.as_image();
        if grayscale {
            dyn_img = DynamicImage::ImageLuma8(dyn_img.to_luma8());
        }

        kids.push(add_image_page(
            &mut out_doc,
            pages_id,
            &dyn_img,
            width_pts,
            height_pts,
            format,
            jpeg_quality,
            grayscale,
        )?);
    }
    save_image_pdf(out_doc, pages_id, kids, output_path)
}

pub(crate) fn add_image_page(
    out_doc: &mut Document,
    pages_id: lopdf::ObjectId,
    dyn_img: &DynamicImage,
    width_pts: f32,
    height_pts: f32,
    format: RasterFormat,
    jpeg_quality: u8,
    grayscale: bool,
) -> Result<Object> {
    let (img_bytes, filter_name, color_space, bpc) =
        encode_image_for_pdf(&dyn_img, format, jpeg_quality, grayscale)?;
    let img_w = dyn_img.width() as i64;
    let img_h = dyn_img.height() as i64;

    let mut img_dict = lopdf::Dictionary::new();
    img_dict.set("Type", Object::Name(b"XObject".to_vec()));
    img_dict.set("Subtype", Object::Name(b"Image".to_vec()));
    img_dict.set("Width", Object::Integer(img_w));
    img_dict.set("Height", Object::Integer(img_h));
    img_dict.set("ColorSpace", Object::Name(color_space));
    img_dict.set("BitsPerComponent", Object::Integer(bpc));
    if !filter_name.is_empty() {
        img_dict.set("Filter", Object::Name(filter_name));
    }

    let img_stream = Stream::new(img_dict, img_bytes);
    let img_id = out_doc.add_object(Object::Stream(img_stream));

    let content_ops = format!(
        "q\n{:.4} 0 0 {:.4} 0 0 cm\n/Im0 Do\nQ\n",
        width_pts, height_pts
    );
    let content_stream = Stream::new(lopdf::Dictionary::new(), content_ops.into_bytes());
    let content_id = out_doc.add_object(Object::Stream(content_stream));

    let mut xobj_dict = lopdf::Dictionary::new();
    xobj_dict.set("Im0", Object::Reference(img_id));
    let mut res_dict = lopdf::Dictionary::new();
    res_dict.set("XObject", Object::Dictionary(xobj_dict));

    let mut page_dict = lopdf::Dictionary::new();
    page_dict.set("Type", Object::Name(b"Page".to_vec()));
    page_dict.set("Parent", Object::Reference(pages_id));
    page_dict.set(
        "MediaBox",
        Object::Array(vec![
            Object::Real(0.0),
            Object::Real(0.0),
            Object::Real(width_pts),
            Object::Real(height_pts),
        ]),
    );
    page_dict.set("Resources", Object::Dictionary(res_dict));
    page_dict.set("Contents", Object::Reference(content_id));

    let new_page_id = out_doc.add_object(Object::Dictionary(page_dict));
    Ok(Object::Reference(new_page_id))
}
pub(crate) fn save_image_pdf(
    mut out_doc: Document,
    pages_id: lopdf::ObjectId,
    kids: Vec<Object>,
    output_path: &Path,
) -> Result<()> {
    let mut pages_dict = lopdf::Dictionary::new();
    pages_dict.set("Type", Object::Name(b"Pages".to_vec()));
    pages_dict.set("Kids", Object::Array(kids.clone()));
    pages_dict.set("Count", Object::Integer(kids.len() as i64));
    out_doc
        .objects
        .insert(pages_id, Object::Dictionary(pages_dict));

    let catalog_id = out_doc.new_object_id();
    let mut catalog_dict = lopdf::Dictionary::new();
    catalog_dict.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog_dict.set("Pages", Object::Reference(pages_id));
    out_doc
        .objects
        .insert(catalog_id, Object::Dictionary(catalog_dict));

    out_doc.trailer.set("Root", Object::Reference(catalog_id));

    let parent = output_path.parent().unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    out_doc.save_to(&mut tmp)?;
    tmp.persist_noclobber(output_path)
        .context("Gagal menyimpan output PDF")?;

    Ok(())
}

fn encode_image_for_pdf(
    img: &DynamicImage,
    format: RasterFormat,
    jpeg_quality: u8,
    grayscale: bool,
) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>, i64)> {
    let color_space = if grayscale {
        b"DeviceGray".to_vec()
    } else {
        b"DeviceRGB".to_vec()
    };

    match format {
        RasterFormat::Jpeg => {
            let mut buf = Cursor::new(Vec::new());
            let mut encoder = JpegEncoder::new_with_quality(&mut buf, jpeg_quality);
            if grayscale {
                let gray = img.to_luma8();
                encoder.encode(
                    gray.as_raw(),
                    gray.width(),
                    gray.height(),
                    image::ExtendedColorType::L8,
                )?;
            } else {
                let rgb = img.to_rgb8();
                encoder.encode(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    image::ExtendedColorType::Rgb8,
                )?;
            }
            Ok((buf.into_inner(), b"DCTDecode".to_vec(), color_space, 8))
        }
        RasterFormat::Png => {
            let raw = if grayscale {
                img.to_luma8().into_raw()
            } else {
                img.to_rgb8().into_raw()
            };
            let mut s = Stream::new(lopdf::Dictionary::new(), raw);
            s.compress()?;
            let filter = s
                .dict
                .get(b"Filter")
                .and_then(Object::as_name)
                .unwrap_or_default()
                .to_vec();
            Ok((s.content, filter, color_space, 8))
        }
    }
}

pub fn compress_to_limit(
    input: &Path,
    out: &Path,
    pages: &[u32],
    kb: u32,
    cancel: &AtomicBool,
    mut report: impl FnMut(usize, usize),
) -> Result<u64> {
    anyhow::ensure!(!pages.is_empty(), "Tidak ada halaman.");
    let tmp = tempfile::tempdir_in(out.parent().unwrap_or(Path::new(".")))?;
    let levels = [
        (200, 88),
        (150, 80),
        (120, 72),
        (96, 62),
        (72, 50),
        (54, 40),
        (36, 30),
    ];
    for (i, (dpi, q)) in levels.into_iter().enumerate() {
        report(i + 1, levels.len());
        let candidate = tmp.path().join("candidate.pdf");
        rasterize_pdf_to_pdf(
            input,
            &candidate,
            pages,
            dpi,
            RasterFormat::Jpeg,
            q,
            false,
            cancel,
            |_, _| {},
        )?;
        anyhow::ensure!(!cancel.load(Ordering::Relaxed), "Dibatalkan.");
        let size = candidate.metadata()?.len();
        if size <= u64::from(kb) * 1000 {
            let mut file = tempfile::NamedTempFile::new_in(out.parent().unwrap_or(Path::new(".")))?;
            std::io::copy(&mut std::fs::File::open(&candidate)?, &mut file)?;
            file.persist_noclobber(out)?;
            return Ok(size);
        }
        std::fs::remove_file(candidate)?;
    }
    anyhow::bail!("Batas {kb} KB belum tercapai. Coba ukuran lebih besar.")
}
