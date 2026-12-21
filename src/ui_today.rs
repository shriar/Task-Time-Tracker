use eframe::egui::{self, RichText, Ui};

use crate::app::TrackerApp;
use crate::model::{Task, format_hm, format_hms, now_ts, today};
use crate::theme::Palette;
use crate::ui_kit::{
    CONTROL_HEIGHT, DragTask, DropBlock, Kind, RowMenuAction, archived_row_menu, button_width,
    card, divider, drag_autoscroll, empty_state, fill_width, ghost_button, handle_drop_group,
    icon_action, muted_tag, paint_drag_preview, paint_grip, primary_button, progress_bar,
    row_drag_and_arrange, styled_button,
};

// Compact single-line rows: one accent gutter, a subtle drag grip, a shared
// name column, a progress bar, stats, and small right-aligned action buttons.
// Subtasks keep their own indent but share the same bar and stats columns.
const ACCENT_W: f32 = 4.0;
const GRIP_LEFT: f32 = 6.0;
const GRIP_W: f32 = 10.0;
const GRIP_RIGHT: f32 = 8.0;
const ACCENT_GAP: f32 = GRIP_LEFT + GRIP_W + GRIP_RIGHT;
const INDENT: f32 = 18.0;
const TREE_W: f32 = 14.0;
const SUB_BAR_W: f32 = 3.0;
const SUB_GRIP_LEFT: f32 = 5.0;
const SUB_GRIP_RIGHT: f32 = 6.0;
const SUB_GAP: f32 = SUB_GRIP_LEFT + GRIP_W + SUB_GRIP_RIGHT;
const PARENT_PREFIX: f32 = ACCENT_W + ACCENT_GAP;
const SUB_PREFIX: f32 = INDENT + TREE_W + SUB_BAR_W + SUB_GAP;
const STAT_GAP: f32 = 10.0;
const ACTION_GAP: f32 = 5.0;
const NAME_GAP: f32 = 12.0;
const RIGHT_GAP: f32 = 8.0;

