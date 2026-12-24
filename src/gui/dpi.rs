use crate::gui::build_pdf_entry;
use crate::pdf::dpi::rasterize_pdf_to_pdf;
use crate::pdf::optimize::optimize_pdf_lossless;
use crate::state::{AppState, DpiMode, RasterFormat, WorkerMessage};
use crate::utils::files::unique_output_path;
use crate::utils::jobs::spawn_worker;
use crate::utils::pages::parse_page_ranges;
use crossbeam_channel::Sender;
use eframe::egui;
use std::sync::atomic::Ordering;

pub fn render(ui: &mut egui::Ui, state: &mut AppState, tx: &Sender<WorkerMessage>) {
    ui.heading("Optimasi PDF");
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        ui.radio_value(
            &mut state.dpi_mode,
            DpiMode::LosslessOptimize,
            "Optimasi lossless (pertahankan teks dan vektor)",
        );
    });
    ui.horizontal(|ui| {
        ui.add_enabled(
            state.pdfium_available,
            egui::RadioButton::new(
                state.dpi_mode == DpiMode::RasterizePdfToPdf,
                "Rasterisasi halaman pada DPI pilihan",
            ),
        )
        .clicked()
        .then(|| state.dpi_mode = DpiMode::RasterizePdfToPdf);
    });
    ui.horizontal(|ui| {
        ui.add_enabled(
            false,
            egui::RadioButton::new(
                false,
                "Perkecil gambar dengan mempertahankan teks (belum tersedia)",
            ),
        );
    });

    if !state.pdfium_available {
        ui.colored_label(
            egui::Color32::YELLOW,
            "Mesin PDFium bawaan gagal dimuat. Lihat Pengaturan untuk detail.",
        );
    }

    if state.dpi_mode == DpiMode::RasterizePdfToPdf {
        ui.colored_label(
            egui::Color32::from_rgb(255, 180, 60),
            "Peringatan: Mode Rasterize mengubah halaman menjadi gambar sehingga teks digital tidak lagi dapat diseleksi. Upscale tidak menciptakan detail baru.",
        );

        ui.horizontal(|ui| {
            ui.label("Target DPI:");
            for preset in [72u32, 96, 150, 200, 300, 400, 600] {
                if ui
                    .selectable_label(state.target_dpi == preset, format!("{}", preset))
                    .clicked()
                {
                    state.target_dpi = preset;
                    state.custom_dpi_input = preset.to_string();
                }
            }
            ui.label("Custom:");
            if ui
                .add(egui::TextEdit::singleline(&mut state.custom_dpi_input).desired_width(50.0))
                .changed()
            {
                if let Ok(v) = state.custom_dpi_input.trim().parse::<u32>() {
                    if (36..=1200).contains(&v) {
                        state.target_dpi = v;
                    }
                }
            }
        });

        ui.horizontal(|ui| {
            ui.label("Format Kompresi:");
            ui.radio_value(&mut state.raster_format, RasterFormat::Jpeg, "JPEG");
            ui.radio_value(&mut state.raster_format, RasterFormat::Png, "PNG (Flate)");
            if state.raster_format == RasterFormat::Jpeg {
                ui.label("Quality:");
                ui.add(egui::Slider::new(&mut state.jpeg_quality, 30..=100));
            }
            ui.checkbox(&mut state.grayscale, "Grayscale");
        });
    }

    ui.separator();
    ui.horizontal(|ui| {
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("+ Tambah PDF"))
            .clicked()
        {
            if let Some(files) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .pick_files()
            {
                for f in files {
                    state.dpi_files.push(build_pdf_entry(f));
                }
            }
        }
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("Folder Output"))
            .clicked()
        {
            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                state.dpi_output_dir = Some(d);
            }
        }
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("Kosongkan daftar"))
            .clicked()
        {
            state.dpi_files.clear();
        }
    });

    if state.dpi_files.is_empty() {
        crate::theme::drop_hint(ui, "Seret PDF yang ingin dioptimasi");
    }

    for item in &mut state.dpi_files {
        if ui
            .small_button(format!("Pratinjau {}", item.file_name()))
            .clicked()
        {
            state.preview = Some(super::reader::Reader::from_path(item.path.clone()));
        }
        ui.horizontal(|ui| {
            ui.strong(item.file_name());
            if let Some(p) = item.page_count {
                ui.label(format!("({} hal)", p));
            }
            ui.label("Halaman:");
            ui.add(egui::TextEdit::singleline(&mut item.page_range_input).desired_width(120.0));
        });
    }

    ui.add_space(12.0);
    let can_run = !state.is_busy && !state.dpi_files.is_empty();
    if ui
        .add_enabled(can_run, crate::theme::primary("Proses PDF"))
        .clicked()
    {
        let files = state.dpi_files.clone();
        let mode = state.dpi_mode;
        let dpi = state.target_dpi;
        let fmt = state.raster_format;
        let qual = state.jpeg_quality;
        let gray = state.grayscale;
        let out_dir_opt = state
            .dpi_output_dir
            .clone()
            .or_else(|| state.settings.default_output_dir.clone());

        spawn_worker(state, tx, move |cancel, tx| {
            let total = files.len();
            let mut ok_count = 0usize;

            for (i, f) in files.iter().enumerate() {
                if cancel.load(Ordering::SeqCst) {
                    let _ = tx.send(WorkerMessage::Finished {
                        success: false,
                        summary: "Proses DPI/Optimasi dibatalkan.".to_string(),
                    });
                    return;
                }

                let target_dir = out_dir_opt
                    .clone()
                    .unwrap_or_else(|| f.path.parent().unwrap().to_path_buf());
                let stem_base = f.path.file_stem().unwrap().to_string_lossy();

                match mode {
                    DpiMode::LosslessOptimize => {
                        let _ = tx.send(WorkerMessage::Progress {
                            current: i,
                            total,
                            detail: format!("Mengoptimasi {}...", f.file_name()),
                        });
                        let out_path =
                            unique_output_path(&target_dir, &format!("{}_opt", stem_base), "pdf");
                        match optimize_pdf_lossless(&f.path, &out_path) {
                            Ok((before, after)) => {
                                ok_count += 1;
                                let _ = tx.send(WorkerMessage::Log(format!(
                                    "[OK] {}: {} KB -> {} KB",
                                    f.file_name(),
                                    before / 1024,
                                    after / 1024
                                )));
                            }
                            Err(e) => {
                                let _ = tx.send(WorkerMessage::Log(format!(
                                    "[ERROR] {}: {}",
                                    f.file_name(),
                                    e
                                )));
                            }
                        }
                    }
                    DpiMode::RasterizePdfToPdf => {
                        let max_pages = match f.page_count {
                            Some(p) => p,
                            None => continue,
                        };
                        let pages = match parse_page_ranges(&f.page_range_input, max_pages) {
                            Ok(p) => p,
                            Err(e) => {
                                let _ = tx.send(WorkerMessage::Log(format!(
                                    "[ERROR] {}: {}",
                                    f.file_name(),
                                    e
                                )));
                                continue;
                            }
                        };
                        let out_path = unique_output_path(
                            &target_dir,
                            &format!("{}_{}dpi", stem_base, dpi),
                            "pdf",
                        );
                        let tx_page = tx.clone();
                        let fname = f.file_name();
                        let res = rasterize_pdf_to_pdf(
                            &f.path,
                            &out_path,
                            &pages,
                            dpi,
                            fmt,
                            qual,
                            gray,
                            &cancel,
                            move |cur_p, tot_p| {
                                let _ = tx_page.send(WorkerMessage::Progress {
                                    current: cur_p,
                                    total: tot_p,
                                    detail: format!(
                                        "{} — Render halaman {}/{} ({} DPI)",
                                        fname, cur_p, tot_p, dpi
                                    ),
                                });
                            },
                        );
                        match res {
                            Ok(_) => {
                                ok_count += 1;
                                let _ = tx.send(WorkerMessage::Log(format!(
                                    "[OK] Tersimpan: {}",
                                    out_path.display()
                                )));
                            }
                            Err(e) => {
                                let _ = tx.send(WorkerMessage::Log(format!(
                                    "[ERROR] {}: {}",
                                    f.file_name(),
                                    e
                                )));
                            }
                        }
                    }
                }
            }

            let _ = tx.send(WorkerMessage::Finished {
                success: ok_count > 0,
                summary: format!("Selesai: {}/{} file berhasil diproses.", ok_count, total),
            });
        });
    }
}
