use crate::pdf::dpi::bind_pdfium;
use anyhow::{ensure, Result};
use eframe::egui;
use pdfium_render::prelude::*;
use std::path::PathBuf;

#[derive(Default)]
pub struct Reader {
    pub focus: bool,
    reset_scroll: bool,
    fit_zoom: f32,
    path: Option<PathBuf>,
    page: u16,
    count: u16,
    zoom: f32,
    textures: std::collections::BTreeMap<u16, egui::TextureHandle>,
    ratios: Vec<f32>,
    offset: egui::Vec2,
    marks: std::collections::BTreeSet<u16>,
    notice: String,
    pub action: Option<(crate::state::ActiveTab, PathBuf, u16)>,
    error: Option<String>,
}

fn marks_file(path: &std::path::Path) -> Option<PathBuf> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    path.canonicalize().ok()?.hash(&mut hash);
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("IsengPDF/Bookmarks")
            .join(format!("{:016x}.json", hash.finish())),
    )
}
impl Reader {
    fn toggle_mark(&mut self) -> Result<()> {
        let file = marks_file(self.path.as_ref().unwrap())
            .ok_or_else(|| anyhow::anyhow!("Lokasi tidak tersedia"))?;
        let mut marks = self.marks.clone();
        if !marks.remove(&self.page) {
            marks.insert(self.page);
        }
        if marks.is_empty() {
            std::fs::remove_file(file)?;
        } else {
            let dir = file.parent().unwrap();
            std::fs::create_dir_all(dir)?;
            let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
            serde_json::to_writer(&mut tmp, &marks)?;
            tmp.persist(file)?;
        }
        self.marks = marks;
        Ok(())
    }

    pub fn from_path(path: PathBuf) -> Self {
        let mut reader = Self::default();
        reader.open(path);
        reader
    }

    pub fn open(&mut self, path: PathBuf) {
        let marks = marks_file(&path)
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        *self = Self {
            marks,
            focus: self.focus,
            reset_scroll: true,
            fit_zoom: 1.0,
            path: Some(path),
            page: 1,
            zoom: 0.0,
            ..Default::default()
        };
    }