struct Columns {
    name_w: f32,
    bar_w: f32,
    row_h: f32,
    action_w: f32,
    /// Drop the "· avg …" suffix when a narrow window needs the room for names.
    show_avg: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LiveState {
    Running,
    Paused,
}

#[derive(Clone, Copy)]
enum RowAction {
    Complete,
    Start,
    Pomodoro,
    Pause,
    Resume,
    Stop,
}

/// Track tab: live project rows, an inline new-project form, and a collapsible
/// list of archived projects / completed subtasks.
pub fn show(app: &mut TrackerApp, ui: &mut Ui) {
    let p = app.palette.clone();
    let now = now_ts();
    let day = today();
    let active_id = app.active_task_id();
    let paused = active_id.is_some() && app.paused_task_id() == active_id;

    let tops = app.active_projects();
    let top_ids: Vec<u64> = tops.iter().map(|t| t.id).collect();
    let archived_projects = app.archived_projects();
    let mut archived_subs: Vec<(u64, String, String)> = Vec::new();
    for parent in &tops {
        for sub in app.all_subtasks(parent.id) {
            if sub.archived {
                archived_subs.push((sub.id, parent.name.clone(), sub.name));
            }
        }
    }
    let archived_count = archived_projects.len() + archived_subs.len();
    if archived_count == 0 {
        app.archived_open = false;
    }
    let modal_open = app.has_modal();

    ui.horizontal(|ui| {
        ui.heading("Track");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let open = app.adding_project;
            let glyph = if open { "×" } else { "+" };
            let tip = if open {
                "Close new project"
            } else {
                "Add project"
            };
            if icon_action(
                ui,
                &p,
                glyph,
                tip,
                CONTROL_HEIGHT,
                CONTROL_HEIGHT,
                Kind::SoftAccent,
            ) {
                app.adding_project = !open;
                app.new_project.clear();
                app.focus_project = !open;
            }
            #[cfg(windows)]
            if crate::ui_kit::button(ui, &p, "Mini timer", 0.0).clicked() {
                app.mini_visible = !app.mini_visible;
            }
        });
    });
    ui.add_space(10.0);

    let max_today = tops
        .iter()
        .map(|t| app.combined_secs_on_day(t.id, day, now))
        .max()
        .unwrap_or(0)
        .max(1);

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

    let mut pending_menu: Option<(u64, Vec<u64>, RowMenuAction)> = None;
    let mut pending_drop: Option<(u64, u64, bool)> = None;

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
            if app.adding_project {
                add_project_form(app, ui, &p);
            }
            if tops.is_empty() {
                if !app.adding_project
                    && empty_state(
                        ui,
                        &p,
                        "○",
                        "No active projects",
                        "Use the + button to add a project and start tracking time.",
                        Some("Add a project"),
                    )
                {
                    app.adding_project = true;
                    app.focus_project = true;
                    app.new_project.clear();
                }
            } else {
                if app.adding_project {
                    ui.add_space(8.0);
                }
                card(&p)
                    .inner_margin(egui::Margin {
                        left: 14,
                        right: 14,
                        top: 10,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        fill_width(ui);
                        let cols = columns(app, ui, &tops);
                        let n = tops.len();
                        let mut project_blocks = Vec::with_capacity(n);
                        let mut sub_groups: Vec<(u64, Vec<DropBlock>)> = Vec::new();

                        for (idx, task) in tops.iter().enumerate() {
                            let subs = app.subtasks(task.id);
                            let sub_ids: Vec<u64> = subs.iter().map(|s| s.id).collect();
                            let secs = app.combined_secs_on_day(task.id, day, now);
                            let avg = app.combined_avg_per_day(task.id, now);
                            let live = active_id.filter(|id| *id == task.id).map(|_| {
                                if paused {
                                    LiveState::Paused
                                } else {
                                    LiveState::Running
                                }
                            });
                            let stat = if live.is_some() {
                                if cols.show_avg {
                                    format!(
                                        "{} today · avg {}",
                                        format_hms(app.active_secs(now).unwrap_or(0)),
                                        format_hm(avg)
                                    )
                                } else {
                                    format!(
                                        "{} today",
                                        format_hms(app.active_secs(now).unwrap_or(0))
                                    )
                                }
                            } else if cols.show_avg {
                                format!("{} today · avg {}", format_hm(secs), format_hm(avg))
                            } else {
                                format!("{} today", format_hm(secs))
                            };
                            let (parent_rect, action) = row(
                                app,
                                ui,
                                &p,
                                &cols,
                                RowInfo {
                                    id: task.id,
                                    parent_id: None,
                                    name: &task.name,
                                    is_sub: false,
                                    frac: secs as f32 / max_today as f32,
                                    color: p.task_color(task.id),
                                    stat: &stat,
                                    live,
                                    siblings_pos: idx,
                                    siblings_len: n,
                                    sub_count: subs.len(),
                                    is_dragged: dragged.is_some_and(|d| d.id == task.id),
                                    modal_open,
                                },
                            );
                            if let Some(a) = action {
                                pending_menu = Some((task.id, top_ids.clone(), a));
                            }

                            let mut sub_blocks = Vec::with_capacity(subs.len());
                            for (s_idx, sub) in subs.iter().enumerate() {
                                let secs = app.task_secs_on_day(sub.id, day, now);
                                let live = active_id.filter(|id| *id == sub.id).map(|_| {
                                    if paused {
                                        LiveState::Paused
                                    } else {
                                        LiveState::Running
                                    }
                                });
                                let stat = if live.is_some() {
                                    format!(
                                        "{} today",
                                        format_hms(app.active_secs(now).unwrap_or(0))
                                    )
                                } else {
                                    format!("{} today", format_hm(secs))
                                };
                                let (sub_rect, sub_action) = row(
                                    app,
                                    ui,
                                    &p,
                                    &cols,
                                    RowInfo {
                                        id: sub.id,
                                        parent_id: Some(task.id),
                                        name: &sub.name,
                                        is_sub: true,
                                        frac: secs as f32 / max_today as f32,
                                        color: p.task_color(sub.id),
                                        stat: &stat,
                                        live,
                                        siblings_pos: s_idx,
                                        siblings_len: subs.len(),
                                        sub_count: 0,
                                        is_dragged: dragged.is_some_and(|d| d.id == sub.id),
                                        modal_open,
                                    },
                                );
                                if let Some(a) = sub_action {
                                    pending_menu = Some((sub.id, sub_ids.clone(), a));
                                }
                                sub_blocks.push(DropBlock {
                                    id: sub.id,
                                    top: sub_rect.top(),
                                    bottom: sub_rect.bottom(),
                                });
                            }

                            let tail_rect = if app.sub_for == Some(task.id) {
                                add_subtask_row(app, ui, &p, &cols, task.id)
                            } else {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.add_space(PARENT_PREFIX);
                                    if ghost_button(ui, &p, "+ subtask", 0.0, cols.row_h)
                                        .on_hover_text("Add a subtask")
                                        .clicked()
                                    {
                                        app.sub_for = Some(task.id);
                                        app.sub_name.clear();
                                        app.focus_sub = true;
                                    }
                                })
                                .response
                                .rect
                            };

                            project_blocks.push(DropBlock {
                                id: task.id,
                                top: parent_rect.top(),
                                bottom: tail_rect.bottom(),
                            });
                            if sub_blocks.len() >= 2 {
                                sub_groups.push((task.id, sub_blocks));
                            }

                            if idx + 1 < n {
                                ui.add_space(6.0);
                                divider(ui, &p);
                                ui.add_space(6.0);
                            }
                        }

                        let bounds_x = ui.min_rect().x_range();
                        if let Some(drop) =
                            handle_drop_group(ui, &p, &project_blocks, bounds_x, None, false, 24.0)
                        {
                            pending_drop = Some(drop);
                        }
                        for (parent_id, sub_blocks) in &sub_groups {
                            if let Some(drop) = handle_drop_group(
                                ui,
                                &p,
                                sub_blocks,
                                bounds_x,
                                Some(*parent_id),
                                false,
                                12.0,
                            ) {
                                pending_drop = Some(drop);
                            }
                        }
                    });
            }

            if archived_count > 0 {
                ui.add_space(10.0);
                archived_section(
                    app,
                    ui,
                    &p,
                    &archived_projects,
                    &archived_subs,
                    modal_open,
                    &mut pending_menu,
                );
            }
        });

    if let Some((drag_id, target_id, after)) = pending_drop {
        app.reorder_task(drag_id, target_id, after);
    }
    if let Some((id, siblings, action)) = pending_menu {
        match action {
            RowMenuAction::Move(pos) => {
                app.move_task_in_list(id, &siblings, pos);
            }
            RowMenuAction::SortSubtasksAsc => {
                app.sort_subtasks_by_name(id);
            }
            RowMenuAction::Rename => {
                app.rename_text = app.task_name(id);
                app.rename_id = Some(id);
                app.focus_rename = true;
            }
            RowMenuAction::Archive => app.complete_task(id),
            RowMenuAction::Unarchive => app.set_archived(id, false),
            RowMenuAction::Delete => app.task_delete = Some(id),
        }
    }
}

