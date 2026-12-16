use eframe::egui::{self, Color32, CornerRadius, Margin, Response, RichText, Stroke, Ui};

use crate::theme::Palette;

/// Shared horizontal inset for the top bar, page content and footer.
pub const CONTENT_MARGIN_X: i8 = 20;
/// Shared height for tabs and primary page controls.
pub const CONTROL_HEIGHT: f32 = 30.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Ghost,
    SoftAccent,
    AccentGhost,
    Danger,
}

struct Look {
    fill: Color32,
    hover: Color32,
    active: Color32,
    stroke: Color32,
    hover_stroke: Color32,
    fg: Color32,
    hover_fg: Color32,
    active_fg: Color32,
}

fn look(p: &Palette, kind: Kind) -> Look {
    let transparent = Color32::TRANSPARENT;
    match kind {
        Kind::Primary => Look {
            fill: p.accent,
            hover: p.mix(p.accent, Color32::WHITE, 0.12),
            active: p.mix(p.accent, Color32::BLACK, 0.10),
            stroke: transparent,
            hover_stroke: transparent,
            fg: p.on_accent,
            hover_fg: p.on_accent,
            active_fg: p.on_accent,
        },
        Kind::Secondary => Look {
            fill: p.field,
            hover: p.hover,
            active: p.selected,
            stroke: p.border(),
            hover_stroke: p.mix(p.border(), p.accent, 0.45),
            fg: p.text,
            hover_fg: p.text,
            active_fg: p.text,
        },
        Kind::Ghost => Look {
            fill: transparent,
            hover: p.hover,
            active: p.selected,
            stroke: transparent,
            hover_stroke: transparent,
            fg: p.dim,
            hover_fg: p.text,
            active_fg: p.text,
        },
        Kind::SoftAccent => Look {
            fill: p.soft_accent(),
            hover: p.mix(p.card(), p.accent, 0.24),
            active: p.mix(p.card(), p.accent, 0.30),
            stroke: p.mix(p.card(), p.accent, 0.32),
            hover_stroke: p.mix(p.card(), p.accent, 0.55),
            fg: p.accent,
            hover_fg: p.accent,
            active_fg: p.accent,
        },
        Kind::AccentGhost => Look {
            fill: transparent,
            hover: p.soft_accent(),
            active: p.mix(p.card(), p.accent, 0.24),
            stroke: transparent,
            hover_stroke: transparent,
            fg: p.accent,
            hover_fg: p.accent,
            active_fg: p.accent,
        },
        Kind::Danger => Look {
            fill: transparent,
            hover: p.soft_red(),
            active: p.mix(p.card(), p.red, 0.24),
            stroke: transparent,
            hover_stroke: transparent,
            fg: p.mix(p.dim, p.red, 0.55),
            hover_fg: p.red,
            active_fg: p.red,
        },
    }
}

/// A rounded button whose colours and hover state fit one of the app's
/// semantic roles. Uses a local style so each button can have its own look.
pub fn styled_button(
    ui: &mut Ui,
    p: &Palette,
    text: &str,
    min_width: f32,
    height: f32,
    padding: egui::Vec2,
    kind: Kind,
) -> Response {
    let l = look(p, kind);
    ui.scope(|ui| {
        let widgets = &mut ui.style_mut().visuals.widgets;
        for (w, fill, stroke, fg) in [
            (&mut widgets.inactive, l.fill, l.stroke, l.fg),
            (&mut widgets.hovered, l.hover, l.hover_stroke, l.hover_fg),
            (&mut widgets.active, l.active, l.hover_stroke, l.active_fg),
            (&mut widgets.open, l.active, l.hover_stroke, l.active_fg),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0, stroke);
            w.fg_stroke = Stroke::new(1.0, fg);
            w.corner_radius = CornerRadius::same(8);
        }
        ui.style_mut().spacing.button_padding = padding;
        ui.add(egui::Button::new(text).min_size(egui::vec2(min_width, height)))
    })
    .inner
}

pub fn button(ui: &mut Ui, p: &Palette, text: &str, min_width: f32) -> Response {
    styled_button(
        ui,
        p,
        text,
        min_width,
        CONTROL_HEIGHT,
        egui::vec2(12.0, 4.0),
        Kind::Secondary,
    )
}

pub fn primary_button(ui: &mut Ui, p: &Palette, text: &str, min_width: f32) -> Response {
    styled_button(
        ui,
        p,
        text,
        min_width,
        CONTROL_HEIGHT,
        egui::vec2(14.0, 4.0),
        Kind::Primary,
    )
}

pub fn ghost_button(ui: &mut Ui, p: &Palette, text: &str, min_width: f32, height: f32) -> Response {
    styled_button(
        ui,
        p,
        text,
        min_width,
        height,
        egui::vec2(10.0, 2.0),
        Kind::Ghost,
    )
}

