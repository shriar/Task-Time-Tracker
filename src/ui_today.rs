use eframe::egui::{self, RichText, Ui};

use crate::app::{Tab, TrackerApp};
use crate::model::{Task, format_hm, format_hms, now_ts, today};
use crate::theme::Palette;
use crate::ui_kit::{
    Kind, button_width, card, divider, fill_width, ghost_button, icon_action, progress_bar,
    styled_button,
};

// Compact single-line rows: one accent gutter, a shared name column, a
// progress bar, stats, and small right-aligned action buttons. Subtasks keep
// their own indent but share the same bar and stats columns.
const ACCENT_W: f32 = 4.0;
const ACCENT_GAP: f32 = 12.0;
const INDENT: f32 = 18.0;
const TREE_W: f32 = 14.0;
const SUB_BAR_W: f32 = 3.0;
const SUB_GAP: f32 = 8.0;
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
    Pause,
    Resume,
    Stop,
}

/// Track tab: live focus strip + compact project rows with progress and controls.
pub fn show(app: &mut TrackerApp, ui: &mut Ui) {
    let p = app.palette.clone();
    let now = now_ts();
    let day = today();
    let active_id = app.active_task_id();
    let paused = active_id.is_some() && app.paused_task_id() == active_id;

    ui.horizontal(|ui| {
        ui.heading("Track");
        #[cfg(windows)]
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::ui_kit::button(ui, &p, "Mini timer", 0.0).clicked() {
                app.mini_visible = !app.mini_visible;
            }
        });
    });

    let tops = app.active_projects();
    if !tops.is_empty() {
        let subs: usize = tops.iter().map(|t| app.subtasks(t.id).len()).sum();
        let mut bits = vec![format!(
            "{} active project{}",
            tops.len(),
            if tops.len() == 1 { "" } else { "s" }
        )];
        if subs > 0 {
            bits.push(format!(
                "{} subtask{}",
                subs,
                if subs == 1 { "" } else { "s" }
            ));
        }
        ui.label(RichText::new(bits.join(" · ")).size(p.small()).color(p.dim));
        ui.add_space(10.0);
    } else {
        ui.add_space(12.0);
        if crate::ui_kit::empty_state(
            ui,
            &p,
            "○",
            "No active projects",
            "Add a project in the Projects tab to start tracking time.",
            Some("Add a project"),
        ) {
            app.tab = Tab::Projects;
        }
        return;
    }

    if let Some(id) = active_id {
        running_banner(app, ui, &p, id, now, paused);
        ui.add_space(10.0);
    }

    let max_today = tops
        .iter()
        .map(|t| app.combined_secs_on_day(t.id, day, now))
        .max()
        .unwrap_or(0)
        .max(1);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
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
                    for (idx, task) in tops.iter().enumerate() {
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
                            format!(
                                "{} today · avg {}",
                                format_hms(app.active_secs(now).unwrap_or(0)),
                                format_hm(avg)
                            )
                        } else {
                            format!("{} today · avg {}", format_hm(secs), format_hm(avg))
                        };
                        row(
                            app,
                            ui,
                            &p,
                            &cols,
                            task.id,
                            &task.name,
                            false,
                            secs as f32 / max_today as f32,
                            p.task_color(task.id),
                            &stat,
                            live,
                        );

                        for sub in app.subtasks(task.id) {
                            let secs = app.task_secs_on_day(sub.id, day, now);
                            let live = active_id.filter(|id| *id == sub.id).map(|_| {
                                if paused {
                                    LiveState::Paused
                                } else {
                                    LiveState::Running
                                }
                            });
                            let stat = if live.is_some() {
                                format!("{} today", format_hms(app.active_secs(now).unwrap_or(0)))
                            } else {
                                format!("{} today", format_hm(secs))
                            };
                            row(
                                app,
                                ui,
                                &p,
                                &cols,
                                sub.id,
                                &sub.name,
                                true,
                                secs as f32 / max_today as f32,
                                p.task_color(sub.id),
                                &stat,
                                live,
                            );
                        }

                        if app.sub_for == Some(task.id) {
                            add_subtask_row(app, ui, &p, &cols, task.id);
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
                                }
                            });
                        }

                        if idx + 1 < n {
                            ui.add_space(6.0);
                            divider(ui, &p);
                            ui.add_space(6.0);
                        }
                    }
                });
        });
}