fn add_project_form(app: &mut TrackerApp, ui: &mut Ui, p: &Palette) {
    let scale = p.text_scale;
    card(p)
        .inner_margin(egui::Margin {
            left: 12,
            right: 12,
            top: 10,
            bottom: 10,
        })
        .show(ui, |ui| {
            fill_width(ui);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let add_w = button_width(scale, 3).max(64.0);
                let cancel_w = button_width(scale, 6).max(68.0);
                let field_w = (ui.available_width() - add_w - cancel_w - 16.0).max(100.0);
                let field = ui.add_sized(
                    [field_w, CONTROL_HEIGHT],
                    egui::TextEdit::singleline(&mut app.new_project).hint_text("New project name"),
                );
                if app.focus_project {
                    field.request_focus();
                    app.focus_project = false;
                }
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if primary_button(ui, p, "Add", add_w).clicked() || enter {
                    let name = app.new_project.clone();
                    if name.trim().is_empty() {
                        app.focus_project = true;
                    } else {
                        app.add_task(&name, None);
                        app.new_project.clear();
                        app.adding_project = false;
                        app.focus_project = false;
                    }
                }
                if ghost_button(ui, p, "Cancel", cancel_w, CONTROL_HEIGHT).clicked() {
                    app.adding_project = false;
                    app.new_project.clear();
                    app.focus_project = false;
                }
            });
        });
}

