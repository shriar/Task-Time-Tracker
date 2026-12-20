use eframe::egui::{self, Margin, RichText, Ui};

use crate::app::TrackerApp;
use crate::model::Task;
use crate::theme::Palette;
use crate::ui_kit::{
    ArrangeAction, CONTROL_HEIGHT, DragTask, DropBlock, Kind, button_width, card, danger_button,
    divider, drag_autoscroll, empty_state, fill_width, ghost_button, handle_drop_group, muted_tag,
    paint_drag_preview, paint_grip, primary_button, row_drag_and_arrange, styled_button,
};

const ACCENT_W: f32 = 4.0;
const GRIP_LEFT: f32 = 6.0;
const GRIP_W: f32 = 10.0;
const GRIP_RIGHT: f32 = 8.0;
const ACCENT_GAP: f32 = GRIP_LEFT + GRIP_W + GRIP_RIGHT;
const INDENT: f32 = 20.0;
const TREE_W: f32 = 16.0;
const SUB_BAR_W: f32 = 3.0;
const SUB_GRIP_LEFT: f32 = 5.0;
const SUB_GRIP_RIGHT: f32 = 6.0;
const SUB_GAP: f32 = SUB_GRIP_LEFT + GRIP_W + SUB_GRIP_RIGHT;
const ACTION_GAP: f32 = 4.0;

/// Projects tab: add / rename / reorder / sort / archive / unarchive / delete.
/// Archived projects are hidden from Track but keep their Log & Stats history.
pub fn show(app: &mut TrackerApp, ui: &mut Ui) {
    let p = app.palette.clone();
    let scale = p.text_scale;
    let modal_open = app.has_modal();
    let dragged = if modal_open {
        egui::DragAndDrop::clear_payload(ui.ctx());
        None
    } else {
        egui::DragAndDrop::payload::<DragTask>(ui.ctx()).map(|d| *d)
    };
    if let Some(d) = dragged {
        paint_drag_preview(
            ui.ctx(),
            &p,
            &app.task_name(d.id),
            p.task_color(d.id),
            d.sub_count,
        );
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        // Keep a clear lane on the right for the floating scroll bar so it
        // doesn't draw over card borders.
        .content_margin(egui::Margin {
            left: 0,
            right: 8,
            top: 0,
            bottom: 0,
        })
        .show(ui, |ui| {
            drag_autoscroll(ui);
            let active = app.active_projects();
            let archived = app.archived_projects();

            ui.heading("Projects");

            ui.label(
                RichText::new(format!(
                    "{} active project{} · {} archived",
                    active.len(),
                    if active.len() == 1 { "" } else { "s" },
                    archived.len()
                ))
                .size(p.small())
                .color(p.dim),
            );
            ui.add_space(12.0);

            // Add project bar: full-width field + primary action.
            card(&p)
                .inner_margin(Margin {
                    left: 12,
                    right: 12,
                    top: 10,
                    bottom: 10,
                })
                .show(ui, |ui| {
                    fill_width(ui);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let add_w = button_width(scale, 11).max(104.0);
                        let field_w = (ui.available_width() - add_w - 8.0).max(120.0);
                        let enter = ui
                            .add_sized(
                                [field_w, CONTROL_HEIGHT],
                                egui::TextEdit::singleline(&mut app.new_project)
                                    .hint_text("New project name"),
                            )
                            .lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if primary_button(ui, &p, "Add project", add_w).clicked() || enter {
                            let name = app.new_project.clone();
                            app.add_task(&name, None);
                            app.new_project.clear();
                        }
                    });
                });
            ui.add_space(12.0);

            if active.is_empty() {
                empty_state(
                    ui,
                    &p,
                    "○",
                    "No active projects",
                    "Type a name above and press Enter to start tracking.",
                    None,
                );
            } else {
                project_group_card(app, ui, &p, &active, false, dragged, modal_open);
            }

            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new("Archived").strong());
                muted_tag(ui, &p, &archived.len().to_string());
            });
            ui.add_space(1.0);
            ui.label(
                RichText::new("Hidden from Track. History in Log & Stats is kept.")
                    .size(p.small())
                    .color(p.dim),
            );
            ui.add_space(8.0);

            if archived.is_empty() {
                ui.label(
                    RichText::new("Nothing archived.")
                        .size(p.small())
                        .color(p.faint),
                );
            } else {
                project_group_card(app, ui, &p, &archived, true, dragged, modal_open);
            }
        });
}

