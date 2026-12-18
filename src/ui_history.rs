use eframe::egui::{self, Color32, Margin, RichText, Ui};

use crate::app::{Tab, TrackerApp};
use crate::model::{TimeEntry, day_of, format_clock, format_hm, format_hms, now_ts, today};
use crate::theme::Palette;
use crate::ui_kit::{
    CONTROL_HEIGHT, Kind, accent_tag, button_width, card, danger_button, divider, empty_state,
    fill_width, ghost_button, icon_action, muted_tag, primary_button, soft_button,
};

const ACCENT_W: f32 = 4.0;
const ACCENT_GAP: f32 = 12.0;
const INDENT: f32 = 18.0;
const TREE_W: f32 = 14.0;
const SUB_BAR_W: f32 = 3.0;
const SUB_GAP: f32 = 8.0;
const PARENT_PREFIX: f32 = ACCENT_W + ACCENT_GAP;

struct Columns {
    name_w: f32,
    time_w: f32,
    sess_w: f32,
    gap: f32,
    row_h: f32,
}

struct LogRow {
    name: String,
    time: String,
    sessions: usize,
    color: Color32,
    indented: bool,
    strong: bool,
    dim: bool,
    archived: bool,
}

/// Log tab: per-day summary, breakdown by project, and editable time entries.
pub fn show(app: &mut TrackerApp, ui: &mut Ui) {
    let p = app.palette.clone();
    let now = now_ts();
    let day = app.history_date;
    let date_label = day.format("%b %d, %Y").to_string();
    let tops = app.all_projects();
    let total = app.day_total(day, now);
    let tasks = app.picker_tasks();
    let day_entries: Vec<TimeEntry> = app
        .db
        .entries
        .iter()
        .filter(|e| day_of(e.start) == day)
        .cloned()
        .collect();
    let sessions = day_entries.len();
    let has_rows = tops
        .iter()
        .any(|t| app.combined_secs_on_day(t.id, day, now) > 0);
    let active_projects = tops
        .iter()
        .filter(|t| app.combined_secs_on_day(t.id, day, now) > 0)
        .count();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Log");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let today_clicked = if day == today() {
                        ghost_button(ui, &p, "Today", 66.0, CONTROL_HEIGHT).clicked()
                    } else {
                        soft_button(ui, &p, "Today", 66.0, CONTROL_HEIGHT).clicked()
                    };
                    if today_clicked {
                        app.history_date = today();
                    }
                    if icon_action(
                        ui,
                        &p,
                        "▶",
                        "Next day",
                        CONTROL_HEIGHT,
                        CONTROL_HEIGHT,
                        Kind::Ghost,
                    ) && let Some(d) = app.history_date.succ_opt()
                        && d <= today()
                    {
                        app.history_date = d;
                    }
                    ui.label(RichText::new(date_label).strong());
                    if icon_action(
                        ui,
                        &p,
                        "◀",
                        "Previous day",
                        CONTROL_HEIGHT,
                        CONTROL_HEIGHT,
                        Kind::Ghost,
                    ) && let Some(d) = app.history_date.pred_opt()
                    {
                        app.history_date = d;
                    }
                    if !tasks.is_empty() {
                        ui.add_space(4.0);
                        let add_w = button_width(p.text_scale, 11).max(112.0);
                        if primary_button(ui, &p, "+ Add entry", add_w).clicked() {
                            app.open_add_entry(day);
                        }
                    }
                });
            });
            ui.add_space(12.0);

            if tasks.is_empty() {
                if empty_state(
                    ui,
                    &p,
                    "○",
                    "No projects yet",
                    "Create a project in Projects, then log or edit time here.",
                    Some("Go to Projects"),
                ) {
                    app.tab = Tab::Projects;
                }
                return;
            }

            // Summary card: total, counts, and a per-project share bar.
            if total > 0 {
                card(&p)
                    .inner_margin(Margin {
                        left: 16,
                        right: 16,
                        top: 12,
                        bottom: 12,
                    })
                    .show(ui, |ui| {
                        fill_width(ui);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Total tracked").size(p.small()).color(p.dim),
                                );
                                ui.label(
                                    RichText::new(format_hm(total))
                                        .size(26.0 * p.text_scale)
                                        .strong()
                                        .color(p.text),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    muted_tag(
                                        ui,
                                        &p,
                                        &format!(
                                            "{} session{}",
                                            sessions,
                                            if sessions == 1 { "" } else { "s" }
                                        ),
                                    );
                                    muted_tag(
                                        ui,
                                        &p,
                                        &format!(
                                            "{} project{}",
                                            active_projects,
                                            if active_projects == 1 { "" } else { "s" }
                                        ),
                                    );
                                },
                            );
                        });
                        ui.add_space(8.0);
                        let full_w = ui.available_width();
                        let (bar_rect, _) =
                            ui.allocate_exact_size(egui::vec2(full_w, 6.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            bar_rect,
                            egui::CornerRadius::same(3),
                            p.soft_track(),
                        );
                        let shares: Vec<(u64, f32)> = tops
                            .iter()
                            .filter_map(|t| {
                                let secs = app.combined_secs_on_day(t.id, day, now);
                                (secs > 0).then_some((t.id, secs as f32))
                            })
                            .collect();
                        if !shares.is_empty() {
                            let gap = 2.0;
                            let usable =
                                (bar_rect.width() - gap * (shares.len() as f32 - 1.0)).max(1.0);
                            let mut x = bar_rect.left();
                            for (id, secs) in shares {
                                let w = ((secs / total as f32) * usable)
                                    .max(2.0)
                                    .min((bar_rect.right() - x).max(0.0));
                                if w <= 0.0 {
                                    break;
                                }
                                let seg = egui::Rect::from_min_size(
                                    egui::pos2(x, bar_rect.top()),
                                    egui::vec2(w, bar_rect.height()),
                                );
                                ui.painter().rect_filled(
                                    seg,
                                    egui::CornerRadius::same(3),
                                    p.task_color(id),
                                );
                                x += w + gap;
                            }
                        }
                    });
            }

            if total > 0 && has_rows {
                ui.add_space(12.0);
                let scale = p.text_scale;
                let row_h = (26.0 * scale).clamp(24.0, 32.0);
                let time_w = (74.0 * scale).max(64.0);
                let sess_w = (106.0 * scale).max(88.0);
                let gap = (14.0 * scale).max(10.0);

                card(&p)
                    .inner_margin(Margin {
                        left: 14,
                        right: 14,
                        top: 8,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        fill_width(ui);
                        let full_w = ui.available_width();
                        let cols = Columns {
                            name_w: (full_w - time_w - sess_w - gap * 2.0).max(120.0),
                            time_w,
                            sess_w,
                            gap,
                            row_h,
                        };

                        let head_h = (p.small() + 8.0).max(20.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.set_min_width(ui.available_width());
                            ui.allocate_ui_with_layout(
                                egui::vec2(cols.name_w, head_h),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_min_size(egui::vec2(cols.name_w, head_h));
                                    ui.label(
                                        RichText::new("Project").size(p.small()).color(p.faint),
                                    );
                                },
                            );
                            ui.add_space(cols.gap);
                            ui.allocate_ui_with_layout(
                                egui::vec2(cols.time_w, head_h),
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.set_min_size(egui::vec2(cols.time_w, head_h));
                                    ui.label(RichText::new("Time").size(p.small()).color(p.faint));
                                },
                            );
                            ui.add_space(cols.gap);
                            ui.allocate_ui_with_layout(
                                egui::vec2(cols.sess_w, head_h),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_min_size(egui::vec2(cols.sess_w, head_h));
                                    ui.label(
                                        RichText::new("Sessions").size(p.small()).color(p.faint),
                                    );
                                },
                            );
                        });
                        ui.add_space(4.0);
                        divider(ui, &p);
                        ui.add_space(4.0);

                        ui.spacing_mut().item_spacing.y = 4.0;
                        let mut first = true;
                        for task in &tops {
                            let total_p = app.combined_secs_on_day(task.id, day, now);
                            if total_p == 0 {
                                continue;
                            }
                            if !first {
                                ui.add_space(4.0);
                            }
                            first = false;
                            let sub_sessions: usize = app
                                .all_subtasks(task.id)
                                .iter()
                                .map(|sub| app.sessions_on_day(sub.id, day))
                                .sum();
                            log_row(
                                ui,
                                &p,
                                &cols,
                                &LogRow {
                                    name: task.name.clone(),
                                    time: format_hm(total_p),
                                    sessions: app.sessions_on_day(task.id, day) + sub_sessions,
                                    color: p.task_color(task.id),
                                    indented: false,
                                    strong: true,
                                    dim: false,
                                    archived: task.archived,
                                },
                            );
                            for sub in app.all_subtasks(task.id) {
                                let secs = app.task_secs_on_day(sub.id, day, now);
                                if secs == 0 {
                                    continue;
                                }
                                log_row(
                                    ui,
                                    &p,
                                    &cols,
                                    &LogRow {
                                        name: sub.name.clone(),
                                        time: format_hm(secs),
                                        sessions: app.sessions_on_day(sub.id, day),
                                        color: p.task_color(sub.id),
                                        indented: true,
                                        strong: false,
                                        dim: true,
                                        archived: sub.archived,
                                    },
                                );
                            }
                        }
                    });
            }

            ui.add_space(12.0);
            entries_card(app, ui, &p, &day_entries, now);
        });
}