fn archived_section(
    app: &mut TrackerApp,
    ui: &mut Ui,
    p: &Palette,
    archived_projects: &[Task],
    archived_subs: &[(u64, String, String)],
    modal_open: bool,
    pending: &mut Option<(u64, Vec<u64>, RowMenuAction)>,
) {
    let total = archived_projects.len() + archived_subs.len();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (label, tip) = if app.archived_open {
            ("▾  Archived", "Hide archived projects")
        } else {
            ("▸  Archived", "Show archived projects")
        };
        if ghost_button(ui, p, label, 0.0, CONTROL_HEIGHT)
            .on_hover_text(tip)
            .clicked()
        {
            app.archived_open = !app.archived_open;
        }
        muted_tag(ui, p, &total.to_string());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if app.archived_open {
                ui.label(
                    RichText::new("Right-click to manage")
                        .size(p.small())
                        .color(p.faint),
                );
            }
        });
    });
    if !app.archived_open {
        return;
    }
    ui.add_space(6.0);
    card(p)
        .inner_margin(egui::Margin {
            left: 12,
            right: 12,
            top: 6,
            bottom: 6,
        })
        .show(ui, |ui| {
            fill_width(ui);
            let mut first = true;
            for task in archived_projects {
                if !first {
                    divider(ui, p);
                }
                first = false;
                archived_row(
                    app,
                    ui,
                    p,
                    task.id,
                    &task.name,
                    false,
                    p.task_color(task.id),
                    modal_open,
                    pending,
                );
            }
            for (id, parent, name) in archived_subs {
                if !first {
                    divider(ui, p);
                }
                first = false;
                let label = format!("{parent} / {name}");
                archived_row(
                    app,
                    ui,
                    p,
                    *id,
                    &label,
                    true,
                    p.task_color(*id),
                    modal_open,
                    pending,
                );
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn archived_row(
    app: &mut TrackerApp,
    ui: &mut Ui,
    p: &Palette,
    id: u64,
    label: &str,
    is_sub: bool,
    color: egui::Color32,
    modal_open: bool,
    pending: &mut Option<(u64, Vec<u64>, RowMenuAction)>,
) {
    let scale = p.text_scale;
    let row_h = (28.0 * scale).clamp(26.0, 34.0);
    if app.rename_id == Some(id) {
        inline_rename_editor(app, ui, p, id, PARENT_PREFIX, 0.0, ACCENT_W, color);
        return;
    }
    let full_w = ui.available_width();
    let resp = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.set_min_width(full_w);
        ui.allocate_ui_with_layout(
            egui::vec2(full_w, row_h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(egui::vec2(full_w, row_h));
                ui.add_space(PARENT_PREFIX);
                ui.add(
                    egui::Label::new(RichText::new(label).color(p.dim))
                        .truncate()
                        .selectable(false),
                );
            },
        );
    });
    let rect = resp.response.rect;
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.top() + 2.0),
            egui::vec2(ACCENT_W, (rect.height() - 4.0).max(2.0)),
        ),
        egui::CornerRadius::same(2),
        color,
    );
    if let Some(action) = archived_row_menu(ui, p, rect, id, is_sub, modal_open) {
        *pending = Some((id, Vec::new(), action));
    }
}