fn project_group_card(
    app: &mut TrackerApp,
    ui: &mut Ui,
    p: &Palette,
    projects: &[Task],
    group_archived: bool,
    dragged: Option<DragTask>,
    modal_open: bool,
) {
    let project_ids: Vec<u64> = projects.iter().map(|t| t.id).collect();
    let n = projects.len();
    let mut pending_drop: Option<(u64, u64, bool)> = None;
    let mut pending_arrange: Option<(u64, Vec<u64>, ArrangeAction)> = None;

    card(p)
        .inner_margin(Margin {
            left: 12,
            right: 12,
            top: 6,
            bottom: 6,
        })
        .show(ui, |ui| {
            fill_width(ui);
            let mut project_blocks = Vec::with_capacity(n);
            let mut sub_groups: Vec<(u64, Vec<DropBlock>)> = Vec::new();

            for (idx, task) in projects.iter().enumerate() {
                if idx > 0 {
                    divider(ui, p);
                }
                let subs = app.all_subtasks(task.id);
                let sub_ids: Vec<u64> = subs.iter().map(|s| s.id).collect();
                let (parent_rect, arrange) = task_row(
                    app,
                    ui,
                    p,
                    TaskRowInfo {
                        id: task.id,
                        parent_id: None,
                        name: &task.name,
                        archived: group_archived,
                        group_archived,
                        is_sub: false,
                        n_subs: subs.len(),
                        siblings_pos: idx,
                        siblings_len: n,
                        is_dragged: dragged.is_some_and(|d| d.id == task.id),
                        modal_open,
                    },
                );
                if let Some(a) = arrange {
                    pending_arrange = Some((task.id, project_ids.clone(), a));
                }

                let mut block_bottom = parent_rect.bottom();
                let mut sub_blocks = Vec::with_capacity(subs.len());
                for (s_idx, sub) in subs.iter().enumerate() {
                    divider(ui, p);
                    let (sub_rect, sub_arrange) = task_row(
                        app,
                        ui,
                        p,
                        TaskRowInfo {
                            id: sub.id,
                            parent_id: Some(task.id),
                            name: &sub.name,
                            archived: sub.archived,
                            group_archived,
                            is_sub: true,
                            n_subs: 0,
                            siblings_pos: s_idx,
                            siblings_len: subs.len(),
                            is_dragged: dragged.is_some_and(|d| d.id == sub.id),
                            modal_open,
                        },
                    );
                    if let Some(a) = sub_arrange {
                        pending_arrange = Some((sub.id, sub_ids.clone(), a));
                    }
                    block_bottom = sub_rect.bottom();
                    sub_blocks.push(DropBlock {
                        id: sub.id,
                        top: sub_rect.top(),
                        bottom: sub_rect.bottom(),
                    });
                }

                project_blocks.push(DropBlock {
                    id: task.id,
                    top: parent_rect.top(),
                    bottom: block_bottom,
                });
                if sub_blocks.len() >= 2 {
                    sub_groups.push((task.id, sub_blocks));
                }
            }

            let bounds_x = ui.min_rect().x_range();
            if let Some(drop) =
                handle_drop_group(ui, p, &project_blocks, bounds_x, None, group_archived, 20.0)
            {
                pending_drop = Some(drop);
            }
            for (parent_id, sub_blocks) in &sub_groups {
                if let Some(drop) = handle_drop_group(
                    ui,
                    p,
                    sub_blocks,
                    bounds_x,
                    Some(*parent_id),
                    group_archived,
                    12.0,
                ) {
                    pending_drop = Some(drop);
                }
            }
        });

    if let Some((drag_id, target_id, after)) = pending_drop {
        app.reorder_task(drag_id, target_id, after);
    }
    if let Some((id, siblings, action)) = pending_arrange {
        match action {
            ArrangeAction::Move(pos) => {
                app.move_task_in_list(id, &siblings, pos);
            }
            ArrangeAction::SortSubtasksAsc => {
                app.sort_subtasks_by_name(id);
            }
        }
    }
}

