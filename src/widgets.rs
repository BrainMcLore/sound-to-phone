//! Hand-drawn controls and the palette of an enamelled pocket radio.

use eframe::egui::{self, *};

pub const BODY: Color32 = Color32::from_rgb(0xd3, 0xe2, 0xda);
pub const RAISED: Color32 = Color32::from_rgb(0xf0, 0xf6, 0xf2);
pub const LINE: Color32 = Color32::from_rgb(0xa9, 0xbf, 0xb3);
pub const INK: Color32 = Color32::from_rgb(0x14, 0x27, 0x1f);
pub const MUTED: Color32 = Color32::from_rgb(0x46, 0x60, 0x55);
/// Only for "a phone is listening".
pub const SIGNAL: Color32 = Color32::from_rgb(0xc4, 0x36, 0x1e);

pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Bahnschrift, the road sign face that comes with Windows, then egui's own fonts.
pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\Fonts\\";
    if let Some(bytes) = ["bahnschrift.ttf", "segoeui.ttf"].iter().find_map(|f| std::fs::read(dir.clone() + f).ok()) {
        fonts.font_data.insert("system".into(), FontData::from_owned(bytes).into());
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "system".into());
    }
    ctx.set_fonts(fonts);
}

fn focus_ring(ui: &Ui, r: &Response, radius: f32) {
    if r.has_focus() {
        ui.painter().rect_stroke(r.rect.expand(3.0), radius + 3.0, Stroke::new(1.5_f32, INK), StrokeKind::Middle);
    }
}

pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let (rect, mut r) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    r.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *on, label));
    ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, label, font(15.0), INK);
    let track = Rect::from_center_size(rect.right_center() - vec2(22.0, 0.0), vec2(44.0, 24.0));
    let t = ui.ctx().animate_bool(r.id, *on);
    ui.painter().rect_filled(track, 12.0, LINE.lerp_to_gamma(INK, t));
    let x = egui::lerp(track.left() + 12.0..=track.right() - 12.0, t);
    ui.painter().circle_filled(pos2(x, track.center().y), 8.0, RAISED);
    focus_ring(ui, &r, 8.0);
    r.on_hover_cursor(CursorIcon::PointingHand)
}

/// Station buttons: one is always pressed.
pub fn tabs(ui: &mut Ui, labels: [&str; 3], selected: &mut usize) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let width = rect.width() / 3.0;
    for (i, label) in labels.into_iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + vec2(width * i as f32, 0.0), vec2(width, rect.height()));
        let r = ui.interact(cell, ui.id().with(("tab", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, *selected == i, label));
        if r.clicked() {
            *selected = i;
        }
        let on = *selected == i;
        if on {
            ui.painter().rect_filled(cell, 8.0, INK);
        }
        let color = if on { BODY } else if r.hovered() { INK } else { MUTED };
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, label, font(15.0), color);
        focus_ring(ui, &r, 8.0);
    }
    ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0_f32, LINE), StrokeKind::Outside);
}

pub fn button(ui: &mut Ui, label: &str) -> Response {
    let text = ui.painter().layout_no_wrap(label.into(), font(14.0), INK);
    let (rect, r) = ui.allocate_exact_size(vec2(text.size().x + 24.0, 32.0), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    if r.hovered() {
        ui.painter().rect_filled(rect, 8.0, LINE.gamma_multiply(0.5));
    }
    ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0_f32, INK), StrokeKind::Inside);
    ui.painter().galley(rect.center() - text.size() / 2.0, text, INK);
    focus_ring(ui, &r, 8.0);
    r.on_hover_cursor(CursorIcon::PointingHand)
}

/// Title bar button drawn from line segments around its centre.
pub fn chrome_button(ui: &mut Ui, rect: Rect, label: &str, lines: &[[Vec2; 2]]) -> Response {
    let r = ui.interact(rect, ui.id().with(("chrome", lines.len())), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    if r.hovered() {
        ui.painter().rect_filled(rect, 0.0, LINE);
    }
    for [a, b] in lines {
        ui.painter().line_segment([rect.center() + *a, rect.center() + *b], Stroke::new(1.2_f32, INK));
    }
    focus_ring(ui, &r, 0.0);
    r.on_hover_text(label)
}

pub fn qr(ui: &Ui, center: Pos2, side: f32, text: &str) {
    let Ok(code) = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium) else { return };
    let n = code.size();
    // Whole physical pixels keep the edges sharp for the camera.
    let ppp = ui.ctx().pixels_per_point();
    let cell = (side * ppp / n as f32).floor() / ppp;
    let start = ((center - Vec2::splat(cell * n as f32 / 2.0)).to_vec2() * ppp).round() / ppp;
    for y in 0..n {
        for x in 0..n {
            if code.get_module(x, y) {
                let min = start.to_pos2() + vec2(x as f32, y as f32) * cell;
                ui.painter().rect_filled(Rect::from_min_size(min, Vec2::splat(cell)), 0.0, INK);
            }
        }
    }
}

pub const COLUMNS: usize = 44;

/// Speaker grille. Loudness runs from the PC side on the left to the phone side on the right.
pub fn grille(ui: &Ui, rect: Rect, levels: &[f32; COLUMNS], listening: bool) {
    const ROWS: usize = 5;
    let gap = rect.width() / COLUMNS as f32;
    for (column, level) in levels.iter().enumerate() {
        for row in 0..ROWS {
            let distance = (row as f32 - 2.0).abs() / 2.0;
            let size = 1.2 + 2.0 * (level.min(1.0).sqrt() * 1.5 - distance * 0.5).clamp(0.0, 1.0);
            let at = pos2(rect.left() + gap * (column as f32 + 0.5), rect.center().y + gap * (row as f32 - 2.0));
            ui.painter().circle_filled(at, size, if listening && *level > 0.001 { SIGNAL } else { INK });
        }
    }
}