    pub fn go_to(&mut self, page: u16) {
        self.page = page;

        self.reset_scroll = true;
    }
    fn dimensions(&mut self) -> Result<()> {
        let pdf = bind_pdfium()?.load_pdf_from_file(self.path.as_ref().unwrap(), None)?;
        self.count = pdf.pages().len();
        ensure!(self.count > 0, "PDF kosong");
        self.page = self.page.clamp(1, self.count);
        self.marks.retain(|p| *p > 0 && *p <= self.count);
        self.ratios = pdf
            .pages()
            .page_sizes()?
            .iter()
            .map(|r| (r.height().value / r.width().value).clamp(0.02, 100.))
            .collect();
        Ok(())
    }
    fn load(&mut self, ctx: &egui::Context, n: u16) -> Result<()> {
        let pdf = bind_pdfium()?.load_pdf_from_file(self.path.as_ref().unwrap(), None)?;
        let page = pdf.pages().get(n - 1)?;
        let config = PdfRenderConfig::new()
            .set_target_width((1440.0 * self.zoom.clamp(1., 2.)) as i32)
            .set_maximum_height(3200);
        let image = page.render_with_config(&config)?.as_image().to_rgba8();
        let pixels = egui::ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        );
        self.textures.insert(
            n,
            ctx.load_texture("Halaman PDF", pixels, egui::TextureOptions::LINEAR),
        );
        Ok(())
    }

    fn pick(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_file()
        {
            self.open(path);
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, logo: Option<&egui::TextureHandle>) {
        if let Some(logo) = logo {
            if self.path.is_none() {
                ui.vertical_centered(|ui| {
                    ui.add_space(((ui.available_height() - 238.0) * 0.5).max(0.0));
                    ui.image((logo.id(), egui::vec2(92.0, 92.0)));
                    ui.heading("Baca PDF");
                    ui.label("Seret dokumen ke jendela ini atau pilih dari komputer.");
                    ui.add_space(8.0);
                    if ui.add(crate::theme::primary("Buka PDF")).clicked() {
                        self.pick();
                    }
                });
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Buka PDF").clicked() {
                    self.pick();
                }
                if ui
                    .button(if self.focus {
                        "Keluar fokus (Esc)"
                    } else {
                        "Mode fokus (F11)"
                    })
                    .clicked()
                {
                    self.focus = !self.focus;
                }
                if let Some(path) = self.path.clone() {
                    if ui.button("Cetak (Ctrl+P)").clicked()
                        || ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::P))
                    {
                        self.notice = if crate::desktop::print(&path, self.page).is_err() {
                            "Pencetakan gagal.".into()
                        } else {
                            String::new()
                        };
                    }
                    if ui
                        .button(if self.marks.contains(&self.page) {
                            "Hapus penanda"
                        } else {
                            "Tandai halaman"
                        })
                        .clicked()
                    {
                        self.notice = if self.toggle_mark().is_err() {
                            "Penanda gagal disimpan.".into()
                        } else {
                            String::new()
                        };
                    }
                    ui.menu_button(format!("Penanda ({})", self.marks.len()), |ui| {
                        if self.marks.is_empty() {
                            ui.label("Belum ada penanda.");
                        }
                        egui::ScrollArea::vertical()
                            .max_height(240.)
                            .show(ui, |ui| {
                                for n in &self.marks {
                                    if ui.button(format!("Halaman {n}")).clicked() {
                                        self.page = *n;
                                        self.reset_scroll = true;
                                        ui.close_menu();
                                    }
                                }
                            });
                    });
                    use crate::state::ActiveTab::*;
                    ui.menu_button("Olah PDF", |ui| {
                        for (label, tab) in [
                            ("Ambil halaman ini", Extract),
                            ("Gabungkan", Merge),
                            ("Susun dan edit", Edit),
                            ("Optimasi PDF", DpiOptimize),
                        ] {
                            if ui.button(label).clicked() {
                                self.action = Some((tab, path.clone(), self.page));
                                self.focus = false;
                                ui.close_menu();
                            }
                        }
                    });
                }
                if ui.button("Tutup").clicked() {
                    *self = Self::default();
                }
            });
        }
        let Some(path) = &self.path else {
            return;
        };
        ui.add(
            egui::Label::new(
                egui::RichText::new(path.file_name().unwrap_or_default().to_string_lossy())
                    .strong(),
            )
            .truncate(),
        )
        .on_hover_text(path.display().to_string());
        if !self.notice.is_empty() {
            ui.label(&self.notice);
        }
        if self.ratios.is_empty() && self.error.is_none() {
            if self.dimensions().is_err() {
                self.error = Some("PDF tidak dapat dibuka.".into());
            }
        }
        if self.ratios.is_empty() {
            ui.label("PDF kosong, terkunci, atau tidak dapat dibaca.");
            return;
        }
        let before = (self.page, self.zoom);
        if self.count > 0
            && !ui.ctx().wants_keyboard_input()
            && (logo.is_none()
                || ui.ctx().layer_id_at(ui.clip_rect().center()) == Some(ui.layer_id()))
        {
            ui.input(|i| {
                if i.key_pressed(egui::Key::PageDown)
                    || i.key_pressed(egui::Key::ArrowRight)
                    || i.key_pressed(egui::Key::ArrowDown)
                {
                    self.page = self.page.saturating_add(1).min(self.count);
                }
                if i.key_pressed(egui::Key::PageUp)
                    || i.key_pressed(egui::Key::ArrowLeft)
                    || i.key_pressed(egui::Key::ArrowUp)
                {
                    self.page = self.page.saturating_sub(1).max(1);
                }
                if i.key_pressed(egui::Key::Home) {
                    self.page = 1;
                }
                if i.key_pressed(egui::Key::End) {
                    self.page = self.count;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.page > 1, egui::Button::new("Sebelumnya"))
                .clicked()
            {
                self.page -= 1;
            }
            ui.add(egui::DragValue::new(&mut self.page).range(1..=self.count.max(1)));
            ui.label(format!("/ {}", self.count));
            if ui
                .add_enabled(self.page < self.count, egui::Button::new("Berikutnya"))
                .clicked()
            {
                self.page += 1;
            }
            ui.separator();
            let current_zoom = if self.zoom == 0.0 {
                self.fit_zoom
            } else {
                self.zoom
            };
            if ui.button("-").clicked() {
                self.zoom = (current_zoom * 0.85).max(0.01);
            }
            if self.zoom == 0.0 {
                ui.label("Pas");
            } else {
                ui.label(format!("{:.0}%", self.zoom * 100.0));
            }
            if ui.button("+").clicked() {
                self.zoom = (current_zoom / 0.85).min(2.5);
            }
            if ui.button("Pas lebar").clicked() {
                self.zoom = 1.0;
            }
            if ui.button("Pas halaman").clicked() {
                self.zoom = 0.0;
            }
        });

        let bg = if ui.visuals().dark_mode {
            egui::Color32::from_rgb(23, 24, 30)
        } else {
            egui::Color32::from_rgb(226, 226, 230)
        };
        egui::Frame::none()
            .fill(bg)
            .rounding(10.)
            .inner_margin(14.)
            .show(ui, |ui| {
                let view = ui.available_size().max(egui::vec2(1., 1.));
                let rect = egui::Rect::from_min_size(ui.cursor().min, view);
                let mut anchor = None;
                if ui.rect_contains_pointer(rect) {
                    ui.input(|i| {
                        if i.modifiers.ctrl && i.raw_scroll_delta.y != 0. {
                            anchor = i.pointer.hover_pos().map(|p| p - rect.min);
                            let z = if self.zoom == 0. {
                                self.fit_zoom
                            } else {
                                self.zoom
                            };
                            self.zoom =
                                (z * 1.15f32.powf(i.raw_scroll_delta.y.signum())).clamp(0.01, 3.);
                        }
                    });
                }
                if before.1.max(1.) != self.zoom.max(1.) {
                    self.textures.clear();
                }
                let layout = |zoom: f32| {
                    let mut top = 0.;
                    let mut boxes = Vec::with_capacity(self.ratios.len());
                    let width = view.x * zoom.max(1.);
                    for ratio in &self.ratios {
                        let w = if zoom == 0. {
                            view.x.min(view.y / ratio)
                        } else {
                            view.x * zoom
                        };
                        let h = w * ratio;
                        let slot = h.max(view.y);
                        boxes.push(egui::Rect::from_min_size(
                            egui::pos2((width - w) / 2., top + (slot - h) / 2.),
                            egui::vec2(w, h),
                        ));
                        top += slot + 14.;
                    }
                    (boxes, egui::vec2(width, (top - 14.).max(view.y)))
                };
                let (boxes, size) = layout(self.zoom);
                let mut scroll = egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .id_salt("pdf-pages");
                if let Some(cursor) = anchor {
                    let old = layout(before.1).0;
                    let point = (self.offset + cursor).to_pos2();
                    let idx = old
                        .partition_point(|r| r.bottom() < point.y)
                        .min(old.len() - 1);
                    let new = boxes[idx];
                    let offset = new.min.to_vec2()
                        + (point - old[idx].min) * (new.width() / old[idx].width())
                        - cursor;
                    scroll = scroll.scroll_offset(offset.max(egui::Vec2::ZERO).min(size - view));
                } else if self.reset_scroll || before != (self.page, self.zoom) {
                    let r = boxes[self.page as usize - 1];
                    scroll = scroll.scroll_offset(egui::vec2(
                        (size.x - view.x) * 0.5,
                        if r.height() <= view.y {
                            r.center().y - view.y / 2.
                        } else {
                            r.top()
                        },
                    ));
                }
                self.reset_scroll = false;
                let out = scroll.show_viewport(ui, |ui, vp| {
                    let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                    let current = boxes
                        .partition_point(|r| {
                            r.center().y + r.height().max(view.y) * 0.5 + 7. < vp.center().y
                        })
                        .min(boxes.len() - 1);
                    self.page = current as u16 + 1;
                    self.fit_zoom = (view.y / view.x / self.ratios[current]).min(1.);
                    self.textures
                        .retain(|n, _| boxes[*n as usize - 1].intersects(vp));
                    let mut loaded = false;
                    for (idx, r) in boxes.iter().enumerate().filter(|(_, r)| r.intersects(vp)) {
                        let n = idx as u16 + 1;
                        let page = r.translate(area.min.to_vec2());
                        if !self.textures.contains_key(&n) && !loaded {
                            loaded = true;
                            if self.load(ui.ctx(), n).is_err() {
                                self.error = Some("Halaman gagal dimuat.".into());
                            } else {
                                ui.ctx().request_repaint();
                            }
                        }
                        if let Some(t) = self.textures.get(&n) {
                            ui.painter().image(
                                t.id(),
                                page,
                                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                                egui::Color32::WHITE,
                            );
                        } else if let Some(e) = &self.error {
                            ui.painter().text(
                                page.center(),
                                egui::Align2::CENTER_CENTER,
                                e,
                                egui::FontId::default(),
                                ui.visuals().text_color(),
                            );
                        }
                    }
                });
                self.offset = out.state.offset;
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_marks_round_trip() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("test.pdf");
        std::fs::write(&file, [])?;
        let saved = marks_file(&file).unwrap();
        let mut reader = Reader::from_path(file.clone());
        assert!(!saved.exists());
        reader.page = 3;
        reader.toggle_mark()?;
        let mut reopened = Reader::from_path(file);
        assert!(reopened.marks.contains(&3));
        reopened.page = 3;
        reopened.toggle_mark()?;
        assert!(!saved.exists());
        Ok(())
    }
    #[test]
    fn arrows_move_across_pages() {
        let ctx = egui::Context::default();
        let tex = ctx.load_texture(
            "test",
            egui::ColorImage::new([100, 150], egui::Color32::WHITE),
            Default::default(),
        );
        let mut reader = Reader {
            path: Some("example.pdf".into()),
            page: 1,
            count: 2,
            ratios: vec![1.5, 1.5],
            textures: std::collections::BTreeMap::from([(1, tex.clone()), (2, tex)]),
            ..Default::default()
        };
        for (key, expected) in [
            (egui::Key::ArrowDown, 2),
            (egui::Key::ArrowRight, 2),
            (egui::Key::ArrowLeft, 1),
        ] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(960., 640.),
                )),
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                }],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| reader.show(ui, None));
            });
            assert_eq!(reader.page, expected);
        }
    }
    #[test]
    fn fitted_page_is_centered_in_the_reader() {
        let ctx = egui::Context::default();
        for (width, height, page_size) in [(960.0, 640.0, [100, 150]), (1200.0, 760.0, [150, 100])]
        {
            let texture = ctx.load_texture(
                "test",
                egui::ColorImage::new(page_size, egui::Color32::WHITE),
                Default::default(),
            );
            let id = texture.id();
            let mut reader = Reader {
                path: Some("test.pdf".into()),
                page: 1,
                count: 1,
                ratios: vec![page_size[1] as f32 / page_size[0] as f32],
                textures: std::collections::BTreeMap::from([(1, texture)]),
                ..Default::default()
            };
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, height),
                )),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| reader.show(ui, None));
            });
            let page = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Mesh(mesh) if mesh.texture_id == id => {
                        Some((mesh.calc_bounds(), shape.clip_rect))
                    }
                    _ => None,
                })
                .unwrap();
            assert!((page.0.center().x - width / 2.0).abs() < 1.0);
            assert!((page.0.center().y - page.1.center().y).abs() < 2.0);
            assert!(page.1.expand(1.0).contains_rect(page.0));
        }
    }
}