#[allow(clippy::too_many_arguments)]
fn inline_rename_editor(
    app: &mut TrackerApp,
    ui: &mut Ui,
    p: &Palette,
    id: u64,
    prefix: f32,
    bar_x_offset: f32,
    bar_w: f32,
    color: egui::Color32,
) -> egui::Rect {
    let scale = p.text_scale;
    let save_w = button_width(scale, 4).max(60.0);
    let cancel_w = button_width(scale, 6).max(64.0);
    let resp = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.set_min_width(ui.available_width());
        ui.add_space(prefix);
        let field_w = (ui.available_width() - save_w - cancel_w - 12.0).max(100.0);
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
        if primary_button(ui, p, "Save", save_w).clicked() || enter {
            let name = app.rename_text.clone();
            app.rename_task(id, &name);
            app.rename_id = None;
            app.focus_rename = false;
        }
        ui.add_space(4.0);
        if ghost_button(ui, p, "Cancel", cancel_w, CONTROL_HEIGHT).clicked() {
            app.rename_id = None;
            app.focus_rename = false;
        }
    });
    let rect = resp.response.rect;
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(rect.left() + bar_x_offset, rect.top() + 2.0),
            egui::vec2(bar_w, (rect.height() - 4.0).max(2.0)),
        ),
        egui::CornerRadius::same(2),
        color,
    );
    rect
}

fn add_subtask_row(
    app: &mut TrackerApp,
    ui: &mut Ui,
    p: &Palette,
    cols: &Columns,
    parent_id: u64,
) -> egui::Rect {
    let scale = p.text_scale;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.set_min_width(ui.available_width());
        ui.add_space(SUB_PREFIX);
        let add_w = button_width(scale, 3);
        let cancel_w = button_width(scale, 6);
        let field_w = (ui.available_width() - add_w - cancel_w - 12.0).max(100.0);
        let resp = ui.add_sized(
            [field_w, cols.row_h],
            egui::TextEdit::singleline(&mut app.sub_name).hint_text("Subtask name"),
        );
        if app.focus_sub {
            resp.request_focus();
            app.focus_sub = false;
        }
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.add_space(6.0);
        let add_clicked = styled_button(
            ui,
            p,
            "Add",
            add_w,
            cols.row_h,
            egui::vec2(10.0, 2.0),
            Kind::Primary,
        )
        .clicked();
        if add_clicked || enter {
            let name = app.sub_name.clone();
            app.add_task(&name, Some(parent_id));
            app.sub_name.clear();
            app.sub_for = None;
        }
        ui.add_space(6.0);
        if ghost_button(ui, p, "Cancel", cancel_w, cols.row_h).clicked() {
            app.sub_for = None;
            app.sub_name.clear();
        }
    })
    .response
    .rect
}