pub fn soft_button(ui: &mut Ui, p: &Palette, text: &str, min_width: f32, height: f32) -> Response {
    styled_button(
        ui,
        p,
        text,
        min_width,
        height,
        egui::vec2(12.0, 2.0),
        Kind::SoftAccent,
    )
}

pub fn danger_button(
    ui: &mut Ui,
    p: &Palette,
    text: &str,
    min_width: f32,
    height: f32,
) -> Response {
    styled_button(
        ui,
        p,
        text,
        min_width,
        height,
        egui::vec2(10.0, 2.0),
        Kind::Danger,
    )
}

/// Square-ish icon button; returns true when clicked.
pub fn icon_action(
    ui: &mut Ui,
    p: &Palette,
    icon: &str,
    tooltip: &str,
    width: f32,
    height: f32,
    kind: Kind,
) -> bool {
    styled_button(ui, p, icon, width, height, egui::vec2(0.0, 0.0), kind)
        .on_hover_text(tooltip)
        .clicked()
}

pub fn nav_button(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    selected: bool,
    min_width: f32,
) -> Response {
    let kind = if selected {
        Kind::SoftAccent
    } else {
        Kind::Ghost
    };
    styled_button(
        ui,
        p,
        label,
        min_width,
        CONTROL_HEIGHT,
        egui::vec2(11.0, 4.0),
        kind,
    )
}

pub fn segment_button(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    selected: bool,
    min_width: f32,
) -> Response {
    let kind = if selected {
        Kind::SoftAccent
    } else {
        Kind::Ghost
    };
    styled_button(ui, p, label, min_width, 24.0, egui::vec2(10.0, 2.0), kind)
}

/// Width needed for a compact text button showing `chars` characters.
pub fn button_width(text_scale: f32, chars: usize) -> f32 {
    16.0 * text_scale * 0.6 * chars as f32 + 24.0
}

/// Small rounded label, painted at a fixed compact height so it sits neatly
/// in any layout direction.
pub fn tag(ui: &mut Ui, p: &Palette, text: &str, fg: Color32, fill: Color32) -> Response {
    let font = egui::FontId::new(p.small(), egui::FontFamily::Monospace);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    let size = egui::vec2(galley.size().x + 14.0, (p.small() + 7.0).max(19.0));
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    let pos = egui::pos2(
        rect.center().x - galley.size().x / 2.0,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(pos, galley, fg);
    response
}

pub fn muted_tag(ui: &mut Ui, p: &Palette, text: &str) -> Response {
    let fill = p.mix(p.card(), p.track, 0.32);
    tag(ui, p, text, p.dim, fill)
}

pub fn accent_tag(ui: &mut Ui, p: &Palette, text: &str) -> Response {
    tag(ui, p, text, p.accent, p.soft_accent())
}

/// Base card frame.
pub fn card(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.card())
        .stroke(Stroke::new(1.0, p.border()))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin {
            left: 14,
            right: 14,
            top: 10,
            bottom: 10,
        })
}

/// Expand the current container to the full available width.
pub fn fill_width(ui: &mut Ui) {
    let w = ui.available_width();
    ui.set_min_width(w);
}

/// Quiet one-pixel horizontal rule across the current container.
pub fn divider(ui: &mut Ui, p: &Palette) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, p.border());
}

/// Thin vertical accent bar.
pub fn color_bar(ui: &mut Ui, color: Color32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(4.0, height), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(2), color);
}

/// Slim horizontal progress bar, fixed width.
pub fn progress_bar(ui: &mut Ui, frac: f32, color: Color32, track: Color32, width: f32) {
    let h = 6.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(3), track);
    let w = rect.width() * frac.clamp(0.0, 1.0);
    if w >= 1.0 {
        let fill = egui::Rect::from_min_size(rect.min, egui::vec2(w.max(5.0), h));
        p.rect_filled(fill, CornerRadius::same(3), color);
    }
}

/// Centered empty-state card. Returns true when the optional action is clicked.
pub fn empty_state(
    ui: &mut Ui,
    p: &Palette,
    icon: &str,
    title: &str,
    hint: &str,
    action: Option<&str>,
) -> bool {
    let mut clicked = false;
    card(p)
        .inner_margin(Margin {
            left: 20,
            right: 20,
            top: 26,
            bottom: 26,
        })
        .show(ui, |ui| {
            fill_width(ui);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(icon).size(28.0 * p.text_scale).color(p.faint));
                ui.add_space(4.0);
                ui.label(RichText::new(title).strong());
                ui.add_space(1.0);
                ui.label(RichText::new(hint).size(p.small()).color(p.dim));
                if let Some(label) = action {
                    ui.add_space(10.0);
                    if primary_button(ui, p, label, 0.0).clicked() {
                        clicked = true;
                    }
                }
            });
        });
    clicked
}
