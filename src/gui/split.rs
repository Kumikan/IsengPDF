use crate::gui::build_pdf_entry;
use crate::pdf::split::split_pdf_groups;
use crate::state::{AppState, SplitMode, WorkerMessage};
use crate::utils::jobs::spawn_worker;
use crate::utils::pages::{parse_page_ranges, parse_range_groups};
use crossbeam_channel::Sender;
use eframe::egui;

pub fn render(ui: &mut egui::Ui, state: &mut AppState, tx: &Sender<WorkerMessage>) {
    ui.label("Pecah satu file PDF menjadi beberapa file PDF digital asli tanpa rasterisasi.");
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("Pilih File PDF"))
            .clicked()
        {
            if let Some(f) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .pick_file()
            {
                state.split_index = state.page_files.len();
                state.page_files.push(build_pdf_entry(f));
            }
        }
        if ui
            .add_enabled(!state.is_busy, egui::Button::new("Pilih Folder Output"))
            .clicked()
        {
            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                state.page_output_dir = Some(d);
            }
        }
    });

    state.split_index = state
        .split_index
        .min(state.page_files.len().saturating_sub(1));
    if state.page_files.len() > 1 {
        egui::ComboBox::from_label("Dokumen yang dipisah")
            .selected_text(state.page_files[state.split_index].file_name())
            .show_ui(ui, |ui| {
                for (index, entry) in state.page_files.iter().enumerate() {
                    ui.selectable_value(&mut state.split_index, index, entry.file_name());
                }
            });
    }
    if state.page_files.is_empty() {
        crate::theme::drop_hint(ui, "Seret satu PDF untuk dipisah");
    }

    if let Some(f) = state.page_files.get(state.split_index) {
        ui.group(|ui| {
            ui.strong(f.file_name());
            if !f.is_office && ui.small_button("Pratinjau").clicked() {
                state.preview = Some(super::reader::Reader::from_path(f.path.clone()));
            }
            if let Some(p) = f.page_count {
                ui.label(format!("Total Halaman: {}", p));
            }
            if let Some(err) = &f.error_msg {
                ui.colored_label(egui::Color32::RED, err);
            }
        });
    }

    ui.add_space(8.0);
    ui.radio_value(
        &mut state.split_mode,
        SplitMode::EveryPage,
        "Split setiap halaman (1 halaman per file)",
    );
    ui.horizontal(|ui| {
        ui.radio_value(
            &mut state.split_mode,
            SplitMode::EveryNPages,
            "Split setiap N halaman:",
        );
        ui.add(egui::DragValue::new(&mut state.split_every_n).range(1..=500));
    });
    ui.radio_value(
        &mut state.split_mode,
        SplitMode::SingleRange,
        "Split satu rentang tertentu (contoh: 1-5,8)",
    );
    ui.radio_value(
        &mut state.split_mode,
        SplitMode::MultipleGroups,
        "Split beberapa grup rentang (pisahkan dengan ';', contoh: 1-3; 4-6; 7-10)",
    );

    if matches!(
        state.split_mode,
        SplitMode::SingleRange | SplitMode::MultipleGroups
    ) {
        ui.horizontal(|ui| {
            ui.label("Input Rentang:");
            ui.text_edit_singleline(&mut state.split_range_input);
        });
    }

    ui.add_space(12.0);
    let can_run = !state.is_busy
        && state
            .page_files
            .get(state.split_index)
            .and_then(|f| f.page_count)
            .is_some();

    if ui
        .add_enabled(can_run, crate::theme::primary("Pisahkan dokumen"))
        .clicked()
    {
        let entry = state.page_files[state.split_index].clone();
        let max_pages = entry.page_count.unwrap();
        let mode = state.split_mode;
        let every_n = state.split_every_n.max(1);
        let range_str = state.split_range_input.clone();
        let out_dir = state
            .page_output_dir
            .clone()
            .or_else(|| state.settings.default_output_dir.clone())
            .unwrap_or_else(|| entry.path.parent().unwrap().to_path_buf());

        spawn_worker(state, tx, move |_cancel, tx| {
            let groups_res = match mode {
                SplitMode::EveryPage => Ok((1..=max_pages).map(|p| vec![p]).collect()),
                SplitMode::EveryNPages => {
                    let all: Vec<u32> = (1..=max_pages).collect();
                    Ok(all.chunks(every_n as usize).map(|c| c.to_vec()).collect())
                }
                SplitMode::SingleRange => parse_page_ranges(&range_str, max_pages).map(|v| vec![v]),
                SplitMode::MultipleGroups => parse_range_groups(&range_str, max_pages),
            };

            let groups = match groups_res {
                Ok(g) => g,
                Err(e) => {
                    let _ = tx.send(WorkerMessage::Finished {
                        success: false,
                        summary: format!("Validasi rentang gagal: {}", e),
                    });
                    return;
                }
            };

            match split_pdf_groups(&entry.path, &groups, &out_dir) {
                Ok(files) => {
                    for f in &files {
                        let _ =
                            tx.send(WorkerMessage::Log(format!("[OK] Dibuat: {}", f.display())));
                    }
                    let _ = tx.send(WorkerMessage::Finished {
                        success: true,
                        summary: format!(
                            "Split selesai: {} file PDF dibuat di {}",
                            files.len(),
                            out_dir.display()
                        ),
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerMessage::Finished {
                        success: false,
                        summary: format!("Gagal split PDF: {}", e),
                    });
                }
            }
        });
    }
}