fn columns(app: &TrackerApp, ui: &Ui, tops: &[Task]) -> Columns {
    let scale = app.palette.text_scale;
    let row_h = (26.0 * scale).clamp(24.0, 32.0);
    let action_w = (26.0 * scale).clamp(24.0, 32.0);
    let font = egui::FontId::new(16.0 * scale, egui::FontFamily::Monospace);
    let small_font = egui::FontId::new(app.palette.small(), egui::FontFamily::Monospace);
    let measure = |text: &str, font: egui::FontId| {
        ui.ctx().fonts_mut(|f| {
            f.layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER)
                .size()
                .x
        })
    };

    let mut widest = 0.0f32;
    for task in tops {
        widest = widest.max(PARENT_PREFIX + measure(&task.name, font.clone()));
        for sub in app.subtasks(task.id) {
            widest = widest.max(SUB_PREFIX + measure(&sub.name, font.clone()));
        }
    }

    // Three slots (complete, stop, pause/resume) so live rows never shift stats.
    let actions_w = action_w * 3.0 + ACTION_GAP * 2.0;
    let avail = ui.available_width().max(120.0);
    let max_bar_w = (118.0 * scale).clamp(90.0, 140.0);
    let min_bar_w = (64.0 * scale).max(52.0);
    let stats_avg_w = measure("88h 88m today · avg 88h 88m", small_font.clone());
    let stats_short_w = measure("00:00:00 today", small_font);
    let name_wanted = (widest + NAME_GAP).max(120.0);
    let fixed = actions_w + RIGHT_GAP + STAT_GAP;

    // Names come first: only keep the "· avg …" suffix when it fits without
    // squeezing them, and shorten the bar before truncating any name.
    let show_avg = avail >= fixed + max_bar_w + stats_avg_w + name_wanted;
    let stats_w = if show_avg { stats_avg_w } else { stats_short_w };
    let bar_w = (avail - fixed - stats_w - name_wanted).clamp(min_bar_w, max_bar_w);
    let name_w = (avail - fixed - stats_w - bar_w).min(name_wanted).max(70.0);

    Columns {
        name_w,
        bar_w,
        row_h,
        action_w,
        show_avg,
    }
}

struct RowInfo<'a> {
    id: u64,
    parent_id: Option<u64>,
    name: &'a str,
    is_sub: bool,
    frac: f32,
    color: egui::Color32,
    stat: &'a str,
    live: Option<LiveState>,
    siblings_pos: usize,
    siblings_len: usize,
    sub_count: usize,
    is_dragged: bool,
    modal_open: bool,
}

