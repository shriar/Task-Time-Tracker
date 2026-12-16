use eframe::egui;

use crate::app::{TrackerApp, button, color_bar};
use crate::model::{format_hm, now_ts, today};

const ACCENT_GAP: f32 = 12.0;
const INDENT: f32 = 24.0;
const TREE_W: f32 = 16.0;
const TREE_GAP: f32 = 8.0;

struct Columns {
    name_w: f32,
    time_w: f32,
    sess_w: f32,
    gap: f32,
}

struct LogRow {
    name: String,
    time: String,
    sessions: usize,
    color: egui::Color32,
    indented: bool,
    strong: bool,
    dim: bool,
}

/// Log tab: per-day breakdown (history).
pub fn show(app: &mut TrackerApp, ui: &mut egui::Ui) {
    let now = now_ts();
    let dim = app.palette.dim;
    let small = app.palette.small();

    // Heading row: title on the left, date navigation on the right.
    ui.horizontal(|ui| {
        ui.heading("Log");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if button(ui, "Today", 72.0).clicked() {
                app.history_date = today();
            }
            if button(ui, "▶", 32.0).clicked() {
                if let Some(d) = app.history_date.succ_opt() {
                    if d <= today() {
                        app.history_date = d;
                    }
                }
            }
            ui.label(
                egui::RichText::new(app.history_date.format("%b %d, %Y").to_string()).strong(),
            );
            if button(ui, "◀", 32.0).clicked() {
                if let Some(d) = app.history_date.pred_opt() {
                    app.history_date = d;
                }
            }
        });
    });

    let day = app.history_date;
    ui.label(
        egui::RichText::new(format!("Total: {}", format_hm(app.day_total(day, now))))
            .size(small)
            .color(dim),
    );
    ui.separator();

    let s = app.palette.text_scale;
    let time_w = 72.0 * s;
    let sess_w = 112.0 * s;
    let gap = 16.0;
    let full_w = ui.available_width();
    let columns = Columns {
        name_w: (full_w - time_w - sess_w - 2.0 * gap).max(120.0),
        time_w,
        sess_w,
        gap,
    };

    let tops = app.all_projects();
    let mut any = false;
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        for task in tops {
            let total = app.combined_secs_on_day(task.id, day, now);
            if total == 0 {
                continue;
            }
            any = true;
            let color = app.palette.task_color(task.id);
            let sub_sessions: usize = app
                .all_subtasks(task.id)
                .iter()
                .map(|sub| app.sessions_on_day(sub.id, day))
                .sum();
            let sessions = app.sessions_on_day(task.id, day) + sub_sessions;
            log_row(
                app,
                ui,
                &columns,
                &LogRow {
                    name: if task.archived {
                        format!("{} [archived]", task.name)
                    } else {
                        task.name.clone()
                    },
                    time: format_hm(total),
                    sessions,
                    color,
                    indented: false,
                    strong: true,
                    dim: false,
                },
            );
            for sub in app.all_subtasks(task.id) {
                let secs = app.task_secs_on_day(sub.id, day, now);
                if secs == 0 {
                    continue;
                }
                log_row(
                    app,
                    ui,
                    &columns,
                    &LogRow {
                        name: if sub.archived {
                            format!("{} [archived]", sub.name)
                        } else {
                            sub.name.clone()
                        },
                        time: format_hm(secs),
                        sessions: app.sessions_on_day(sub.id, day),
                        color: app.palette.task_color(sub.id),
                        indented: true,
                        strong: false,
                        dim: true,
                    },
                );
            }
        }
    });

    if !any {
        ui.label(
            egui::RichText::new("No time recorded on this day.")
                .size(small)
                .color(dim),
        );
    }
}

fn log_row(app: &TrackerApp, ui: &mut egui::Ui, cols: &Columns, row: &LogRow) {
    let dim = app.palette.dim;
    let small = app.palette.small();
    let body_h = ui.text_style_height(&egui::TextStyle::Body);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(
            egui::vec2(cols.name_w, body_h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                if row.indented {
                    ui.add_space(INDENT);
                    ui.add_sized(
                        [TREE_W, body_h],
                        egui::Label::new(egui::RichText::new("└").size(small).color(dim)),
                    );
                    ui.add_space(TREE_GAP);
                } else {
                    color_bar(ui, row.color, body_h);
                    ui.add_space(ACCENT_GAP);
                }
                let mut text = egui::RichText::new(&row.name);
                if row.strong {
                    text = text.strong();
                }
                if row.dim {
                    text = text.color(dim);
                }
                ui.label(text);
            },
        );
        ui.add_space(cols.gap);
        ui.allocate_ui_with_layout(
            egui::vec2(cols.time_w, body_h),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let mut text = egui::RichText::new(&row.time);
                if row.dim {
                    text = text.color(dim);
                }
                ui.label(text);
            },
        );
        ui.add_space(cols.gap);
        ui.allocate_ui_with_layout(
            egui::vec2(cols.sess_w, body_h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let sessions = if row.sessions == 1 {
                    "1 session".to_owned()
                } else {
                    format!("{} sessions", row.sessions)
                };
                let mut text = egui::RichText::new(sessions).size(small);
                if row.dim {
                    text = text.color(dim);
                }
                ui.label(text);
            },
        );
    });
}
