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
    texture: Option<egui::TextureHandle>,
    error: Option<String>,
}

impl Reader {
    pub fn from_path(path: PathBuf) -> Self {
        let mut reader = Self::default();
        reader.open(path);
        reader
    }

    pub fn open(&mut self, path: PathBuf) {
        *self = Self {
            focus: self.focus,
            reset_scroll: true,
            fit_zoom: 1.0,
            path: Some(path),
            page: 1,
            zoom: 0.0,
            ..Default::default()
        };
    }

    fn load(&mut self, ctx: &egui::Context) -> Result<()> {
        let pdf = bind_pdfium()?.load_pdf_from_file(self.path.as_ref().unwrap(), None)?;
        self.count = pdf.pages().len();
        ensure!(self.count > 0, "PDF kosong");
        let page = pdf.pages().get(self.page - 1)?;
        let config = PdfRenderConfig::new()
            .set_target_width((1440.0 * self.zoom.max(1.0)) as i32)
            .set_maximum_height(3200);
        let image = page.render_with_config(&config)?.as_image().to_rgba8();
        let pixels = egui::ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        );
        self.texture = Some(ctx.load_texture("Halaman PDF", pixels, egui::TextureOptions::LINEAR));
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
            ui.horizontal(|ui| {
                if ui.button("Buka PDF").clicked() {
                    self.pick();
                }
                if ui
                    .button(if self.focus {
                        "Keluar fokus (Esc)"
                    } else {
                        "Mode fokus"
                    })
                    .clicked()
                {
                    self.focus = !self.focus;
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
        let before = (self.page, self.zoom);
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
        if before.0 != self.page || before.1.max(1.0) != self.zoom.max(1.0) {
            self.texture = None;
            self.error = None;
        }
        if self.texture.is_none() && self.error.is_none() {
            if let Err(err) = self.load(ui.ctx()) {
                self.error = Some(format!("{err:#}"));
            }
            ui.ctx().request_repaint();
        }
        if let Some(error) = &self.error {
            ui.label(error);
        }
        if let Some(texture) = &self.texture {
            let bg = if ui.visuals().dark_mode {
                egui::Color32::from_rgb(23, 24, 30)
            } else {
                egui::Color32::from_rgb(226, 226, 230)
            };
            egui::Frame::none()
                .fill(bg)
                .rounding(10.0)
                .inner_margin(14.0)
                .show(ui, |ui| {
                    let viewport = ui.available_size().max(egui::vec2(1.0, 1.0));
                    let original = texture.size_vec2();
                    let scale = viewport.x / original.x;
                    self.fit_zoom = (viewport.y / original.y / scale).min(1.0);
                    let size = original
                        * if self.zoom == 0.0 {
                            scale * self.fit_zoom
                        } else {
                            scale * self.zoom
                        };
                    let mut scroll = egui::ScrollArea::both().auto_shrink([false, false]);
                    if before.0 != self.page || before.1 != self.zoom || self.reset_scroll {
                        scroll = scroll
                            .scroll_offset(egui::vec2(((size.x - viewport.x) * 0.5).max(0.0), 0.0));
                        self.reset_scroll = false;
                    }
                    scroll.show(ui, |ui| {
                        let (area, _) =
                            ui.allocate_exact_size(viewport.max(size), egui::Sense::hover());
                        let page = egui::Rect::from_center_size(area.center(), size);
                        ui.painter().image(
                            texture.id(),
                            page,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    });
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
                texture: Some(texture),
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