fn entry_time_range(entry: &TimeEntry) -> String {
    let start = format_clock(entry.start);
    match entry.end {
        None if entry.is_paused() => format!("{start} – paused"),
        None => format!("{start} – now"),
        Some(end) => {
            let end_clock = format_clock(end);
            let days = (day_of(end) - day_of(entry.start)).num_days();
            if days > 0 {
                format!("{start} – {end_clock} (+{days}d)")
            } else {
                format!("{start} – {end_clock}")
            }
        }
    }
}

fn entries_card(app: &mut TrackerApp, ui: &mut Ui, p: &Palette, entries: &[TimeEntry], now: i64) {
    let scale = p.text_scale;
    let row_h = (26.0 * scale).clamp(24.0, 32.0);
    let action_h = (24.0 * scale).clamp(22.0, 28.0);
    let head_h = (p.small() + 8.0).max(20.0);

    let mut sorted: Vec<TimeEntry> = entries.to_vec();
    sorted.sort_by_key(|e| (e.start, e.id));

    card(p)
        .inner_margin(Margin {
            left: 14,
            right: 14,
            top: 10,
            bottom: 10,
        })
        .show(ui, |ui| {
            fill_width(ui);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new("Time entries").strong());
                muted_tag(
                    ui,
                    p,
                    &format!(
                        "{} entr{}",
                        sorted.len(),
                        if sorted.len() == 1 { "y" } else { "ies" }
                    ),
                );
            });
            ui.add_space(6.0);
            divider(ui, p);
            ui.add_space(6.0);

            if sorted.is_empty() {
                ui.add_space(8.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("No entries on this day")
                            .strong()
                            .color(p.text),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(
                            "Use + Add entry to log time manually, or start a timer from Track.",
                        )
                        .size(p.small())
                        .color(p.dim),
                    );
                });
                ui.add_space(8.0);
                return;
            }

            let full_w = ui.available_width();
            // Generous columns at normal widths; tighter ones in narrow
            // windows so the project name and both actions always fit.
            let wide_time = (132.0 * scale).max(108.0);
            let wide_dur = (78.0 * scale).max(62.0);
            let wide_edit = button_width(scale, 6).max(62.0);
            let wide_del = button_width(scale, 6).max(68.0);
            let wide_gap = (12.0 * scale).max(10.0);
            let wide_fixed = wide_time + wide_dur + wide_edit + wide_del + 4.0 + wide_gap * 3.0;
            let (gap, time_w, dur_w, edit_w, del_w) = if full_w - wide_fixed >= 140.0 * scale {
                (wide_gap, wide_time, wide_dur, wide_edit, wide_del)
            } else {
                let gap = (8.0 * scale).max(6.0);
                let time_w = (104.0 * scale).max(88.0);
                let dur_w = (62.0 * scale).max(60.0);
                let edit_w = button_width(scale, 4).max(56.0);
                let del_w = button_width(scale, 6).max(68.0);
                (gap, time_w, dur_w, edit_w, del_w)
            };
            let actions_w = edit_w + del_w + 4.0;
            let name_w = (full_w - time_w - dur_w - actions_w - gap * 3.0).max(90.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.set_min_width(ui.available_width());
                ui.allocate_ui_with_layout(
                    egui::vec2(name_w, head_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_size(egui::vec2(name_w, head_h));
                        ui.label(
                            RichText::new("Project / Subtask")
                                .size(p.small())
                                .color(p.faint),
                        );
                    },
                );
                ui.add_space(gap);
                ui.allocate_ui_with_layout(
                    egui::vec2(time_w, head_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_size(egui::vec2(time_w, head_h));
                        ui.label(RichText::new("Time").size(p.small()).color(p.faint));
                    },
                );
                ui.add_space(gap);
                ui.allocate_ui_with_layout(
                    egui::vec2(dur_w, head_h),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.set_min_size(egui::vec2(dur_w, head_h));
                        ui.label(RichText::new("Duration").size(p.small()).color(p.faint));
                    },
                );
                ui.add_space(gap);
                ui.allocate_ui_with_layout(
                    egui::vec2(actions_w, head_h),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.set_min_size(egui::vec2(actions_w, head_h));
                    },
                );
            });
            ui.add_space(4.0);
            divider(ui, p);
            ui.add_space(4.0);

            ui.spacing_mut().item_spacing.y = 4.0;
            for entry in &sorted {
                let active = entry.is_active();
                let running = entry.is_running();
                let paused = entry.is_paused();
                let task = app.db.tasks.iter().find(|t| t.id == entry.task_id);
                let (label, is_sub, archived) = match task {
                    Some(t) => {
                        let parent = t
                            .parent_id
                            .and_then(|pid| app.db.tasks.iter().find(|p| p.id == pid));
                        let label = match parent {
                            Some(parent) => format!("{} / {}", parent.name, t.name),
                            None => t.name.clone(),
                        };
                        (label, t.parent_id.is_some(), t.archived)
                    }
                    None => ("(deleted)".to_owned(), false, false),
                };
                let color = p.task_color(entry.task_id);
                let range = entry_time_range(entry);
                let duration = if active {
                    format_hms(entry.duration_secs(now))
                } else {
                    format_hm(entry.duration_secs(now))
                };
                let mut edit_clicked = false;
                let mut remove_clicked = false;
                let resp = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.set_min_width(ui.available_width());
                    ui.allocate_ui_with_layout(
                        egui::vec2(name_w, row_h),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_size(egui::vec2(name_w, row_h));
                            // Entries are chronological, not grouped under their
                            // project, so show subtasks as a full "Parent / Subtask"
                            // path instead of an indent that could look like a
                            // child of the row above.
                            ui.add_space(PARENT_PREFIX);
                            let mut text = RichText::new(&label).color(p.text);
                            if !is_sub {
                                text = text.strong();
                            }
                            ui.add(egui::Label::new(text).truncate());
                            if archived {
                                ui.add_space(6.0);
                                muted_tag(ui, p, "archived");
                            }
                            if running {
                                ui.add_space(6.0);
                                accent_tag(ui, p, "running");
                            } else if paused {
                                ui.add_space(6.0);
                                muted_tag(ui, p, "paused");
                            }
                        },
                    );
                    ui.add_space(gap);
                    ui.allocate_ui_with_layout(
                        egui::vec2(time_w, row_h),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_size(egui::vec2(time_w, row_h));
                            let mut text = RichText::new(&range).size(p.small());
                            text = if running {
                                text.color(p.accent)
                            } else {
                                text.color(p.dim)
                            };
                            ui.label(text);
                        },
                    );
                    ui.add_space(gap);
                    ui.allocate_ui_with_layout(
                        egui::vec2(dur_w, row_h),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.set_min_size(egui::vec2(dur_w, row_h));
                            let mut text = RichText::new(&duration).strong();
                            text = if running {
                                text.color(p.accent)
                            } else {
                                text.color(p.text)
                            };
                            ui.label(text);
                        },
                    );
                    ui.add_space(gap);
                    ui.allocate_ui_with_layout(
                        egui::vec2(actions_w, row_h),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.set_min_size(egui::vec2(actions_w, row_h));
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if danger_button(ui, p, "Remove", del_w, action_h)
                                .on_hover_text("Remove this entry")
                                .clicked()
                            {
                                remove_clicked = true;
                            }
                            if ghost_button(ui, p, "Edit", edit_w, action_h)
                                .on_hover_text("Edit time or project")
                                .clicked()
                            {
                                edit_clicked = true;
                            }
                        },
                    );
                });
                let rect = resp.response.rect;
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(rect.left(), rect.top()),
                        egui::vec2(ACCENT_W, rect.height().max(2.0)),
                    ),
                    egui::CornerRadius::same(2),
                    color,
                );
                if edit_clicked {
                    app.open_edit_entry(entry.id);
                } else if remove_clicked {
                    app.entry_delete = Some(entry.id);
                }
            }
        });
}

