use chrono::{Days, NaiveDate};
use eframe::egui;

use crate::app::{TrackerApp, color_bar, selectable_button};
use crate::model::{format_hm, now_ts, today};

/// Stats tab: bar chart + per-project averages.
pub fn show(app: &mut TrackerApp, ui: &mut egui::Ui) {
    let now = now_ts();
    let text = app.palette.text;
    let dim = app.palette.dim;
    let faint = app.palette.faint;
    let accent = app.palette.accent;
    let small = app.palette.small();
    let scale = app.palette.text_scale;

    ui.horizontal(|ui| {
        ui.heading("Stats");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if selectable_button(ui, "30 days", app.graph_days == 30, 72.0).clicked() {
                app.graph_days = 30;
            }
            if selectable_button(ui, "7 days", app.graph_days == 7, 64.0).clicked() {
                app.graph_days = 7;
            }
        });
    });
    let streak = app.streak(now);
    let streak_text = if streak == 1 {
        "1 day in a row".to_owned()
    } else {
        format!("{streak} days in a row")
    };
    ui.label(
        egui::RichText::new(format!(
            "This week {} · {}",
            format_hm(app.week_total(now)),
            streak_text
        ))
        .size(small)
        .color(dim),
    );
    ui.separator();

    let n = app.graph_days.max(1) as u64;
    let days: Vec<(NaiveDate, i64)> = (0..n)
        .map(|i| {
            let d = today().checked_sub_days(Days::new(i)).unwrap_or_else(today);
            (d, app.day_total(d, now))
        })
        .rev()
        .collect();

    let max_secs = days.iter().map(|(_, s)| *s).max().unwrap_or(0).max(1);

    // Bar chart area with a dedicated left gutter for hour labels and room
    // above the plot for value labels.
    let height = 220.0;
    let (resp, painter) = ui.allocate_painter(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let rect = resp.rect;
    let left_gutter = (58.0 * scale).max(44.0);
    let right_pad = 6.0;
    let top_pad = 20.0;
    let label_space = 24.0;
    let plot = egui::Rect::from_min_max(
        egui::pos2(rect.left() + left_gutter, rect.top() + top_pad),
        egui::pos2(rect.right() - right_pad, rect.bottom() - label_space),
    );
    let label_font = egui::FontId::new((small * 0.85).max(9.0), egui::FontFamily::Monospace);

    // Gridlines at 0 / half / max with hour labels in the left gutter.
    for frac in [0.0f32, 0.5, 1.0] {
        let y = plot.bottom() - plot.height() * frac;
        painter.line_segment(
            [egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
            egui::Stroke::new(1.0, faint),
        );
        painter.text(
            egui::pos2(plot.left() - 8.0, y),
            egui::Align2::RIGHT_CENTER,
            format_hm((max_secs as f32 * frac) as i64),
            label_font.clone(),
            dim,
        );
    }

    let gap = 5.0;
    let bar_w = ((plot.width() - gap * (n as f32 + 1.0)) / n as f32).max(1.0);
    for (i, (d, secs)) in days.iter().enumerate() {
        let x0 = plot.left() + gap + i as f32 * (bar_w + gap);
        if *secs > 0 {
            let h = (*secs as f32 / max_secs as f32) * plot.height();
            let bar = egui::Rect::from_min_max(
                egui::pos2(x0, plot.bottom() - h),
                egui::pos2(x0 + bar_w, plot.bottom()),
            );
            painter.rect_filled(bar, egui::CornerRadius::same(3), accent);
            // Value label on top of each non-empty bar.
            painter.text(
                egui::pos2(x0 + bar_w / 2.0, bar.top() - 3.0),
                egui::Align2::CENTER_BOTTOM,
                format_hm(*secs),
                label_font.clone(),
                text,
            );
        }
        // Date label (sparse for 30 days).
        if n <= 10 || i % 5 == 0 || i as u64 == n - 1 {
            painter.text(
                egui::pos2(x0 + bar_w / 2.0, rect.bottom() - 2.0),
                egui::Align2::CENTER_BOTTOM,
                d.format("%m/%d").to_string(),
                label_font.clone(),
                dim,
            );
        }
    }

    ui.separator();

    // Per-project averages: name left, value right-aligned on the content edge.
    ui.label(egui::RichText::new("Averages").strong());
    let body_h = ui.text_style_height(&egui::TextStyle::Body);
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        for task in app.all_projects() {
            let avg = app.combined_avg_per_day(task.id, now);
            if avg == 0 {
                continue;
            }
            let color = app.palette.task_color(task.id);
            ui.horizontal(|ui| {
                color_bar(ui, color, body_h);
                ui.add_space(6.0);
                ui.label(if task.archived {
                    format!("{} [archived]", task.name)
                } else {
                    task.name.clone()
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("avg {}", format_hm(avg)));
                });
            });
        }
    });
}
