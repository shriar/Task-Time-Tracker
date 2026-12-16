use eframe::egui;

use crate::app::{CONTROL_HEIGHT, TrackerApp, button, icon_button, progress_bar};
use crate::model::{format_hm, format_hms, now_ts, today};

// Track rows share one column grid: a fixed accent gutter, content column,
// progress bar, stats, and right-aligned action buttons. Subtasks are
// indented by a fixed tree gutter while keeping their own accent and content
// columns aligned with each other.
const ACCENT_W: f32 = 4.0;
const ACCENT_GAP: f32 = 12.0;
const INDENT: f32 = 20.0;
const TREE_W: f32 = 16.0;
const SUB_BAR_W: f32 = 3.0;
const SUB_GAP: f32 = 10.0;
const BAR_WIDTH: f32 = 140.0;
const ACTION_GAP: f32 = 6.0;

/// Track tab: project rows with accent bar, progress, play buttons.
pub fn show(app: &mut TrackerApp, ui: &mut egui::Ui) {
    let now = now_ts();
    let day = today();
    let running = app.running_task_id();

    ui.horizontal(|ui| {
        ui.heading("Track");
        #[cfg(windows)]
        if button(ui, "Mini timer", 0.0).clicked() {
            app.mini_visible = !app.mini_visible;
        }
    });
    #[cfg(target_os = "linux")]
    {
        let dim = app.palette.dim;
        let small = app.palette.small();
        ui.label(
            egui::RichText::new("A running timer appears in the top bar.")
                .size(small)
                .color(dim),
        );
    }
    ui.separator();

    let tops = app.active_projects();
    if tops.is_empty() {
        ui.label("No projects yet. Add one in the Projects tab.");
    }

    let max_today = tops
        .iter()
        .map(|t| app.combined_secs_on_day(t.id, day, now))
        .max()
        .unwrap_or(0)
        .max(1);

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        for task in tops {
            project_row(app, ui, task.id, &task.name, day, now, running, max_today);

            // Subtasks, compact.
            for sub in app.subtasks(task.id) {
                subtask_row(app, ui, sub.id, &sub.name, day, now, running, max_today);
            }

            // Subtask creation row.
            if app.sub_for == Some(task.id) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(ACCENT_W + ACCENT_GAP);
                    let add_w = 60.0;
                    let cancel_w = 72.0;
                    let field_w = (ui.available_width() - add_w - cancel_w - 12.0).max(120.0);
                    ui.add_sized(
                        [field_w, CONTROL_HEIGHT],
                        egui::TextEdit::singleline(&mut app.sub_name).hint_text("Subtask name"),
                    );
                    ui.add_space(6.0);
                    if button(ui, "Add", add_w).clicked() {
                        let name = app.sub_name.clone();
                        app.add_task(&name, Some(task.id));
                        app.sub_name.clear();
                        app.sub_for = None;
                    }
                    ui.add_space(6.0);
                    if button(ui, "Cancel", cancel_w).clicked() {
                        app.sub_for = None;
                        app.sub_name.clear();
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(ACCENT_W + ACCENT_GAP);
                    if button(ui, "+ subtask", 0.0)
                        .on_hover_text("Add a subtask")
                        .clicked()
                    {
                        app.sub_for = Some(task.id);
                        app.sub_name.clear();
                    }
                });
            }

            ui.add_space(2.0);
            ui.separator();
            ui.add_space(4.0);
        }
    });
}

fn action_width(app: &TrackerApp) -> f32 {
    (32.0 * app.palette.text_scale).max(28.0)
}

fn project_row(
    app: &mut TrackerApp,
    ui: &mut egui::Ui,
    id: u64,
    name: &str,
    day: chrono::NaiveDate,
    now: i64,
    running: Option<u64>,
    max_today: i64,
) {
    let secs = app.combined_secs_on_day(id, day, now);
    let avg = app.combined_avg_per_day(id, now);
    let color = app.palette.task_color(id);
    let track = app.palette.track;
    let dim = app.palette.dim;
    let small = app.palette.small();
    let action_w = action_width(app);

    let resp = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(ACCENT_W + ACCENT_GAP);
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                ui.set_min_width(ui.available_width());
                ui.label(egui::RichText::new(name).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = ACTION_GAP;
                    if icon_button(ui, "✓", "Complete (moves to archive)", action_w) {
                        app.complete_task(id);
                    }
                    play_button(app, ui, id, running, action_w);
                });
            });
            ui.horizontal(|ui| {
                progress_bar(ui, secs as f32 / max_today as f32, color, track, BAR_WIDTH);
                let sub = if running == Some(id) {
                    format!(
                        "{} today · avg {}",
                        format_hms(app.running_secs(now).unwrap_or(0)),
                        format_hm(avg)
                    )
                } else {
                    format!("{} today · avg {}", format_hm(secs), format_hm(avg))
                };
                ui.label(egui::RichText::new(sub).size(small).color(dim));
            });
        });
    });

    let rect = resp.response.rect;
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.top()),
            egui::vec2(ACCENT_W, rect.height()),
        ),
        egui::CornerRadius::same(2),
        color,
    );
}

fn subtask_row(
    app: &mut TrackerApp,
    ui: &mut egui::Ui,
    id: u64,
    name: &str,
    day: chrono::NaiveDate,
    now: i64,
    running: Option<u64>,
    max_today: i64,
) {
    let secs = app.task_secs_on_day(id, day, now);
    let color = app.palette.task_color(id);
    let track = app.palette.track;
    let dim = app.palette.dim;
    let small = app.palette.small();
    let action_w = action_width(app);
    let body_h = ui.text_style_height(&egui::TextStyle::Body);

    let resp = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(INDENT);
        ui.add_sized(
            [TREE_W, body_h],
            egui::Label::new(egui::RichText::new("└").size(small).color(dim)),
        );
        ui.add_space(SUB_BAR_W + SUB_GAP);
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                ui.set_min_width(ui.available_width());
                ui.label(name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = ACTION_GAP;
                    if icon_button(ui, "✓", "Complete (moves to archive)", action_w) {
                        app.complete_task(id);
                    }
                    play_button(app, ui, id, running, action_w);
                });
            });
            ui.horizontal(|ui| {
                progress_bar(ui, secs as f32 / max_today as f32, color, track, BAR_WIDTH);
                let stat = if running == Some(id) {
                    format!("{} today", format_hms(app.running_secs(now).unwrap_or(0)))
                } else {
                    format!("{} today", format_hm(secs))
                };
                ui.label(egui::RichText::new(stat).size(small).color(dim));
            });
        });
    });

    let rect = resp.response.rect;
    let bar_x = rect.left() + INDENT + TREE_W;
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(bar_x, rect.top()),
            egui::vec2(SUB_BAR_W, rect.height()),
        ),
        egui::CornerRadius::same(2),
        color,
    );
}

fn play_button(
    app: &mut TrackerApp,
    ui: &mut egui::Ui,
    id: u64,
    running: Option<u64>,
    action_w: f32,
) {
    if running == Some(id) {
        if icon_button(ui, "■", "Stop", action_w) {
            app.stop_running();
        }
    } else if icon_button(ui, "▶", "Start", action_w) {
        app.start(id);
    }
}