fn row(
    app: &mut TrackerApp,
    ui: &mut Ui,
    p: &Palette,
    cols: &Columns,
    info: RowInfo<'_>,
) -> (egui::Rect, Option<RowMenuAction>) {
    if app.rename_id == Some(info.id) {
        let (prefix, bar_x, bar_w) = if info.is_sub {
            (SUB_PREFIX, INDENT + TREE_W, SUB_BAR_W)
        } else {
            (PARENT_PREFIX, 0.0, ACCENT_W)
        };
        let rect = inline_rename_editor(app, ui, p, info.id, prefix, bar_x, bar_w, info.color);
        return (rect, None);
    }
    let mut clicked: Option<RowAction> = None;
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
                ui.set_min_width(ui.available_width());
                ui.allocate_ui_with_layout(
                    egui::vec2(cols.name_w, cols.row_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_size(egui::vec2(cols.name_w, cols.row_h));
                        if info.is_sub {
                            ui.add_space(INDENT);
                            ui.add_sized(
                                [TREE_W, cols.row_h],
                                egui::Label::new(RichText::new("└").size(p.small()).color(p.faint))
                                    .selectable(false),
                            );
                            ui.add_space(SUB_BAR_W + SUB_GRIP_LEFT);
                        } else {
                            ui.add_space(ACCENT_W + GRIP_LEFT);
                        }
                        let (g_rect, _) = ui.allocate_exact_size(
                            egui::vec2(GRIP_W, cols.row_h),
                            egui::Sense::hover(),
                        );
                        grip_rect = g_rect;
                        ui.add_space(if info.is_sub {
                            SUB_GRIP_RIGHT
                        } else {
                            GRIP_RIGHT
                        });
                        let text = if info.is_sub {
                            RichText::new(info.name)
                        } else {
                            RichText::new(info.name).strong()
                        };
                        ui.add(egui::Label::new(text).truncate().selectable(false));
                    },
                );
                progress_bar(ui, info.frac, info.color, p.soft_track(), cols.bar_w);
                ui.add_space(STAT_GAP);
                let mut stat_text = RichText::new(info.stat).size(p.small());
                match info.live {
                    Some(LiveState::Running) => stat_text = stat_text.strong().color(p.accent),
                    Some(LiveState::Paused) => stat_text = stat_text.strong().color(p.dim),
                    None => stat_text = stat_text.color(p.dim),
                }
                ui.add(egui::Label::new(stat_text).selectable(false));
                let buttons_resp =
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = ACTION_GAP;
                        if icon_action(
                            ui,
                            p,
                            "✓",
                            "Complete (moves to archive)",
                            cols.action_w,
                            cols.row_h,
                            Kind::Ghost,
                        ) {
                            clicked = Some(RowAction::Complete);
                        }
                        match info.live {
                            Some(LiveState::Running) => {
                                if icon_action(
                                    ui,
                                    p,
                                    "■",
                                    "Stop timer",
                                    cols.action_w,
                                    cols.row_h,
                                    Kind::SoftAccent,
                                ) {
                                    clicked = Some(RowAction::Stop);
                                }
                                if icon_action(
                                    ui,
                                    p,
                                    "󰏤",
                                    "Pause timer",
                                    cols.action_w,
                                    cols.row_h,
                                    Kind::SoftAccent,
                                ) {
                                    clicked = Some(RowAction::Pause);
                                }
                            }
                            Some(LiveState::Paused) => {
                                if icon_action(
                                    ui,
                                    p,
                                    "■",
                                    "Stop timer",
                                    cols.action_w,
                                    cols.row_h,
                                    Kind::SoftAccent,
                                ) {
                                    clicked = Some(RowAction::Stop);
                                }
                                if icon_action(
                                    ui,
                                    p,
                                    "▶",
                                    "Resume timer",
                                    cols.action_w,
                                    cols.row_h,
                                    Kind::SoftAccent,
                                ) {
                                    clicked = Some(RowAction::Resume);
                                }
                            }
                            None => {
                                if icon_action(
                                    ui,
                                    p,
                                    "▶",
                                    "Start",
                                    cols.action_w,
                                    cols.row_h,
                                    Kind::AccentGhost,
                                ) {
                                    clicked = Some(RowAction::Start);
                                }
                                if icon_action(
                                    ui,
                                    p,
                                    "󱎫",
                                    "Start pomodoro…",
                                    cols.action_w,
                                    cols.row_h,
                                    Kind::AccentGhost,
                                ) {
                                    clicked = Some(RowAction::Pomodoro);
                                }
                            }
                        }
                    });
                buttons_left = buttons_resp.response.rect.left();
            });
        });

    match clicked {
        Some(RowAction::Complete) => app.complete_task(info.id),
        Some(RowAction::Start) => app.start(info.id),
        Some(RowAction::Pomodoro) => app.open_pomodoro_prompt(info.id),
        Some(RowAction::Pause) => {
            app.pause_running();
        }
        Some(RowAction::Resume) => {
            app.resume_running();
        }
        Some(RowAction::Stop) => app.stop_running(),
        None => {}
    }

    let rect = resp.response.rect;
    let drag_right = (buttons_left - 4.0)
        .min(rect.right())
        .max(rect.left() + 10.0);
    let drag_rect = egui::Rect::from_min_max(rect.min, egui::pos2(drag_right, rect.max.y));
    let (grip_hot, menu_action) = row_drag_and_arrange(
        ui,
        p,
        drag_rect,
        grip_rect,
        DragTask {
            id: info.id,
            parent_id: info.parent_id,
            archived: false,
            sub_count: info.sub_count,
        },
        info.siblings_pos,
        info.siblings_len,
        !info.is_sub && info.sub_count >= 2,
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
            egui::pos2(bar_x, rect.top()),
            egui::vec2(bar_w, rect.height()),
        ),
        egui::CornerRadius::same(2),
        info.color,
    );
    (rect, menu_action)
}
