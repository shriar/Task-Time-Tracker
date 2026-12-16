use eframe::egui;

use crate::app::{TrackerApp, progress_bar};
use crate::model::{format_hm, format_hms, now_ts, today};

// Compact single-line rows: one accent gutter, a shared name column, a
// progress bar, stats, and small right-aligned action buttons. Subtasks keep
// their own indent but share the same bar and stats columns.
const ACCENT_W: f32 = 4.0;
const ACCENT_GAP: f32 = 10.0;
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

/// Track tab: project rows with accent bar, progress, play buttons.
pub fn show(app: &mut TrackerApp, ui: &mut egui::Ui) {
    let now = now_ts();
    let day = today();
    let running = app.running_task_id();

    ui.horizontal(|ui| {
        ui.heading("Track");
        #[cfg(windows)]
        if crate::app::button(ui, "Mini timer", 0.0).clicked() {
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
        ui.spacing_mut().item_spacing.y = 4.0;
        let cols = columns(app, ui, &tops);
        for task in tops {
            let secs = app.combined_secs_on_day(task.id, day, now);
            let avg = app.combined_avg_per_day(task.id, now);
            let stat = if running == Some(task.id) {
                format!(
                    "{} today · avg {}",
                    format_hms(app.running_secs(now).unwrap_or(0)),
                    format_hm(avg)
                )
            } else {
                format!("{} today · avg {}", format_hm(secs), format_hm(avg))
            };
            row(
                app,
                ui,
                &cols,
                task.id,
                &task.name,
                false,
                secs as f32 / max_today as f32,
                app.palette.task_color(task.id),
                &stat,
                running,
            );

            // Subtasks, compact.
            for sub in app.subtasks(task.id) {
                let secs = app.task_secs_on_day(sub.id, day, now);
                let stat = if running == Some(sub.id) {
                    format!("{} today", format_hms(app.running_secs(now).unwrap_or(0)))
                } else {
                    format!("{} today", format_hm(secs))
                };
                row(
                    app,
                    ui,
                    &cols,
                    sub.id,
                    &sub.name,
                    true,
                    secs as f32 / max_today as f32,
                    app.palette.task_color(sub.id),
                    &stat,
                    running,
                );
            }

            // Subtask creation row.
            if app.sub_for == Some(task.id) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(SUB_PREFIX);
                    let add_w = compact_button_width(app.palette.text_scale, 3);
                    let cancel_w = compact_button_width(app.palette.text_scale, 6);
                    let field_w = (ui.available_width() - add_w - cancel_w - 10.0).max(100.0);
                    ui.add_sized(
                        [field_w, cols.row_h],
                        egui::TextEdit::singleline(&mut app.sub_name).hint_text("Subtask name"),
                    );
                    ui.add_space(5.0);
                    if compact_button(ui, "Add", add_w, cols.row_h).clicked() {
                        let name = app.sub_name.clone();
                        app.add_task(&name, Some(task.id));
                        app.sub_name.clear();
                        app.sub_for = None;
                    }
                    ui.add_space(5.0);
                    if compact_button(ui, "Cancel", cancel_w, cols.row_h).clicked() {
                        app.sub_for = None;
                        app.sub_name.clear();
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(PARENT_PREFIX);
                    if compact_button(ui, "+ subtask", 0.0, cols.row_h)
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
            ui.add_space(2.0);
        }
    });
}

fn columns(app: &TrackerApp, ui: &egui::Ui, tops: &[crate::model::Task]) -> Columns {
    let scale = app.palette.text_scale;
    let row_h = (24.0 * scale).clamp(22.0, 30.0);
    let action_w = (26.0 * scale).clamp(23.0, 32.0);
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
    let actions_w = action_w * 2.0 + ACTION_GAP;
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
    ui: &mut egui::Ui,
    cols: &Columns,
    id: u64,
    name: &str,
    is_sub: bool,
    frac: f32,
    color: egui::Color32,
    stat: &str,
    running: Option<u64>,
) {
    let dim = app.palette.dim;
    let small = app.palette.small();
    let track = app.palette.track;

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
                        egui::Label::new(egui::RichText::new("└").size(small).color(dim)),
                    );
                    ui.add_space(SUB_BAR_W + SUB_GAP);
                } else {
                    ui.add_space(PARENT_PREFIX);
                }
                let mut text = egui::RichText::new(name);
                if !is_sub {
                    text = text.strong();
                }
                ui.add(egui::Label::new(text).truncate());
            },
        );
        progress_bar(ui, frac, color, track, cols.bar_w);
        ui.add_space(STAT_GAP);
        ui.label(egui::RichText::new(stat).size(small).color(dim));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = ACTION_GAP;
            if compact_icon_button(
                ui,
                "✓",
                "Complete (moves to archive)",
                cols.action_w,
                cols.row_h,
            ) {
                app.complete_task(id);
            }
            play_button(app, ui, id, running, cols.action_w, cols.row_h);
        });
    });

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

fn compact_icon_button(
    ui: &mut egui::Ui,
    icon: &str,
    tooltip: &str,
    width: f32,
    height: f32,
) -> bool {
    ui.add(
        egui::Button::new(icon)
            .small()
            .min_size(egui::vec2(width, height)),
    )
    .on_hover_text(tooltip)
    .clicked()
}

fn compact_button(ui: &mut egui::Ui, text: &str, min_width: f32, height: f32) -> egui::Response {
    ui.add(
        egui::Button::new(text)
            .small()
            .min_size(egui::vec2(min_width, height)),
    )
}

fn compact_button_width(scale: f32, chars: usize) -> f32 {
    16.0 * scale * 0.6 * chars as f32 + 20.0
}

fn play_button(
    app: &mut TrackerApp,
    ui: &mut egui::Ui,
    id: u64,
    running: Option<u64>,
    width: f32,
    height: f32,
) {
    if running == Some(id) {
        if compact_icon_button(ui, "■", "Stop", width, height) {
            app.stop_running();
        }
    } else if compact_icon_button(ui, "▶", "Start", width, height) {
        app.start(id);
    }
}
