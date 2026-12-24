use crate::{
    pdf::dpi::{add_image_page, bind_pdfium, save_image_pdf},
    state::{AppState, RasterFormat, WorkerMessage},
    utils::{
        files::{is_pdf_file, unique_output_path},
        jobs::spawn_worker,
        pages::parse_page_ranges,
    },
};
use anyhow::{ensure, Result};
use crossbeam_channel::Sender;
use eframe::egui;
use image::{DynamicImage, ImageFormat};
use pdfium_render::prelude::PdfRenderConfig;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub struct Images {
    to_pdf: bool,
    files: Vec<PathBuf>,
    pdf: Option<PathBuf>,
    range: String,
    jpeg: bool,
    dpi: u32,
}
impl Default for Images {
    fn default() -> Self {
        Self {
            to_pdf: true,
            files: vec![],
            pdf: None,
            range: String::new(),
            jpeg: false,
            dpi: 150,
        }
    }
}
impl Images {
    pub fn add_dropped(&mut self, paths: Vec<PathBuf>) {
        if self.to_pdf {
            self.files.extend(paths.into_iter().filter(|p| {
                p.extension().and_then(|s| s.to_str()).is_some_and(|s| {
                    ["jpg", "jpeg", "png"]
                        .iter()
                        .any(|ext| s.eq_ignore_ascii_case(ext))
                })
            }));
        } else if let Some(path) = paths.into_iter().find(|p| is_pdf_file(p)) {
            self.pdf = Some(path);
        }
    }
}

fn make_pdf(files: &[PathBuf], output: &Path, dpi: u32, cancel: &AtomicBool) -> Result<()> {
    let mut doc = lopdf::Document::with_version("1.7");
    let parent = doc.new_object_id();
    let mut pages = Vec::new();
    for path in files {
        ensure!(!cancel.load(Ordering::Relaxed), "Dibatalkan");
        let mut pixels = image::open(path)?.to_rgba8();
        for p in pixels.pixels_mut() {
            let alpha = u16::from(p[3]);
            for channel in &mut p.0[..3] {
                *channel = ((u16::from(*channel) * alpha + 255 * (255 - alpha) + 127) / 255) as u8;
            }
        }
        let scale = 72.0 / dpi as f32;
        let (w, h) = pixels.dimensions();
        pages.push(add_image_page(
            &mut doc,
            parent,
            &DynamicImage::ImageRgba8(pixels),
            w as f32 * scale,
            h as f32 * scale,
            RasterFormat::Png,
            100,
            false,
        )?);
    }
    save_image_pdf(doc, parent, pages, output)
}

fn export_pages(
    path: &Path,
    dir: &Path,
    range: &str,
    dpi: u32,
    jpeg: bool,
    cancel: &AtomicBool,
) -> Result<usize> {
    let doc = bind_pdfium()?.load_pdf_from_file(path, None)?;
    let pages = parse_page_ranges(range, doc.pages().len().into())?;
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    for &number in &pages {
        ensure!(!cancel.load(Ordering::Relaxed), "Dibatalkan");
        let page = doc.pages().get((number - 1) as u16)?;
        let config = PdfRenderConfig::new().scale_page_by_factor(dpi as f32 / 72.0);
        let bitmap = page.render_with_config(&config)?;
        let output = unique_output_path(
            dir,
            &format!("{stem}-{number:04}"),
            if jpeg { "jpg" } else { "png" },
        );
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        let image = bitmap.as_image();
        if jpeg {
            DynamicImage::ImageRgb8(image.to_rgb8()).write_to(&mut temp, ImageFormat::Jpeg)?;
        } else {
            image.write_to(&mut temp, ImageFormat::Png)?;
        }
        temp.persist_noclobber(output)?;
    }
    Ok(pages.len())
}

