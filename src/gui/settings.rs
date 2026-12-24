use crate::app::save_settings;
use crate::state::AppState;
use eframe::egui;

pub fn render(ui: &mut egui::Ui, state: &mut AppState, ctx: &egui::Context) {
    ui.heading("Pengaturan");
    ui.label(concat!("Iseng PDF Desktop v", env!("CARGO_PKG_VERSION")));
    ui.add_space(10.0);

    if ui
        .checkbox(&mut state.settings.dark_mode, "Tema gelap")
        .changed()
    {
        crate::theme::apply(ctx, state.settings.dark_mode);
        save_settings(&state.settings);
    }

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label("Folder keluaran bawaan");
        if ui.button("Pilih Folder").clicked() {
            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                state.settings.default_output_dir = Some(d);
                save_settings(&state.settings);
            }
        }
        if ui.button("Reset").clicked() {
            state.settings.default_output_dir = None;
            save_settings(&state.settings);
        }
    });
    if let Some(d) = &state.settings.default_output_dir {
        ui.monospace(d.display().to_string());
    } else {
        ui.label("(Menggunakan folder yang sama dengan file sumber)");
    }

    ui.separator();
    ui.strong("Pembaca PDF bawaan");
    ui.label("Simpan aplikasi di lokasi tetap. Di pengaturan Windows, pilih Iseng PDF untuk .pdf.");
    if ui.button("Jadikan Iseng PDF pembaca default").clicked() {
        let ok = crate::desktop::register().is_ok();
        state.last_banner = Some((
            ok,
            if ok {
                "Pilih Iseng PDF di pengaturan Windows."
            } else {
                "Gagal mendaftarkan aplikasi di Windows."
            }
            .into(),
        ));
    }
    ui.separator();
    ui.strong("Komponen terpasang");
    ui.label("• PDF Core Engine (lopdf): Aktif");
    ui.label(format!(
        "• PDFium DLL: {}",
        if state.pdfium_available {
            "Terdeteksi (Raster DPI aktif)"
        } else {
            "Gagal memuat mesin bawaan"
        }
    ));
    if let Err(error) = crate::pdf::dpi::bind_pdfium() {
        ui.label(error.to_string());
    }
    ui.label(format!(
        "• Microsoft Word COM: {}",
        if state.office_avail.word {
            "Tersedia"
        } else {
            "Tidak terinstal"
        }
    ));
    ui.label(format!(
        "• Microsoft Excel COM: {}",
        if state.office_avail.excel {
            "Tersedia"
        } else {
            "Tidak terinstal"
        }
    ));
    ui.label(format!(
        "• Microsoft PowerPoint COM: {}",
        if state.office_avail.powerpoint {
            "Tersedia"
        } else {
            "Tidak terinstal"
        }
    ));
}
