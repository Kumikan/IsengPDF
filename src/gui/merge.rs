use crate::gui::build_mixed_entry;
use crate::office::com_converter::convert_office_to_pdf;
use crate::pdf::extract::{inspect_pdf_page_count, MergeSource};
use crate::pdf::merge::merge_pdfs;
use crate::state::{AppState, WorkerMessage};
use crate::utils::jobs::spawn_worker;
use crate::utils::pages::parse_page_ranges;
use crossbeam_channel::Sender;
use eframe::egui;
use std::sync::atomic::Ordering;

pub fn render(ui: &mut egui::Ui, state: &mut AppState, tx: &Sender<WorkerMessage>) {
    ui.heading("Gabung dokumen");
    ui.label("Gabungkan beberapa PDF maupun dokumen Office sesuai urutan daftar dan halaman terpilih per file. Ukuran dan orientasi tiap halaman mengikuti sumber.");
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("+ Tambah PDF / Office"))
            .clicked()
        {
            if let Some(files) = rfd::FileDialog::new()
                .add_filter(
                    "PDF & Office",
                    &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx"],
                )
                .pick_files()
            {
                for f in files {
                    if let Some(entry) = build_mixed_entry(f) {
                        state.merge_files.push(entry);
                    }
                }
            }
        }
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("Kosongkan daftar"))
            .clicked()
        {
            state.merge_files.clear();
        }
    });

    ui.separator();

    if state.merge_files.is_empty() {
        crate::theme::drop_hint(ui, "Seret PDF atau dokumen Office ke sini");
    }

    let len = state.merge_files.len();
    let mut action = None;

    for idx in 0..len {
        let item = &mut state.merge_files[idx];
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.strong(format!("{}. {}", idx + 1, item.file_name()));
                if !item.is_office && ui.small_button("Pratinjau").clicked() {
                    state.preview = Some(super::reader::Reader::from_path(item.path.clone()));
                }
                if item.is_office {
                    ui.colored_label(egui::Color32::LIGHT_BLUE, "[Office COM]");
                } else if let Some(p) = item.page_count {
                    ui.label(format!("({} hal)", p));
                }
                if let Some(err) = &item.error_msg {
                    ui.colored_label(egui::Color32::RED, err);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Hapus").clicked() {
                        action = Some((idx, "del"));
                    }
                    if idx + 1 < len && ui.button("Turun").clicked() {
                        action = Some((idx, "down"));
                    }
                    if idx > 0 && ui.button("Naik").clicked() {
                        action = Some((idx, "up"));
                    }
                });
            });

            ui.horizontal(|ui| {
                ui.label("Halaman (kosong = semua):");
                ui.text_edit_singleline(&mut item.page_range_input);
            });
        });
    }

    if let Some((idx, act)) = action {
        match act {
            "del" => {
                state.merge_files.remove(idx);
            }
            "up" if idx > 0 => state.merge_files.swap(idx, idx - 1),
            "down" if idx + 1 < state.merge_files.len() => state.merge_files.swap(idx, idx + 1),
            _ => {}
        }
    }

    ui.add_space(12.0);
    let can_run = !state.is_busy && !state.merge_files.is_empty();
    if ui
        .add_enabled(can_run, crate::theme::primary("Gabung dan simpan"))
        .clicked()
    {
        if let Some(out_file) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name("merged_output.pdf")
            .save_file()
        {
            state.merge_output_file = Some(out_file.clone());
            let files = state.merge_files.clone();

            spawn_worker(state, tx, move |cancel, tx| {
                let tmp_dir = match tempfile::tempdir() {
                    Ok(d) => d,
                    Err(e) => {
                        let _ = tx.send(WorkerMessage::Finished {
                            success: false,
                            summary: format!("Gagal membuat folder sementara: {}", e),
                        });
                        return;
                    }
                };

                let mut sources = Vec::new();
                let total = files.len();

                for (i, item) in files.iter().enumerate() {
                    if cancel.load(Ordering::SeqCst) {
                        let _ = tx.send(WorkerMessage::Finished {
                            success: false,
                            summary: "Proses Merge dibatalkan.".to_string(),
                        });
                        return;
                    }

                    let _ = tx.send(WorkerMessage::Progress {
                        current: i,
                        total,
                        detail: format!("Menyiapkan {}...", item.file_name()),
                    });

                    let (pdf_path, max_pages) = if item.is_office {
                        let temp_pdf = tmp_dir.path().join(format!("office_{}.pdf", i));
                        if let Err(e) = convert_office_to_pdf(&item.path, &temp_pdf) {
                            let _ = tx.send(WorkerMessage::Finished {
                                success: false,
                                summary: format!(
                                    "Gagal konversi Office {}: {}",
                                    item.file_name(),
                                    e
                                ),
                            });
                            return;
                        }
                        match inspect_pdf_page_count(&temp_pdf) {
                            Ok(p) => (temp_pdf, p),
                            Err(e) => {
                                let _ = tx.send(WorkerMessage::Finished {
                                    success: false,
                                    summary: format!("PDF hasil konversi tidak valid: {}", e),
                                });
                                return;
                            }
                        }
                    } else {
                        match item.page_count {
                            Some(p) => (item.path.clone(), p),
                            None => {
                                let _ = tx.send(WorkerMessage::Finished {
                                    success: false,
                                    summary: format!(
                                        "File PDF rusak/terenkripsi: {}",
                                        item.file_name()
                                    ),
                                });
                                return;
                            }
                        }
                    };

                    let pages = match parse_page_ranges(&item.page_range_input, max_pages) {
                        Ok(p) => p,
                        Err(e) => {
                            let _ = tx.send(WorkerMessage::Finished {
                                success: false,
                                summary: format!(
                                    "Rentang halaman salah pada {}: {}",
                                    item.file_name(),
                                    e
                                ),
                            });
                            return;
                        }
                    };

                    sources.push(MergeSource {
                        path: pdf_path,
                        pages,
                    });
                }

                let _ = tx.send(WorkerMessage::Progress {
                    current: total,
                    total,
                    detail: "Menggabungkan objek PDF...".to_string(),
                });

                match merge_pdfs(&sources, &out_file) {
                    Ok(_) => {
                        let _ = tx.send(WorkerMessage::Finished {
                            success: true,
                            summary: format!("Merge berhasil disimpan ke: {}", out_file.display()),
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(WorkerMessage::Finished {
                            success: false,
                            summary: format!("Gagal merge PDF: {}", e),
                        });
                    }
                }
            });
        }
    }
}