pub fn render(ui: &mut egui::Ui, state: &mut AppState, tx: &Sender<WorkerMessage>) {
    ui.heading("Gambar dan PDF");
    let tool = &mut state.images;
    ui.horizontal(|ui| {
        ui.selectable_value(&mut tool.to_pdf, true, "Gambar ke PDF");
        ui.selectable_value(&mut tool.to_pdf, false, "PDF ke gambar");
    });
    ui.add(egui::Slider::new(&mut tool.dpi, 72..=600).text("DPI"));
    if tool.to_pdf {
        if ui.button("Tambah PNG atau JPEG").clicked() {
            if let Some(files) = rfd::FileDialog::new()
                .add_filter("Gambar", &["png", "jpg", "jpeg"])
                .pick_files()
            {
                tool.files.extend(files);
            }
        }
        if tool.files.is_empty() {
            crate::theme::drop_hint(ui, "Seret gambar sesuai urutan halaman");
        }
        let mut remove = None;
        let mut swap = None;
        for (i, path) in tool.files.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{}. {}",
                    i + 1,
                    path.file_name().unwrap_or_default().to_string_lossy()
                ));
                if i > 0 && ui.small_button("Naik").clicked() {
                    swap = Some((i, i - 1));
                }
                if i + 1 < tool.files.len() && ui.small_button("Turun").clicked() {
                    swap = Some((i, i + 1));
                }
                if ui.small_button("Hapus").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            tool.files.remove(i);
        }
        if let Some((a, b)) = swap {
            tool.files.swap(a, b);
        }
        if ui
            .add_enabled(
                !state.is_busy && !tool.files.is_empty(),
                crate::theme::primary("Simpan PDF"),
            )
            .clicked()
        {
            if let Some(output) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .set_file_name("gambar.pdf")
                .save_file()
            {
                let files = tool.files.clone();
                let dpi = tool.dpi;
                spawn_worker(state, tx, move |cancel, tx| {
                    let result = make_pdf(&files, &output, dpi, &cancel)
                        .map(|()| format!("Tersimpan di {}", output.display()));
                    finish(&tx, result);
                });
            }
        }
    } else {
        if ui.button("Pilih PDF").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .pick_file()
            {
                tool.pdf = Some(path);
            }
        }
        if let Some(path) = &tool.pdf {
            ui.label(path.display().to_string());
            if ui.small_button("Pratinjau").clicked() {
                state.preview = Some(super::reader::Reader::from_path(path.clone()));
            }
        }
        ui.horizontal(|ui| {
            ui.label("Halaman");
            ui.add(
                egui::TextEdit::singleline(&mut tool.range).hint_text("Kosong = semua, atau 1-3,5"),
            );
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut tool.jpeg, false, "PNG");
            ui.selectable_value(&mut tool.jpeg, true, "JPEG");
        });
        if ui
            .add_enabled(
                !state.is_busy && tool.pdf.is_some(),
                crate::theme::primary("Ekspor ke folder"),
            )
            .clicked()
        {
            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                let path = tool.pdf.clone().unwrap();
                let (range, dpi, jpeg) = (tool.range.clone(), tool.dpi, tool.jpeg);
                spawn_worker(state, tx, move |cancel, tx| {
                    let result = export_pages(&path, &dir, &range, dpi, jpeg, &cancel)
                        .map(|count| format!("{count} gambar tersimpan di {}", dir.display()));
                    finish(&tx, result);
                });
            }
        }
    }
}
fn finish(tx: &Sender<WorkerMessage>, result: Result<String>) {
    let _ = tx.send(WorkerMessage::Finished {
        success: result.is_ok(),
        summary: result.unwrap_or_else(|err| format!("{err:#}")),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_pdfium_renders_exported_images_at_original_scale() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let first = dir.path().join("red.png");
        let second = dir.path().join("blue.png");
        image::RgbImage::from_pixel(200, 100, image::Rgb([255u8, 0, 0])).save(&first)?;
        image::RgbImage::from_pixel(100, 200, image::Rgb([0u8, 0, 255])).save(&second)?;
        let output = dir.path().join("pages.pdf");
        let cancel = AtomicBool::new(false);
        make_pdf(&[first, second], &output, 144, &cancel)?;
        assert_eq!(
            export_pages(&output, dir.path(), "2,1", 144, false, &cancel)?,
            2
        );
        let blue = image::open(dir.path().join("pages-0002.png"))?.to_rgb8();
        assert_eq!(blue.dimensions(), (100, 200));
        assert_eq!(blue.get_pixel(50, 50).0, [0, 0, 255]);
        assert_eq!(
            export_pages(&output, dir.path(), "1", 144, true, &cancel)?,
            1
        );
        let red = image::open(dir.path().join("pages-0001.jpg"))?.to_rgb8();
        assert_eq!(red.dimensions(), (200, 100));
        assert!(red.get_pixel(50, 50).0[0] > 245);
        Ok(())
    }

    #[test]
    fn edit_round_trip() -> Result<()> {
        use crate::pdf::{dpi::compress_to_limit, edit::*, extract::MergeSource};
        let dir = tempfile::tempdir()?;
        let path = |n: &str| dir.path().join(n);
        let image = path("source.png");
        image::RgbImage::from_pixel(400, 600, image::Rgb([240, 250, 255])).save(&image)?;
        let cancel = AtomicBool::new(false);
        let input = path("source.pdf");
        make_pdf(std::slice::from_ref(&image), &input, 72, &cancel)?;
        let sources = [MergeSource {
            path: input.clone(),
            pages: vec![1, 1],
        }];
        let opt = Options {
            paper: 2,
            margin: 5,
            numbers: true,
            mark: "DRAF (1)".into(),
            signature: Some(image),
            sign_page: 2,
        };
        let edited = path("edited.pdf");
        save(
            compose(&sources, &[90, 0], &opt, &cancel)?,
            &edited,
            &cancel,
        )?;
        let engine = bind_pdfium()?;
        {
            let pdf = engine.load_pdf_from_file(&edited, None)?;
            assert_eq!(pdf.pages().len(), 2);
            let first = pdf.pages().get(0)?;
            assert!((first.width().value - 935.433).abs() < 0.1);
            assert!(first.text()?.all().contains("DRAF (1)"));
            let second = pdf.pages().get(1)?;
            assert!(second.width().value < second.height().value);
            let _ = second.render_with_config(
                &pdfium_render::prelude::PdfRenderConfig::new().set_target_width(300),
            )?;
        }
        let mut doc = lopdf::Document::load(&edited)?;
        let photo = doc
            .objects
            .values_mut()
            .filter_map(|v| v.as_stream_mut().ok())
            .find(|s| s.dict.get(b"Width").and_then(|v| v.as_i64()).ok() == Some(400))
            .unwrap();
        photo.dict.remove(b"Filter");
        photo.set_content((0..400 * 600 * 3).map(|i| (i % 251) as u8).collect());
        let original = path("photo.pdf");
        doc.save(&original)?;
        let slim = path("optimized.pdf");
        let (before, after) = crate::pdf::optimize::shrink_images(&original, &slim, 70, &cancel)?;
        assert!(after < before);
        let check = engine.load_pdf_from_file(&slim, None)?;
        assert!(check.pages().get(0)?.text()?.all().contains("DRAF (1)"));
        let mut doc = lopdf::Document::load(&edited)?;
        protect(&mut doc, "contoh-uji")?;
        let locked = path("locked.pdf");
        save(doc, &locked, &cancel)?;
        assert!(engine.load_pdf_from_file(&locked, None).is_err());
        assert_eq!(
            engine
                .load_pdf_from_file(&locked, Some("contoh-uji"))?
                .pages()
                .len(),
            2
        );
        let compressed = path("small.pdf");
        assert!(compress_to_limit(&input, &compressed, &[1], 100, &cancel, |_, _| {})? <= 100000);
        assert_eq!(
            engine.load_pdf_from_file(&compressed, None)?.pages().len(),
            1
        );
        let fail = path("fail.pdf");
        assert!(compress_to_limit(&input, &fail, &[1], 0, &cancel, |_, _| {}).is_err());
        assert!(!fail.exists());
        let original = std::fs::read(&input)?;
        assert!(save(lopdf::Document::load(&edited)?, &input, &cancel).is_err());
        assert_eq!(original, std::fs::read(&input)?);
        cancel.store(true, Ordering::Relaxed);
        assert!(save(lopdf::Document::load(&edited)?, &fail, &cancel).is_err());
        assert!(!fail.exists());
        Ok(())
    }
}
