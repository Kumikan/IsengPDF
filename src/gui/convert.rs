use crate::office::com_converter::convert_office_to_pdf;
use crate::pdf::extract::{inspect_pdf_page_count, MergeSource};
use crate::pdf::merge::merge_pdfs;
use crate::state::{AppState, FileEntry, WorkerMessage};
use crate::utils::files::unique_output_path;
use crate::utils::jobs::spawn_worker;
use crossbeam_channel::Sender;
use eframe::egui;
use std::sync::atomic::Ordering;

pub fn render(ui: &mut egui::Ui, state: &mut AppState, tx: &Sender<WorkerMessage>) {
    ui.heading("Microsoft Office → PDF");
    ui.label(
        "Konversi DOC/DOCX, XLS/XLSX, PPT/PPTX menggunakan Microsoft Office COM Automation lokal.",
    );
    ui.add_space(6.0);

    if !state.office_avail.any() {
        ui.colored_label(
            egui::Color32::YELLOW,
            "Microsoft Office tidak terdeteksi di sistem ini. Fitur konversi Office dinonaktifkan.",
        );
        return;
    }

    ui.horizontal(|ui| {
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("+ Tambah Dokumen Office"))
            .clicked()
        {
            if let Some(files) = rfd::FileDialog::new()
                .add_filter(
                    "Office Files",
                    &["doc", "docx", "xls", "xlsx", "ppt", "pptx"],
                )
                .pick_files()
            {
                for f in files {
                    state.office_files.push(FileEntry {
                        path: f,
                        page_count: None,
                        page_range_input: String::new(),
                        is_office: true,
                        error_msg: None,
                    });
                }
            }
        }
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("Folder Output"))
            .clicked()
        {
            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                state.office_output_dir = Some(d);
            }
        }
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("Kosongkan daftar"))
            .clicked()
        {
            state.office_files.clear();
        }
    });

    ui.checkbox(
        &mut state.office_merge_output,
        "Convert + Merge menjadi satu file PDF",
    );

    ui.separator();
    if state.office_files.is_empty() {
        crate::theme::drop_hint(ui, "Seret dokumen Word, Excel, atau PowerPoint ke sini");
    }

    let len = state.office_files.len();
    let mut act = None;
    for idx in 0..len {
        let item = &state.office_files[idx];
        ui.horizontal(|ui| {
            ui.label(format!("{}. {}", idx + 1, item.file_name()));
            if idx > 0 && ui.button("Naik").clicked() {
                act = Some((idx, "up"));
            }
            if idx + 1 < len && ui.button("Turun").clicked() {
                act = Some((idx, "down"));
            }
            if ui.button("Hapus").clicked() {
                act = Some((idx, "del"));
            }
        });
    }
    if let Some((idx, a)) = act {
        match a {
            "up" => state.office_files.swap(idx, idx - 1),
            "down" => state.office_files.swap(idx, idx + 1),
            "del" => {
                state.office_files.remove(idx);
            }
            _ => {}
        }
    }

    ui.add_space(12.0);
    let can_run = !state.is_busy && !state.office_files.is_empty();
    if ui
        .add_enabled(can_run, crate::theme::primary("Mulai Konversi"))
        .clicked()
    {
        let files = state.office_files.clone();
        let merge_all = state.office_merge_output;
        let out_dir_opt = state
            .office_output_dir
            .clone()
            .or_else(|| state.settings.default_output_dir.clone());

        let merged_dest = if merge_all {
            rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .set_file_name("office_merged.pdf")
                .save_file()
        } else {
            None
        };

        if merge_all && merged_dest.is_none() {
            return;
        }

        spawn_worker(state, tx, move |cancel, tx| {
            let tmp_dir = match tempfile::tempdir() {
                Ok(d) => d,
                Err(e) => {
                    let _ = tx.send(WorkerMessage::Finished {
                        success: false,
                        summary: format!("Gagal membuat temp dir: {}", e),
                    });
                    return;
                }
            };

            let total = files.len();
            let mut converted_sources = Vec::new();
            let mut ok_count = 0usize;

            for (i, f) in files.iter().enumerate() {
                if cancel.load(Ordering::SeqCst) {
                    let _ = tx.send(WorkerMessage::Finished {
                        success: false,
                        summary: "Konversi Office dibatalkan.".to_string(),
                    });
                    return;
                }

                let _ = tx.send(WorkerMessage::Progress {
                    current: i,
                    total,
                    detail: format!("Mengonversi {} via Office COM...", f.file_name()),
                });

                let dest_pdf = if merge_all {
                    tmp_dir.path().join(format!("conv_{}.pdf", i))
                } else {
                    let dir = out_dir_opt
                        .clone()
                        .unwrap_or_else(|| f.path.parent().unwrap().to_path_buf());
                    let stem = f.path.file_stem().unwrap().to_string_lossy();
                    unique_output_path(&dir, &stem, "pdf")
                };

                match convert_office_to_pdf(&f.path, &dest_pdf) {
                    Ok(_) => {
                        ok_count += 1;
                        let _ = tx.send(WorkerMessage::Log(format!(
                            "[OK] Konversi: {}",
                            f.file_name()
                        )));
                        if merge_all {
                            if let Ok(p) = inspect_pdf_page_count(&dest_pdf) {
                                converted_sources.push(MergeSource {
                                    path: dest_pdf,
                                    pages: (1..=p).collect(),
                                });
                            }
                        }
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

            if merge_all {
                if let Some(final_pdf) = merged_dest {
                    match merge_pdfs(&converted_sources, &final_pdf) {
                        Ok(_) => {
                            let _ = tx.send(WorkerMessage::Finished {
                                success: true,
                                summary: format!(
                                    "Convert + Merge selesai: {}",
                                    final_pdf.display()
                                ),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerMessage::Finished {
                                success: false,
                                summary: format!("Gagal menggabungkan hasil konversi: {}", e),
                            });
                        }
                    }
                }
            } else {
                let _ = tx.send(WorkerMessage::Finished {
                    success: ok_count > 0,
                    summary: format!("Konversi selesai: {}/{} dokumen berhasil.", ok_count, total),
                });
            }
        });
    }
}
