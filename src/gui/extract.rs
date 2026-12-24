use crate::gui::build_pdf_entry;
use crate::pdf::extract::{build_pdf_from_sources, MergeSource};
use crate::state::{AppState, WorkerMessage};
use crate::utils::files::unique_output_path;
use crate::utils::jobs::spawn_worker;
use crate::utils::pages::parse_page_ranges;
use crossbeam_channel::Sender;
use eframe::egui;
use std::sync::atomic::Ordering;

pub fn render(ui: &mut egui::Ui, state: &mut AppState, tx: &Sender<WorkerMessage>) {
    ui.label("Ekstrak halaman PDF tanpa rasterisasi (kualitas teks & vektor asli 100%). Mendukung format: 1-5,8,10-12 atau 5,1,1,3.");
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("+ Tambah File PDF"))
            .clicked()
        {
            if let Some(files) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .pick_files()
            {
                for f in files {
                    state.page_files.push(build_pdf_entry(f));
                }
            }
        }
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("Pilih Folder Output"))
            .clicked()
        {
            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                state.page_output_dir = Some(dir);
            }
        }
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("Kosongkan daftar"))
            .clicked()
        {
            state.page_files.clear();
        }
    });

    if let Some(dir) = &state.page_output_dir {
        ui.label(format!("Folder Output: {}", dir.display()));
    } else {
        ui.label("Folder Output: (Sama dengan folder masing-masing file sumber)");
    }

    ui.separator();

    if state.page_files.is_empty() {
        crate::theme::drop_hint(ui, "Seret PDF untuk memilih halaman");
    }

    let mut remove_idx = None;
    for (idx, item) in state.page_files.iter_mut().enumerate() {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.strong(item.file_name());
                if !item.is_office && ui.small_button("Pratinjau").clicked() {
                    state.preview = Some(super::reader::Reader::from_path(item.path.clone()));
                }
                if let Some(p) = item.page_count {
                    ui.label(format!("({} halaman)", p));
                }
                if let Some(err) = &item.error_msg {
                    ui.colored_label(egui::Color32::RED, err);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Hapus").clicked() {
                        remove_idx = Some(idx);
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label("Halaman (kosong = semua):");
                ui.text_edit_singleline(&mut item.page_range_input);
            });
        });
    }
    if let Some(idx) = remove_idx {
        state.page_files.remove(idx);
    }

    ui.add_space(12.0);
    let can_run = !state.is_busy && !state.page_files.is_empty();
    if ui
        .add_enabled(can_run, crate::theme::primary("Ekstrak halaman"))
        .clicked()
    {
        let files = state.page_files.clone();
        let out_dir_opt = state
            .page_output_dir
            .clone()
            .or_else(|| state.settings.default_output_dir.clone());

        spawn_worker(state, tx, move |cancel, tx| {
            let total = files.len();
            let mut ok_count = 0usize;

            for (i, f) in files.iter().enumerate() {
                if cancel.load(Ordering::SeqCst) {
                    let _ = tx.send(WorkerMessage::Finished {
                        success: false,
                        summary: "Proses Extract dibatalkan.".to_string(),
                    });
                    return;
                }

                let _ = tx.send(WorkerMessage::Progress {
                    current: i,
                    total,
                    detail: format!("Memproses {}...", f.file_name()),
                });

                let max_pages = match f.page_count {
                    Some(p) => p,
                    None => {
                        let _ = tx.send(WorkerMessage::Log(format!(
                            "[SKIP] {} tidak valid.",
                            f.file_name()
                        )));
                        continue;
                    }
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

                let target_dir = out_dir_opt
                    .clone()
                    .unwrap_or_else(|| f.path.parent().unwrap().to_path_buf());
                let stem = format!(
                    "{}_extracted",
                    f.path.file_stem().unwrap().to_string_lossy()
                );
                let out_path = unique_output_path(&target_dir, &stem, "pdf");

                let src = MergeSource {
                    path: f.path.clone(),
                    pages,
                };

                match build_pdf_from_sources(&[src], &out_path) {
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

            let _ = tx.send(WorkerMessage::Finished {
                success: ok_count > 0,
                summary: format!(
                    "Extract selesai: {}/{} file berhasil diproses.",
                    ok_count, total
                ),
            });
        });
    }
}
