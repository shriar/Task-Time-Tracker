use eframe::egui::{
    self, Color32, CornerRadius, Margin, Order, Popup, PopupKind, Rangef, Rect, Response, RichText,
    SetOpenCommand, Stroke, Ui,
};

use crate::app::MovePos;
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
    DangerConfirm,
    /// Small transparent stepper button shown inside the live timer chip.
    ChipStep,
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
        // Confirm button inside a destructive dialog: unmistakably red while
        // still matching the quiet rounded style of the other controls.
        Kind::DangerConfirm => Look {
            fill: p.soft_red(),
            hover: p.mix(p.card(), p.red, 0.26),
            active: p.mix(p.card(), p.red, 0.34),
            stroke: p.mix(p.card(), p.red, 0.45),
            hover_stroke: p.mix(p.card(), p.red, 0.70),
            fg: p.red,
            hover_fg: p.red,
            active_fg: p.red,
        },
        Kind::ChipStep => Look {
            fill: transparent,
            hover: p.mix(p.card(), p.accent, 0.28),
            active: p.mix(p.card(), p.accent, 0.36),
            stroke: transparent,
            hover_stroke: transparent,
            fg: p.accent,
            hover_fg: p.accent,
            active_fg: p.accent,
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
        // The app-wide text override would also paint button labels, hiding
        // their per-state colours (e.g. dark text on the light accent fill).
        // Let the button's own state-specific foreground apply instead.
        ui.visuals_mut().override_text_color = None;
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

pub fn danger_confirm_button(ui: &mut Ui, p: &Palette, text: &str, min_width: f32) -> Response {
    styled_button(
        ui,
        p,
        text,
        min_width,
        CONTROL_HEIGHT,
        egui::vec2(14.0, 4.0),
        Kind::DangerConfirm,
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
    pad_x: f32,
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
        egui::vec2(pad_x, 4.0),
        kind,
    )
}

/// Compact `−` / `+` stepper button inside the live timer chip.
pub fn chip_step_button(
    ui: &mut Ui,
    p: &Palette,
    icon: &str,
    tooltip: &str,
    width: f32,
) -> Response {
    styled_button(
        ui,
        p,
        icon,
        width,
        22.0,
        egui::vec2(0.0, 0.0),
        Kind::ChipStep,
    )
    .on_hover_text(tooltip)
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

/// Payload carried by egui's `DragAndDrop` plugin while reordering a project or subtask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DragTask {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub archived: bool,
    pub sub_count: usize,
}

/// Vertical span of one reorderable project block or subtask row.
#[derive(Clone, Copy, Debug)]
pub struct DropBlock {
    pub id: u64,
    pub top: f32,
    pub bottom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowMenuAction {
    Move(MovePos),
    SortSubtasksAsc,
    Rename,
    Archive,
    Unarchive,
    Delete,
}

/// Draw a subtle 2x3 drag grip centered inside `rect`.
pub fn paint_grip(ui: &Ui, rect: Rect, color: Color32) {
    let c = rect.center();
    let dx = 2.1;
    let dy = 3.4;
    let r = 1.25;
    let p = ui.painter();
    for ix in [-1.0f32, 1.0] {
        for iy in [-1.0f32, 0.0, 1.0] {
            p.circle_filled(egui::pos2(c.x + ix * dx, c.y + iy * dy), r, color);
        }
    }
}

/// Paint a floating drag pill near the pointer while a `DragTask` is in flight.
pub fn paint_drag_preview(
    ctx: &egui::Context,
    p: &Palette,
    name: &str,
    color: Color32,
    sub_count: usize,
) {
    let Some(pos) = ctx
        .pointer_interact_pos()
        .or_else(|| ctx.pointer_latest_pos())
    else {
        return;
    };
    egui::Area::new(egui::Id::unique("drag-task-preview"))
        .order(Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos + egui::vec2(14.0, 12.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(p.card())
                .stroke(Stroke::new(1.0, p.accent))
                .corner_radius(CornerRadius::same(10))
                .shadow(egui::Shadow {
                    offset: [0, 6],
                    blur: 16,
                    spread: 0,
                    color: Color32::from_black_alpha(95),
                })
                .inner_margin(Margin {
                    left: 10,
                    right: 12,
                    top: 6,
                    bottom: 6,
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        color_bar(ui, color, 16.0);
                        ui.label(RichText::new(name.trim()).strong().color(p.text));
                        if sub_count > 0 {
                            muted_tag(
                                ui,
                                p,
                                &format!(
                                    "{} subtask{}",
                                    sub_count,
                                    if sub_count == 1 { "" } else { "s" }
                                ),
                            );
                        }
                    });
                });
        });
}

