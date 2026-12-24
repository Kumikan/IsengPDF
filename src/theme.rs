use eframe::egui::{self, Color32};

pub const ACCENT: Color32 = Color32::from_rgb(197, 45, 56);

pub fn apply(ctx: &egui::Context, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = if dark {
        Color32::from_rgb(37, 38, 46)
    } else {
        Color32::from_rgb(249, 248, 246)
    };
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke.color = Color32::WHITE;
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
    ] {
        widget.rounding = egui::Rounding::same(7.0);
    }
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
        style.spacing.item_spacing = egui::vec2(9.0, 9.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style
            .text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::proportional(29.0));
    });
}

pub fn primary(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).strong().color(Color32::WHITE))
        .min_size(egui::vec2(110.0, 36.0))
        .fill(ACCENT)
}

pub fn drop_hint(ui: &mut egui::Ui, label: &str) {
    let fill = if ui.visuals().dark_mode {
        Color32::from_rgb(49, 50, 60)
    } else {
        Color32::from_rgb(240, 238, 235)
    };
    egui::Frame::group(ui.style())
        .fill(fill)
        .inner_margin(18.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(16.0);
                ui.label(egui::RichText::new(label).size(17.0));
                ui.add_space(16.0);
            });
        });
}