fn running_banner(app: &mut TrackerApp, ui: &mut Ui, p: &Palette, id: u64, now: i64, paused: bool) {
    let name = app.task_name(id);
    let secs = app.active_secs(now).unwrap_or(0);
    let scale = p.text_scale;
    let fill = if paused {
        p.mix(p.card(), p.track, 0.32)
    } else {
        p.soft_accent()
    };
    let stroke = if paused {
        p.border()
    } else {
        p.mix(p.card(), p.accent, 0.32)
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin {
            left: 14,
            right: 10,
            top: 7,
            bottom: 7,
        })
        .show(ui, |ui| {
            fill_width(ui);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    dot.center(),
                    4.0,
                    if paused { p.faint } else { p.accent },
                );
                if paused {
                    crate::ui_kit::muted_tag(ui, p, "Paused");
                } else {
                    crate::ui_kit::accent_tag(ui, p, "Now tracking");
                }
                ui.label(RichText::new(name).strong().color(p.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if styled_button(
                        ui,
                        p,
                        "Stop",
                        58.0,
                        26.0,
                        egui::vec2(12.0, 2.0),
                        Kind::Primary,
                    )
                    .clicked()
                    {
                        app.stop_running();
                    }
                    let toggle_label = if paused { "Resume" } else { "Pause" };
                    let toggle_w = if paused { 66.0 } else { 62.0 };
                    if styled_button(
                        ui,
                        p,
                        toggle_label,
                        toggle_w,
                        26.0,
                        egui::vec2(10.0, 2.0),
                        Kind::SoftAccent,
                    )
                    .clicked()
                    {
                        if paused {
                            app.resume_running();
                        } else {
                            app.pause_running();
                        }
                    }
                    ui.label(
                        RichText::new(format_hms(secs))
                            .size(19.0 * scale)
                            .strong()
                            .color(if paused { p.dim } else { p.accent }),
                    );
                });
            });
        });
}

fn add_subtask_row(app: &mut TrackerApp, ui: &mut Ui, p: &Palette, cols: &Columns, parent_id: u64) {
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
    });
}

fn columns(app: &TrackerApp, ui: &Ui, tops: &[Task]) -> Columns {
    let scale = app.palette.text_scale;
    let row_h = (26.0 * scale).clamp(24.0, 32.0);
    let action_w = (26.0 * scale).clamp(24.0, 32.0);
    let bar_w = (118.0 * scale).clamp(90.0, 140.0);
    let font = egui::FontId::new(16.0 * scale, egui::FontFamily::Monospace);
    let measure = |text: &str| {
        ui.ctx().fonts_mut(|f| {
            f.layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
                .size()
                .x
        })
    };

    let mut widest = 0.0f32;
    for task in tops {
        widest = widest.max(PARENT_PREFIX + measure(&task.name));
        for sub in app.subtasks(task.id) {
            widest = widest.max(SUB_PREFIX + measure(&sub.name));
        }
    }

    let stats_reserve = (250.0 * scale).max(180.0);
    // Three slots (complete, stop, pause/resume) so live rows never shift stats.
    let actions_w = action_w * 3.0 + ACTION_GAP * 2.0;
    let max_name_w =
        (ui.available_width() - bar_w - STAT_GAP - stats_reserve - actions_w - RIGHT_GAP).max(80.0);
    let name_w = (widest + NAME_GAP).min(max_name_w).max(60.0);

    Columns {
        name_w,
        bar_w,
        row_h,
        action_w,
    }
}

#[allow(clippy::too_many_arguments)]
fn row(
    app: &mut TrackerApp,
    ui: &mut Ui,
    p: &Palette,
    cols: &Columns,
    id: u64,
    name: &str,
    is_sub: bool,
    frac: f32,
    color: egui::Color32,
    stat: &str,
    live: Option<LiveState>,
) {
    let mut clicked: Option<RowAction> = None;
    let resp = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.set_min_width(ui.available_width());
        ui.allocate_ui_with_layout(
            egui::vec2(cols.name_w, cols.row_h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(egui::vec2(cols.name_w, cols.row_h));
                if is_sub {
                    ui.add_space(INDENT);
                    ui.add_sized(
                        [TREE_W, cols.row_h],
                        egui::Label::new(RichText::new("└").size(p.small()).color(p.faint)),
                    );
                    ui.add_space(SUB_BAR_W + SUB_GAP);
                } else {
                    ui.add_space(PARENT_PREFIX);
                }
                let text = if is_sub {
                    RichText::new(name)
                } else {
                    RichText::new(name).strong()
                };
                ui.add(egui::Label::new(text).truncate());
            },
        );
        progress_bar(ui, frac, color, p.soft_track(), cols.bar_w);
        ui.add_space(STAT_GAP);
        let mut stat_text = RichText::new(stat).size(p.small());
        match live {
            Some(LiveState::Running) => stat_text = stat_text.strong().color(p.accent),
            Some(LiveState::Paused) => stat_text = stat_text.strong().color(p.dim),
            None => stat_text = stat_text.color(p.dim),
        }
        ui.label(stat_text);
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
            match live {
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
                        "⏸",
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
                }
            }
        });
    });

    match clicked {
        Some(RowAction::Complete) => app.complete_task(id),
        Some(RowAction::Start) => app.start(id),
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
    let bar_x = rect.left() + if is_sub { INDENT + TREE_W } else { 0.0 };
    let bar_w = if is_sub { SUB_BAR_W } else { ACCENT_W };
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(bar_x, rect.top()),
            egui::vec2(bar_w, rect.height()),
        ),
        egui::CornerRadius::same(2),
        color,
    );
}