struct TaskRowInfo<'a> {
    id: u64,
    parent_id: Option<u64>,
    name: &'a str,
    archived: bool,
    group_archived: bool,
    is_sub: bool,
    n_subs: usize,
    siblings_pos: usize,
    siblings_len: usize,
    is_dragged: bool,
    modal_open: bool,
}

fn task_row(
    app: &mut TrackerApp,
    ui: &mut Ui,
    p: &Palette,
    info: TaskRowInfo<'_>,
) -> (egui::Rect, Option<ArrangeAction>) {
    let scale = p.text_scale;
    let row_h = (28.0 * scale).clamp(26.0, 34.0);
    let action_h = (24.0 * scale).clamp(22.0, 28.0);
    let content_x = if info.is_sub {
        INDENT + TREE_W + SUB_BAR_W + SUB_GAP
    } else {
        ACCENT_W + ACCENT_GAP
    };

    // Inline rename editor.
    if app.rename_id == Some(info.id) {
        let save_w = button_width(scale, 4);
        let cancel_w = button_width(scale, 6);
        let resp = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.set_min_width(ui.available_width());
            ui.add_space(content_x);
            let field_w = (ui.available_width() - save_w - cancel_w - 12.0).max(120.0);
            let field = ui.add_sized(
                [field_w, CONTROL_HEIGHT],
                egui::TextEdit::singleline(&mut app.rename_text),
            );
            if app.focus_rename {
                field.request_focus();
                app.focus_rename = false;
            }
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(6.0);
            if styled_button(
                ui,
                p,
                "Save",
                save_w,
                CONTROL_HEIGHT,
                egui::vec2(10.0, 2.0),
                Kind::Primary,
            )
            .clicked()
                || enter
            {
                let new_name = app.rename_text.clone();
                app.rename_task(info.id, &new_name);
                app.rename_id = None;
            }
            ui.add_space(4.0);
            if ghost_button(ui, p, "Cancel", cancel_w, CONTROL_HEIGHT).clicked() {
                app.rename_id = None;
            }
        });
        return (resp.response.rect, None);
    }

    let color = p.task_color(info.id);
    let rename_w = button_width(scale, 6).max(64.0);
    let mid_w = button_width(scale, 9).max(78.0);
    let del_w = button_width(scale, 6).max(64.0);
    let actions_w = rename_w + mid_w + del_w + ACTION_GAP * 2.0;
    let trimmed_name = info.name.trim();
    let mut grip_rect = egui::Rect::NOTHING;
    let mut buttons_left = f32::INFINITY;
    let row_fill = if info.is_dragged {
        p.soft_accent()
    } else {
        egui::Color32::TRANSPARENT
    };

    let resp = egui::Frame::new()
        .fill(row_fill)
        .corner_radius(egui::CornerRadius::same(6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let row_w = ui.available_width();
                ui.set_min_width(row_w);
                // Reserve the actions column first: the name truncates and optional
                // pills drop out instead of running underneath the buttons.
                let left_w = (row_w - actions_w - 8.0).max(80.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(left_w, row_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_size(egui::vec2(left_w, row_h));
                        if info.is_sub {
                            ui.add_space(INDENT);
                            ui.add_sized(
                                [TREE_W, row_h],
                                egui::Label::new(RichText::new("└").size(p.small()).color(p.faint))
                                    .selectable(false),
                            );
                            ui.add_space(SUB_BAR_W + SUB_GRIP_LEFT);
                        } else {
                            ui.add_space(ACCENT_W + GRIP_LEFT);
                        }
                        let (g_rect, _) =
                            ui.allocate_exact_size(egui::vec2(GRIP_W, row_h), egui::Sense::hover());
                        grip_rect = g_rect;
                        ui.add_space(if info.is_sub {
                            SUB_GRIP_RIGHT
                        } else {
                            GRIP_RIGHT
                        });

                        let label_room = (left_w - content_x).max(20.0);
                        let measure = |text: &str, size: f32| {
                            let font = egui::FontId::new(size, egui::FontFamily::Monospace);
                            ui.ctx().fonts_mut(|f| {
                                f.layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER)
                                    .size()
                                    .x
                            })
                        };
                        let name_px = measure(trimmed_name, 16.0 * scale);
                        let completed_w = measure("completed", p.small()) + 14.0;
                        let subs_label = format!(
                            "{} subtask{}",
                            info.n_subs,
                            if info.n_subs == 1 { "" } else { "s" }
                        );
                        let subs_w = measure(&subs_label, p.small()) + 14.0;
                        let mut show_completed = info.archived;
                        let mut show_subs = !info.is_sub && info.n_subs > 0;
                        let pill = |on: bool, w: f32| if on { 6.0 + w } else { 0.0 };
                        if name_px + pill(show_completed, completed_w) + pill(show_subs, subs_w)
                            > label_room
                        {
                            if name_px + pill(show_completed, completed_w) > label_room {
                                show_completed = false;
                            }
                            if name_px + pill(show_completed, completed_w) + pill(show_subs, subs_w)
                                > label_room
                            {
                                show_subs = false;
                            }
                        }
                        let pills_w = pill(show_completed, completed_w) + pill(show_subs, subs_w);
                        let name_max = (label_room - pills_w).max(20.0);
                        let mut text = RichText::new(trimmed_name);
                        if info.is_sub || info.archived {
                            text = text.color(p.dim);
                        } else {
                            text = text.strong();
                        }
                        if name_px <= name_max {
                            ui.add(egui::Label::new(text).truncate().selectable(false));
                        } else {
                            ui.allocate_ui_with_layout(
                                egui::vec2(name_max, row_h),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.add(egui::Label::new(text).truncate().selectable(false));
                                },
                            );
                        }
                        if show_completed {
                            ui.add_space(6.0);
                            muted_tag(ui, p, "completed");
                        }
                        if show_subs {
                            ui.add_space(6.0);
                            muted_tag(ui, p, &subs_label);
                        }
                    },
                );

                let buttons_resp =
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = ACTION_GAP;
                        if danger_button(ui, p, "Delete", del_w, action_h).clicked() {
                            app.task_delete = Some(info.id);
                        }
                        if info.archived {
                            if ghost_button(ui, p, "Unarchive", mid_w, action_h).clicked() {
                                app.set_archived(info.id, false);
                            }
                        } else if info.is_sub {
                            if ghost_button(ui, p, "Complete", mid_w, action_h).clicked() {
                                app.complete_task(info.id);
                            }
                        } else if ghost_button(ui, p, "Archive", mid_w, action_h).clicked() {
                            app.set_archived(info.id, true);
                        }
                        if ghost_button(ui, p, "Rename", rename_w, action_h).clicked() {
                            app.rename_id = Some(info.id);
                            app.rename_text = info.name.to_owned();
                            app.focus_rename = true;
                        }
                    });
                buttons_left = buttons_resp.response.rect.left();
            });
        });

    let rect = resp.response.rect;
    let drag_right = (buttons_left - 4.0)
        .min(rect.right())
        .max(rect.left() + 10.0);
    let drag_rect = egui::Rect::from_min_max(rect.min, egui::pos2(drag_right, rect.max.y));
    let (grip_hot, arrange) = row_drag_and_arrange(
        ui,
        p,
        drag_rect,
        grip_rect,
        DragTask {
            id: info.id,
            parent_id: info.parent_id,
            archived: info.group_archived,
            sub_count: info.n_subs,
        },
        info.siblings_pos,
        info.siblings_len,
        !info.is_sub && info.n_subs >= 2,
        info.modal_open,
    );

    if info.siblings_len > 1 {
        let grip_color = if info.is_dragged {
            p.accent
        } else if grip_hot {
            p.dim
        } else {
            p.faint
        };
        paint_grip(ui, grip_rect, grip_color);
    }

    let bar_x = rect.left() + if info.is_sub { INDENT + TREE_W } else { 0.0 };
    let bar_w = if info.is_sub { SUB_BAR_W } else { ACCENT_W };
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(bar_x, rect.top() + 2.0),
            egui::vec2(bar_w, (rect.height() - 4.0).max(2.0)),
        ),
        egui::CornerRadius::same(2),
        color,
    );
    (rect, arrange)
}