/// Auto-scroll the enclosing `ScrollArea` when dragging near its top or bottom edge.
pub fn drag_autoscroll(ui: &Ui) {
    if !egui::DragAndDrop::has_payload_of_type::<DragTask>(ui.ctx()) {
        return;
    }
    let Some(pos) = ui
        .ctx()
        .pointer_interact_pos()
        .or_else(|| ui.ctx().pointer_latest_pos())
    else {
        return;
    };
    let clip = ui.clip_rect();
    if pos.x < clip.left() - 40.0 || pos.x > clip.right() + 40.0 {
        return;
    }
    let edge = 36.0;
    let delta_y = if pos.y >= clip.top() - 20.0 && pos.y < clip.top() + edge {
        6.0
    } else if pos.y <= clip.bottom() + 20.0 && pos.y > clip.bottom() - edge {
        -6.0
    } else {
        0.0
    };
    if delta_y != 0.0 {
        ui.scroll_with_delta_animation(
            egui::vec2(0.0, delta_y),
            egui::style::ScrollAnimation::none(),
        );
        ui.ctx().request_repaint();
    }
}

/// Evaluate drag-and-drop across a list of sibling `blocks`, paint the target
/// insertion line, and return `Some((dragged_id, target_id, after))` on release.
pub fn handle_drop_group(
    ui: &Ui,
    p: &Palette,
    blocks: &[DropBlock],
    bounds_x: Rangef,
    parent_id: Option<u64>,
    archived: bool,
    expand_y: f32,
) -> Option<(u64, u64, bool)> {
    if blocks.len() < 2 {
        return None;
    }
    let payload = egui::DragAndDrop::payload::<DragTask>(ui.ctx())?;
    if payload.parent_id != parent_id || payload.archived != archived {
        return None;
    }
    let src_idx = blocks.iter().position(|b| b.id == payload.id)?;
    let pos = ui
        .ctx()
        .pointer_interact_pos()
        .or_else(|| ui.ctx().pointer_latest_pos())?;
    let min_y = blocks[0].top - expand_y;
    let max_y = blocks[blocks.len() - 1].bottom + expand_y;
    if pos.x < bounds_x.min - 40.0 || pos.x > bounds_x.max + 40.0 || pos.y < min_y || pos.y > max_y
    {
        return None;
    }

    let slot = blocks
        .iter()
        .position(|b| pos.y < (b.top + b.bottom) * 0.5)
        .unwrap_or(blocks.len());
    if slot == src_idx || slot == src_idx + 1 {
        return None;
    }

    let line_y = if slot == 0 {
        blocks[0].top - 3.0
    } else if slot == blocks.len() {
        blocks[blocks.len() - 1].bottom + 3.0
    } else {
        (blocks[slot - 1].bottom + blocks[slot].top) * 0.5
    };

    let left = egui::pos2(bounds_x.min + 4.0, line_y);
    let right = egui::pos2((bounds_x.max - 4.0).max(left.x + 8.0), line_y);
    let painter = ui.painter();
    painter.line_segment([left, right], Stroke::new(2.0, p.accent));
    painter.circle_filled(left, 3.5, p.accent);
    painter.circle_filled(right, 3.5, p.accent);

    if ui.ctx().input(|i| i.pointer.any_released()) {
        let _ = egui::DragAndDrop::take_payload::<DragTask>(ui.ctx());
        return if slot < blocks.len() {
            Some((payload.id, blocks[slot].id, false))
        } else {
            Some((payload.id, blocks[blocks.len() - 1].id, true))
        };
    }
    None
}