fn log_row(ui: &mut Ui, p: &Palette, cols: &Columns, row: &LogRow) {
    let resp = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.set_min_width(ui.available_width());
        ui.allocate_ui_with_layout(
            egui::vec2(cols.name_w, cols.row_h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(egui::vec2(cols.name_w, cols.row_h));
                if row.indented {
                    ui.add_space(INDENT);
                    ui.add_sized(
                        [TREE_W, cols.row_h],
                        egui::Label::new(RichText::new("└").size(p.small()).color(p.faint)),
                    );
                    ui.add_space(SUB_BAR_W + SUB_GAP);
                } else {
                    ui.add_space(PARENT_PREFIX);
                }
                let mut text = RichText::new(&row.name);
                if row.strong {
                    text = text.strong();
                }
                if row.dim {
                    text = text.color(p.dim);
                }
                ui.add(egui::Label::new(text).truncate());
                if row.archived {
                    ui.add_space(6.0);
                    muted_tag(ui, p, "archived");
                }
            },
        );
        ui.add_space(cols.gap);
        ui.allocate_ui_with_layout(
            egui::vec2(cols.time_w, cols.row_h),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                ui.set_min_size(egui::vec2(cols.time_w, cols.row_h));
                let mut text = RichText::new(&row.time);
                if row.strong {
                    text = text.strong();
                }
                if row.dim {
                    text = text.color(p.dim);
                }
                ui.label(text);
            },
        );
        ui.add_space(cols.gap);
        ui.allocate_ui_with_layout(
            egui::vec2(cols.sess_w, cols.row_h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(egui::vec2(cols.sess_w, cols.row_h));
                let sessions = if row.sessions == 1 {
                    "1 session".to_owned()
                } else {
                    format!("{} sessions", row.sessions)
                };
                ui.label(RichText::new(sessions).size(p.small()).color(p.dim));
            },
        );
    });

    let rect = resp.response.rect;
    let bar_x = rect.left() + if row.indented { INDENT + TREE_W } else { 0.0 };
    let bar_w = if row.indented { SUB_BAR_W } else { ACCENT_W };
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(bar_x, rect.top()),
            egui::vec2(bar_w, rect.height()),
        ),
        egui::CornerRadius::same(2),
        row.color,
    );
}
