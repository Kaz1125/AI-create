//! Look and feel: dark theme with NVIDIA-like green accent, roomier spacing, card frames.

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

pub const ACCENT: Color32 = Color32::from_rgb(118, 185, 0);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(58, 92, 0);
pub const WARN: Color32 = Color32::from_rgb(240, 190, 60);
pub const INFO: Color32 = Color32::from_rgb(120, 170, 255);
pub const ERR: Color32 = Color32::from_rgb(255, 120, 110);
pub const BG: Color32 = Color32::from_rgb(22, 24, 27);
pub const PANEL: Color32 = Color32::from_rgb(30, 33, 37);
pub const CARD: Color32 = Color32::from_rgb(37, 41, 46);
pub const CARD_HI: Color32 = Color32::from_rgb(46, 52, 40);
pub const CARD_PENDING: Color32 = Color32::from_rgb(56, 50, 32);
pub const MUTED: Color32 = Color32::from_rgb(150, 156, 164);

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(18, 20, 22);
    v.faint_bg_color = Color32::from_rgb(34, 37, 41);
    v.selection.bg_fill = ACCENT_DIM;
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = INFO;
    let r = CornerRadius::same(6);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = r;
    }
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(48, 53, 59);
    v.widgets.inactive.bg_fill = Color32::from_rgb(48, 53, 59);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(60, 67, 74);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.weak_bg_fill = ACCENT_DIM;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 7.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.interact_size.y = 26.0;
        use egui::{FontFamily::Proportional, FontId, TextStyle};
        s.text_styles.insert(TextStyle::Body, FontId::new(14.5, Proportional));
        s.text_styles.insert(TextStyle::Button, FontId::new(14.5, Proportional));
        s.text_styles.insert(TextStyle::Small, FontId::new(12.0, Proportional));
        s.text_styles.insert(TextStyle::Heading, FontId::new(22.0, Proportional));
    });
}

pub fn card_frame(fill: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .stroke(Stroke::new(1.0, Color32::from_rgb(52, 57, 63)))
}

/// A titled card that fills the available width.
pub fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let r = card_frame(CARD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if !title.is_empty() {
            ui.label(RichText::new(title).size(16.5).strong().color(Color32::from_rgb(225, 230, 235)));
            ui.add_space(4.0);
        }
        add(ui)
    });
    ui.add_space(10.0);
    r.inner
}

/// Page title plus a one-line description.
pub fn page_header(ui: &mut egui::Ui, title: &str, desc: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(title).size(24.0).strong().color(Color32::WHITE));
    if !desc.is_empty() {
        ui.label(RichText::new(desc).color(MUTED));
    }
    ui.add_space(10.0);
}

/// Small coloured pill.
pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.22))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.5).color(color));
        });
}

pub fn primary_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into()).strong().color(Color32::WHITE)).fill(Color32::from_rgb(76, 128, 0))
}
