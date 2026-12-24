use crate::{
    pdf::{
        edit::*,
        extract::{inspect_pdf_page_count, MergeSource},
    },
    state::{AppState, WorkerMessage},
    theme,
    utils::{files::is_pdf_file, jobs::spawn_worker},
};
use crossbeam_channel::Sender;
use eframe::egui;
use std::path::PathBuf;

#[derive(Clone)]
struct Sheet {
    path: PathBuf,
    num: u32,
    angle: i64,
}

#[derive(Default)]
pub struct Editor {
    list: Vec<Sheet>,
    opt: Options,
    error: String,
    password: String,
    repeat: String,
    locked: bool,
}
impl Editor {
    pub fn add(&mut self, paths: Vec<PathBuf>) {
        self.error.clear();
        for path in paths.into_iter().filter(|p| is_pdf_file(p)) {
            match inspect_pdf_page_count(&path) {
                Ok(n) if n > 0 && n <= 65535 => self.list.extend((1..=n).map(|num| Sheet {
                    path: path.clone(),
                    num,
                    angle: 0,
                })),
                _ => {
                    self.error =
                        "Ada PDF kosong, terkunci, terlalu besar, atau rusak yang dilewati.".into()
                }
            }
        }
    }
    pub fn clear_secret(&mut self) {
        self.password.clear();
        self.repeat.clear();
        self.locked = false;
    }
}

fn group(list: &[Sheet]) -> Vec<MergeSource> {
    let mut sources: Vec<MergeSource> = Vec::new();
    for p in list {
        if let Some(last) = sources.last_mut().filter(|s| s.path == p.path) {
            last.pages.push(p.num);
        } else {
            sources.push(MergeSource {
                path: p.path.clone(),
                pages: vec![p.num],
            });
        }
    }
    sources
}