fn menu_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.card())
        .stroke(Stroke::new(1.0, p.border()))
        .corner_radius(CornerRadius::same(10))
        .shadow(egui::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(75),
        })
        .inner_margin(Margin::same(6))
}

fn menu_item_styled(ui: &mut Ui, p: &Palette, label: &str, enabled: bool, danger: bool) -> bool {
    ui.scope(|ui| {
        ui.visuals_mut().override_text_color = None;
        let base_fg = if !enabled {
            p.faint
        } else if danger {
            p.red
        } else {
            p.text
        };
        let hover_fill = if danger { p.soft_red() } else { p.hover };
        let active_fill = if danger {
            p.mix(p.card(), p.red, 0.24)
        } else {
            p.selected
        };
        let widgets = &mut ui.style_mut().visuals.widgets;
        for (w, fill, fg) in [
            (&mut widgets.inactive, Color32::TRANSPARENT, base_fg),
            (
                &mut widgets.hovered,
                hover_fill,
                if danger { p.red } else { p.text },
            ),
            (
                &mut widgets.active,
                active_fill,
                if danger { p.red } else { p.text },
            ),
            (&mut widgets.noninteractive, Color32::TRANSPARENT, p.faint),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::NONE;
            w.fg_stroke = Stroke::new(1.0, fg);
            w.corner_radius = CornerRadius::same(6);
        }
        ui.style_mut().spacing.button_padding = egui::vec2(10.0, 4.0);
        let btn = egui::Button::new(RichText::new(label).size(p.small()).color(base_fg))
            .min_size(egui::vec2(176.0, 26.0));
        let mut resp = ui.add_enabled(enabled, btn);
        if enabled {
            resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        resp.clicked()
    })
    .inner
}

fn menu_item(ui: &mut Ui, p: &Palette, label: &str, enabled: bool) -> bool {
    menu_item_styled(ui, p, label, enabled, false)
}

/// Shared Rename / Archive-Complete-or-Unarchive / Delete entries.
fn manage_menu_items(
    ui: &mut Ui,
    p: &Palette,
    action: &mut Option<RowMenuAction>,
    is_sub: bool,
    archived: bool,
) {
    if menu_item(ui, p, "Rename", true) {
        *action = Some(RowMenuAction::Rename);
    }
    if archived {
        if menu_item(ui, p, "Unarchive", true) {
            *action = Some(RowMenuAction::Unarchive);
        }
    } else if menu_item(ui, p, if is_sub { "Complete" } else { "Archive" }, true) {
        *action = Some(RowMenuAction::Archive);
    }
    if menu_item_styled(ui, p, "Delete", true, true) {
        *action = Some(RowMenuAction::Delete);
    }
}

/// Wire drag-and-drop, grip cursor/tooltip, and the row popup menu onto a row.
#[allow(clippy::too_many_arguments)]
pub fn row_drag_and_arrange(
    ui: &mut Ui,
    p: &Palette,
    drag_rect: Rect,
    grip_rect: Rect,
    payload: DragTask,
    siblings_pos: usize,
    siblings_len: usize,
    can_sort_subs: bool,
    modal_open: bool,
) -> (bool, Option<RowMenuAction>) {
    let drag_id = ui.make_persistent_id(("drag-task", payload.id));
    let resp = ui.interact(drag_rect, drag_id, egui::Sense::click_and_drag());
    let pointer = ui
        .ctx()
        .pointer_hover_pos()
        .or_else(|| ui.ctx().pointer_interact_pos());
    let over_grip = pointer.is_some_and(|pt| grip_rect.expand(4.0).contains(pt));

    if !modal_open && siblings_len > 1 {
        if resp.drag_started() {
            egui::DragAndDrop::set_payload(ui.ctx(), payload);
        }
        if over_grip && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
    }

    let grip_hot = siblings_len > 1 && (resp.hovered() || over_grip);
    let resp = if siblings_len > 1 && over_grip {
        resp.on_hover_text("Drag to reorder · Right-click for rename, archive, delete")
    } else if siblings_len > 1 {
        resp.on_hover_text("Drag or right-click for options")
    } else {
        resp.on_hover_text("Right-click for rename, archive, delete")
    };

    let mut action = None;
    if !modal_open {
        let clicked_grip = resp.clicked()
            && resp
                .interact_pointer_pos()
                .is_some_and(|pt| grip_rect.expand(4.0).contains(pt));
        let open_cmd = if resp.secondary_clicked() {
            Some(SetOpenCommand::Bool(true))
        } else if clicked_grip {
            Some(SetOpenCommand::Toggle)
        } else {
            None
        };
        Popup::from_response(&resp)
            .kind(PopupKind::Menu)
            .layout(egui::Layout::top_down_justified(egui::Align::Min))
            .open_memory(open_cmd)
            .at_pointer_fixed()
            .frame(menu_frame(p))
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let mut has_arrange = false;
                if siblings_len > 1 {
                    has_arrange = true;
                    let can_up = siblings_pos > 0;
                    let can_down = siblings_pos + 1 < siblings_len;
                    if menu_item(ui, p, "▲  Move to top", can_up) {
                        action = Some(RowMenuAction::Move(MovePos::Top));
                    }
                    if menu_item(ui, p, "↑  Move up", can_up) {
                        action = Some(RowMenuAction::Move(MovePos::Up));
                    }
                    if menu_item(ui, p, "↓  Move down", can_down) {
                        action = Some(RowMenuAction::Move(MovePos::Down));
                    }
                    if menu_item(ui, p, "▼  Move to bottom", can_down) {
                        action = Some(RowMenuAction::Move(MovePos::Bottom));
                    }
                }
                if can_sort_subs {
                    if has_arrange {
                        ui.add_space(2.0);
                        divider(ui, p);
                        ui.add_space(2.0);
                    }
                    has_arrange = true;
                    if menu_item(ui, p, "Sort subtasks (A → Z)", true) {
                        action = Some(RowMenuAction::SortSubtasksAsc);
                    }
                }
                if has_arrange {
                    ui.add_space(2.0);
                    divider(ui, p);
                    ui.add_space(2.0);
                }
                manage_menu_items(ui, p, &mut action, payload.parent_id.is_some(), false);
            });
    }

    (grip_hot, action)
}

/// Right-click menu for a row in the Archived dropdown (no drag/reorder).
pub fn archived_row_menu(
    ui: &mut Ui,
    p: &Palette,
    rect: Rect,
    id: u64,
    is_sub: bool,
    modal_open: bool,
) -> Option<RowMenuAction> {
    let menu_id = ui.make_persistent_id(("archived-task-menu", id));
    let resp = ui
        .interact(rect, menu_id, egui::Sense::click())
        .on_hover_text("Right-click to rename, unarchive or delete");
    if modal_open {
        return None;
    }
    let open_cmd = if resp.secondary_clicked() {
        Some(SetOpenCommand::Bool(true))
    } else {
        None
    };
    let mut action = None;
    Popup::from_response(&resp)
        .kind(PopupKind::Menu)
        .layout(egui::Layout::top_down_justified(egui::Align::Min))
        .open_memory(open_cmd)
        .at_pointer_fixed()
        .frame(menu_frame(p))
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            manage_menu_items(ui, p, &mut action, is_sub, true);
        });
    action
}
