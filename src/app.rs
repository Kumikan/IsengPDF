use crate::gui;
use crate::office::com_converter::detect_installed_office;
use crate::pdf::dpi::is_pdfium_available;
use crate::state::{ActiveTab, AppSettings, AppState, WorkerMessage};
use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui;
use std::path::PathBuf;

pub struct IsengPdfApp {
    logo: egui::TextureHandle,
    pub state: AppState,
    pub tx: Sender<WorkerMessage>,
    pub rx: Receiver<WorkerMessage>,
}

impl IsengPdfApp {
    pub fn new(cc: &eframe::CreationContext<'_>, icon: &image::RgbaImage) -> Self {
        let mut app = Self::with_context(&cc.egui_ctx, icon, load_settings());
        if let Some(path) = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .filter(|p| p.is_file() && crate::utils::files::is_pdf_file(p))
        {
            app.state.reader.open(path);
        }
        app
    }
    pub(crate) fn with_context(
        ctx: &egui::Context,
        icon: &image::RgbaImage,
        settings: AppSettings,
    ) -> Self {
        crate::theme::apply(ctx, settings.dark_mode);

        let office_avail = detect_installed_office();
        let pdfium_available = is_pdfium_available();
        let (tx, rx) = unbounded();

        let mut logs = vec!["Aplikasi siap digunakan.".to_string()];
        logs.push(format!(
            "Deteksi Office COM — Word: {}, Excel: {}, PowerPoint: {}",
            office_avail.word, office_avail.excel, office_avail.powerpoint
        ));
        logs.push(format!(
            "Deteksi PDFium DLL — {}",
            if pdfium_available {
                "Tersedia"
            } else {
                "Gagal memuat mesin bawaan"
            }
        ));

        Self {
            logo: ctx.load_texture(
                "Iseng PDF",
                egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width() as usize, icon.height() as usize],
                    icon.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            ),
            state: AppState {
                active_tab: ActiveTab::Reader,
                reader: Default::default(),
                editor: Default::default(),
                target_kb: 500,
                preview: None,
                images: Default::default(),
                settings,
                office_avail,
                pdfium_available,
                page_files: Vec::new(),
                page_output_dir: None,
                merge_files: Vec::new(),
                merge_output_file: None,
                split_index: 0,
                split_mode: crate::state::SplitMode::EveryPage,
                split_every_n: 2,
                split_range_input: "1-2; 3-4".to_string(),
                office_files: Vec::new(),
                office_merge_output: false,
                office_output_dir: None,
                dpi_files: Vec::new(),
                dpi_mode: crate::state::DpiMode::LosslessOptimize,
                target_dpi: 150,
                custom_dpi_input: "150".to_string(),
                raster_format: crate::state::RasterFormat::Jpeg,
                jpeg_quality: 80,
                grayscale: false,
                dpi_output_dir: None,
                is_busy: false,
                progress_fraction: 0.0,
                progress_label: String::new(),
                logs,
                last_banner: None,
                active_job: None,
            },
            tx,
            rx,
        }
    }

    fn poll_worker(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMessage::Progress {
                    current,
                    total,
                    detail,
                } => {
                    self.state.progress_fraction = if total > 0 {
                        (current as f32 / total as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    self.state.progress_label = detail;
                }
                WorkerMessage::Log(line) => {
                    if line.starts_with("[ERROR]") {
                        self.state.logs.push(
                            "Sebagian proses gagal. Periksa berkas masukan dan folder tujuan."
                                .into(),
                        );
                    }
                }
                WorkerMessage::Finished { success, summary } => {
                    self.state.is_busy = false;
                    self.state.active_job = None;
                    self.state.progress_fraction = if success { 1.0 } else { 0.0 };
                    self.state.progress_label.clear();
                    self.state.logs.push(
                        if success {
                            "Proses selesai."
                        } else {
                            "Proses gagal atau dibatalkan."
                        }
                        .into(),
                    );
                    let safe = if summary.contains(":\\")
                        || summary.contains(r"\\")
                        || summary.contains(":/")
                    {
                        if success {
                            "Hasil tersimpan.".into()
                        } else {
                            "Proses gagal. Periksa berkas dan folder tujuan.".into()
                        }
                    } else {
                        summary
                    };
                    self.state.last_banner = Some((success, safe));
                }
            }
            ctx.request_repaint();
        }
    }
}