pub fn render(ui: &mut egui::Ui, state: &mut AppState, tx: &Sender<WorkerMessage>) {
    let ed = &mut state.editor;
    ui.horizontal_wrapped(|ui| {
        if ui.button("+ Tambah PDF").clicked() {
            if let Some(paths) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .pick_files()
            {
                ed.add(paths);
            }
        }
        if ui.button("Kosongkan daftar").clicked() {
            *ed = Editor::default();
        }
        ui.label(format!("{} halaman", ed.list.len()));
    });
    if !ed.error.is_empty() {
        ui.colored_label(ui.visuals().error_fg_color, &ed.error);
    }
    if ed.list.is_empty() {
        theme::drop_hint(ui, "Seret satu atau beberapa PDF untuk menyusun halaman.");
        return;
    }
    ui.label("Seret nomor urut untuk memindahkan halaman. Pratinjau menampilkan sumber asli.");
    let mut movement = None;
    let mut duplicate = None;
    let mut remove = None;
    let len = ed.list.len();
    egui::ScrollArea::vertical()
        .id_salt("urutan")
        .max_height(190.)
        .show_rows(ui, 32., len, |ui, range| {
            for i in range {
                let p = &mut ed.list[i];
                let row = ui
                    .horizontal(|ui| {
                        ui.dnd_drag_source(ui.id().with(i), i, |ui| {
                            ui.strong(format!("#{}", i + 1))
                        });
                        ui.add_sized(
                            [150., 28.],
                            egui::Label::new(
                                p.path.file_name().unwrap_or_default().to_string_lossy(),
                            )
                            .truncate(),
                        );
                        if ui.small_button(format!("Lihat hlm. {}", p.num)).clicked() {
                            let mut reader = super::reader::Reader::from_path(p.path.clone());
                            reader.go_to(p.num as u16);
                            state.preview = Some(reader);
                        }
                        if ui.small_button(format!("Putar {}°", p.angle)).clicked() {
                            p.angle = (p.angle + 90) % 360;
                        }
                        if ui.small_button("Salin").clicked() {
                            duplicate = Some(i);
                        }
                        if ui.small_button("Hapus").clicked() {
                            remove = Some(i);
                        }
                        if i > 0 && ui.small_button("Naik").clicked() {
                            movement = Some((i, i - 1));
                        }
                        if i + 1 < len && ui.small_button("Turun").clicked() {
                            movement = Some((i, i + 1));
                        }
                    })
                    .response;
                if row.dnd_hover_payload::<usize>().is_some() {
                    ui.painter().hline(
                        row.rect.x_range(),
                        row.rect.bottom(),
                        ui.visuals().selection.stroke,
                    );
                }
                if let Some(from) = row.dnd_release_payload::<usize>() {
                    movement = Some((*from, i));
                }
            }
        });
    if let Some(i) = remove {
        ed.list.remove(i);
    } else if let Some(i) = duplicate {
        ed.list.insert(i + 1, ed.list[i].clone());
    } else if let Some((from, to)) = movement.filter(|(f, _)| *f < len) {
        let p = ed.list.remove(from);
        ed.list.insert(to, p);
    }
    if ed.list.is_empty() {
        return;
    }
    ui.separator();
    let opt = &mut ed.opt;
    ui.horizontal_wrapped(|ui| {
        ui.label("Kertas");
        for (i, l) in ["Asli", "A4", "F4 (210 × 330 mm)", "Letter"]
            .iter()
            .enumerate()
        {
            ui.selectable_value(&mut opt.paper, i, *l);
        }
        ui.label("Potong tiap sisi");
        ui.add(
            egui::DragValue::new(&mut opt.margin)
                .range(0..=100)
                .suffix(" mm"),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Watermark");
        ui.add(
            egui::TextEdit::singleline(&mut opt.mark)
                .hint_text("Teks Latin dasar, opsional")
                .char_limit(80)
                .desired_width(220.),
        );
        ui.checkbox(&mut opt.numbers, "Nomor halaman di bawah");
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button("Gambar tanda tangan").clicked() {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Gambar", &["png", "jpg", "jpeg"])
                .pick_file()
            {
                opt.signature = Some(p);
                opt.sign_page = ed.list.len();
            }
        }
        if opt.signature.is_some() {
            ui.label("Kanan bawah halaman");
            ui.add(egui::DragValue::new(&mut opt.sign_page).range(1..=ed.list.len()));
            if ui.button("Lepas").clicked() {
                opt.signature = None;
            }
        }
    });
    if ui
        .checkbox(&mut ed.locked, "Lindungi salinan dengan kata sandi")
        .changed()
        && !ed.locked
    {
        ed.clear_secret();
    }
    if ed.locked {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut ed.password)
                    .password(true)
                    .hint_text("Kata sandi")
                    .desired_width(190.),
            );
            ui.add(
                egui::TextEdit::singleline(&mut ed.repeat)
                    .password(true)
                    .hint_text("Ulangi kata sandi")
                    .desired_width(190.),
            );
        });
    }
    let valid = !ed.locked
        || (!ed.password.trim().is_empty() && ed.password == ed.repeat && ed.password.len() <= 127);
    if !valid {
        ui.label("Isi dua kata sandi yang sama, maksimal 127 byte.");
    }
    ui.label("Salinan hanya memuat halaman. Anotasi, formulir, penanda dan tanda tangan digital tidak ikut. Potong hanya menyembunyikan margin.");
    if ui
        .add_enabled(
            valid && !state.is_busy,
            theme::primary("Simpan salinan PDF"),
        )
        .clicked()
    {
        let Some(out) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name("susunan.pdf")
            .save_file()
        else {
            return;
        };
        if out.exists() {
            ed.error = "Pilih nama baru agar berkas lama tetap aman.".into();
            return;
        }
        let sources = group(&ed.list);
        let angles: Vec<_> = ed.list.iter().map(|p| p.angle).collect();
        let options = ed.opt.clone();
        let password = std::mem::take(&mut ed.password);
        ed.clear_secret();
        ed.error.clear();
        spawn_worker(state, tx, move |cancel, tx| {
            let result = (|| -> anyhow::Result<()> {
                let mut doc = compose(&sources, &angles, &options, &cancel)?;
                if !password.is_empty() {
                    protect(&mut doc, &password)?;
                }
                save(doc, &out, &cancel)
            })();
            let _ = tx.send(WorkerMessage::Finished {
                success: result.is_ok(),
                summary: match result {
                    Ok(()) => format!("Salinan tersimpan, {} halaman.", angles.len()),
                    Err(e) => e.to_string(),
                },
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_layout_and_privacy() {
        let icon = image::load_from_memory(include_bytes!("../../assets/IsengPDF.png"))
            .unwrap()
            .thumbnail(128, 128)
            .to_rgba8();
        for dark_mode in [false, true] {
            let ctx = egui::Context::default();
            let mut app = crate::app::IsengPdfApp::with_context(
                &ctx,
                &icon,
                crate::state::AppSettings {
                    dark_mode,
                    default_output_dir: None,
                },
            );
            let ed = &mut app.state.editor;
            ed.locked = true;
            ed.password = "uji".into();
            for num in 1..=30 {
                ed.list.push(Sheet {
                    path: "nama dokumen yang sangat panjang untuk pengujian.pdf".into(),
                    num,
                    angle: 270,
                });
            }
            app.state.dpi_mode = crate::state::DpiMode::Target;
            for (w, h) in [(960., 640.), (1200., 760.)] {
                for tab in [
                    crate::state::ActiveTab::Edit,
                    crate::state::ActiveTab::DpiOptimize,
                    crate::state::ActiveTab::Settings,
                ] {
                    app.state.active_tab = tab;
                    for _ in 0..2 {
                        let frame = ctx.run(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(w, h),
                                )),
                                ..Default::default()
                            },
                            |ctx| app.draw(ctx),
                        );
                        assert!(frame.shapes.len() > 10);
                        for shape in frame.shapes {
                            if let egui::Shape::Text(t) = shape.shape {
                                assert!(
                                    t.pos.x + t.galley.size().x <= w + 1.,
                                    "{} keluar layar",
                                    t.galley.text()
                                );
                                assert_ne!(t.galley.text(), "uji");
                            }
                        }
                    }
                }
                assert!(app.state.editor.password.is_empty());
            }
        }
    }
}