impl eframe::App for IsengPdfApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.draw(ctx);
    }
}
impl IsengPdfApp {
    pub(crate) fn draw(&mut self, ctx: &egui::Context) {
        self.poll_worker(ctx);
        if self.state.active_tab == ActiveTab::Reader
            && self.state.preview.is_none()
            && ctx.input(|i| i.key_pressed(egui::Key::F11))
        {
            self.state.reader.focus = !self.state.reader.focus;
        }

        // Handle drag & drop global
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() && !self.state.is_busy {
            gui::handle_dropped_files(&mut self.state, dropped);
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.state.reader.focus = false;
        }
        if !self.state.reader.focus {
            egui::SidePanel::left("sidebar_nav")
                .resizable(false)
                .exact_width(204.0)
                .frame(
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(29, 30, 37))
                        .inner_margin(16.0),
                )
                .show(ctx, |ui| {
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.image((self.logo.id(), egui::vec2(40.0, 40.0)));
                        ui.label(
                            egui::RichText::new("Iseng PDF")
                                .size(22.0)
                                .strong()
                                .color(egui::Color32::WHITE),
                        );
                    });
                    ui.add_space(24.0);
                    for (tab, label) in [
                        (ActiveTab::Reader, "Baca PDF"),
                        (
                            if matches!(self.state.active_tab, ActiveTab::Split | ActiveTab::Edit) {
                                self.state.active_tab
                            } else {
                                ActiveTab::Extract
                            },
                            "Atur halaman",
                        ),
                        (ActiveTab::Merge, "Gabung dokumen"),
                        (ActiveTab::Images, "Gambar dan PDF"),
                        (ActiveTab::OfficeToPdf, "Office ke PDF"),
                        (ActiveTab::DpiOptimize, "Optimasi PDF"),
                        (ActiveTab::Settings, "Pengaturan"),
                    ] {
                        let selected = self.state.active_tab == tab;
                        if tab == ActiveTab::Settings {
                            ui.add_space(8.0);
                            ui.separator();
                        }
                        let (rect, response) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 42.0),
                            egui::Sense::click(),
                        );
                        let fill = if selected {
                            crate::theme::ACCENT
                        } else if response.hovered() {
                            egui::Color32::from_rgb(56, 57, 68)
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(rect, 9.0, fill);
                        let color = if selected {
                            egui::Color32::WHITE
                        } else {
                            egui::Color32::from_rgb(217, 218, 227)
                        };
                        ui.painter().text(
                            rect.left_center() + egui::vec2(14.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            label,
                            egui::FontId::proportional(15.0),
                            color,
                        );
                        if response
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.state.active_tab = tab;
                        }
                    }
                });
        }
        // Bottom Panel: Progress bar, Cancel & Log Status
        egui::TopBottomPanel::bottom("status_panel")
            .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(12.0))
            .show(ctx, |ui| {
                if self.state.is_busy {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::ProgressBar::new(self.state.progress_fraction)
                                .text(&self.state.progress_label)
                                .desired_width(ui.available_width() - 100.0),
                        );
                        if ui.button("Batalkan").clicked() {
                            if let Some(job) = &self.state.active_job {
                                job.cancel_flag
                                    .store(true, std::sync::atomic::Ordering::SeqCst);
                            }
                        }
                    });
                }
                if let Some((ok, msg)) = &self.state.last_banner {
                    let color = if *ok {
                        egui::Color32::from_rgb(46, 160, 67)
                    } else {
                        egui::Color32::from_rgb(218, 54, 51)
                    };
                    ui.colored_label(color, msg);
                }

                ui.collapsing("Riwayat aktivitas", |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(120.0)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for line in &self.state.logs {
                                ui.monospace(line);
                            }
                        });
                });
            });

        if self.state.active_tab != ActiveTab::Edit {
            self.state.editor.clear_secret();
        }
        // Central Panel
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(24.0))
            .show(ctx, |ui| {
                if matches!(
                    self.state.active_tab,
                    ActiveTab::Split | ActiveTab::Extract | ActiveTab::Edit
                ) {
                    ui.heading("Atur halaman");
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(
                            &mut self.state.active_tab,
                            ActiveTab::Edit,
                            "Susun dan edit",
                        );
                        if ui
                            .selectable_label(
                                self.state.active_tab == ActiveTab::Extract,
                                "Ambil halaman pilihan",
                            )
                            .clicked()
                        {
                            self.state.active_tab = ActiveTab::Extract;
                        }
                        if ui
                            .selectable_label(
                                self.state.active_tab == ActiveTab::Split,
                                "Pisah jadi beberapa PDF",
                            )
                            .clicked()
                        {
                            self.state.active_tab = ActiveTab::Split;
                        }
                    });
                }
                if self.state.active_tab == ActiveTab::Reader {
                    self.state.reader.show(ui, Some(&self.logo));
                    if let Some((tab, path, n)) = self.state.reader.action.take() {
                        self.state.active_tab = tab;
                        match tab {
                            ActiveTab::Extract => {
                                let mut f = gui::build_pdf_entry(path);
                                f.page_range_input = n.to_string();
                                self.state.page_files.push(f);
                            }
                            ActiveTab::Merge => {
                                self.state.merge_files.insert(0, gui::build_pdf_entry(path))
                            }
                            _ => gui::handle_dropped_files(&mut self.state, vec![path]),
                        }
                    }
                    return;
                }
                egui::ScrollArea::vertical()
                    .id_salt(self.state.active_tab as u8)
                    .show(ui, |ui| match self.state.active_tab {
                        ActiveTab::Reader => unreachable!(),
                        ActiveTab::Edit => gui::edit::render(ui, &mut self.state, &self.tx),
                        ActiveTab::Images => gui::images::render(ui, &mut self.state, &self.tx),
                        ActiveTab::Extract => gui::extract::render(ui, &mut self.state, &self.tx),
                        ActiveTab::Merge => gui::merge::render(ui, &mut self.state, &self.tx),
                        ActiveTab::Split => gui::split::render(ui, &mut self.state, &self.tx),
                        ActiveTab::OfficeToPdf => {
                            gui::convert::render(ui, &mut self.state, &self.tx)
                        }
                        ActiveTab::DpiOptimize => gui::dpi::render(ui, &mut self.state, &self.tx),
                        ActiveTab::Settings => gui::settings::render(ui, &mut self.state, ctx),
                    });
            });
        if let Some(preview) = &mut self.state.preview {
            let mut open = true;
            egui::Window::new("Pratinjau halaman")
                .open(&mut open)
                .default_width(560.0)
                .default_height(540.0)
                .show(ctx, |ui| preview.show(ui, None));
            if !open {
                self.state.preview = None;
            }
        }
    }
}

fn settings_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("pdftoolkit_settings.json")))
        .unwrap_or_else(|| PathBuf::from("pdftoolkit_settings.json"))
}

pub fn save_settings(settings: &AppSettings) {
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(settings_path(), json);
    }
}

fn load_settings() -> AppSettings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
