use chrono::{Days, NaiveDate};
use eframe::egui::{self, Align2, CornerRadius, FontId, Margin, RichText, Stroke, Ui};

use crate::app::TrackerApp;
use crate::model::{format_hm, now_ts, today};
use crate::theme::Palette;
use crate::ui_kit::{card, color_bar, empty_state, fill_width, muted_tag, segment_button};

/// Stats tab: metric tiles, a rounded activity chart, and project averages.
pub fn show(app: &mut TrackerApp, ui: &mut Ui) {
    let p = app.palette.clone();
    let now = now_ts();
    let n = app.graph_days.max(1) as u64;
    let days: Vec<(NaiveDate, i64)> = (0..n)
        .map(|i| {
            let d = today().checked_sub_days(Days::new(i)).unwrap_or_else(today);
            (d, app.day_total(d, now))
        })
        .rev()
        .collect();

    let total: i64 = days.iter().map(|(_, s)| *s).sum();
    let active_days = days.iter().filter(|(_, s)| *s > 0).count();
    let avg = if active_days > 0 {
        total / active_days as i64
    } else {
        0
    };
    let best = days
        .iter()
        .max_by_key(|(_, s)| *s)
        .copied()
        .unwrap_or_else(|| (today(), 0));
    let best_secs = best.1;
    let max_raw = days.iter().map(|(_, s)| *s).max().unwrap_or(0);
    let streak = app.streak(now);
    let streak_value = if streak == 1 {
        "1 day".to_owned()
    } else {
        format!("{streak} days")
    };
    let streak_sub = if streak > 0 {
        "in a row"
    } else {
        "every day counts"
    };
    let range_start = days.first().map(|(d, _)| *d).unwrap_or_else(today);
    let range_end = days.last().map(|(d, _)| *d).unwrap_or_else(today);
    let range_label = format!(
        "Last {} days · {} – {}",
        n,
        range_start.format("%b %d"),
        range_end.format("%b %d")
    );

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Stats");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::new()
                        .fill(p.field)
                        .stroke(Stroke::new(1.0, p.border()))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin {
                            left: 3,
                            right: 3,
                            top: 3,
                            bottom: 3,
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                if segment_button(ui, &p, "30 days", app.graph_days == 30, 58.0)
                                    .clicked()
                                {
                                    app.graph_days = 30;
                                }
                                if segment_button(ui, &p, "7 days", app.graph_days == 7, 52.0)
                                    .clicked()
                                {
                                    app.graph_days = 7;
                                }
                            });
                        });
                });
            });
            ui.label(RichText::new(range_label).size(p.small()).color(p.dim));
            ui.add_space(12.0);

            let best_sub = if best_secs > 0 {
                best.0.format("%b %d").to_string()
            } else {
                "No activity yet".to_owned()
            };
            let tiles = [
                (
                    "Period total",
                    format_hm(total),
                    format!(
                        "{} active day{}",
                        active_days,
                        if active_days == 1 { "" } else { "s" }
                    ),
                ),
                ("Daily average", format_hm(avg), "per active day".to_owned()),
                ("Best day", format_hm(best_secs), best_sub),
                ("Streak", streak_value, streak_sub.to_owned()),
            ];
            kpi_tiles(ui, &p, &tiles);
            ui.add_space(12.0);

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
                        ui.label(RichText::new("Daily activity").strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let peak = if max_raw > 0 {
                                format!("peak {}", format_hm(max_raw))
                            } else {
                                "no activity".to_owned()
                            };
                            ui.label(RichText::new(peak).size(p.small()).color(p.dim));
                        });
                    });
                    ui.add_space(4.0);
                    activity_chart(ui, &p, &days, max_raw);
                });
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Project averages").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("per active day").size(p.small()).color(p.dim));
                });
            });
            ui.add_space(6.0);

            let averages: Vec<(crate::model::Task, i64)> = app
                .all_projects()
                .into_iter()
                .filter_map(|task| {
                    let avg = app.combined_avg_per_day(task.id, now);
                    (avg > 0).then_some((task, avg))
                })
                .collect();
            if averages.is_empty() {
                empty_state(
                    ui,
                    &p,
                    "○",
                    "No averages yet",
                    "Track some time and per-project averages will appear here.",
                    None,
                );
            } else {
                card(&p)
                    .inner_margin(Margin {
                        left: 14,
                        right: 14,
                        top: 8,
                        bottom: 8,
                    })
                    .show(ui, |ui| {
                        fill_width(ui);
                        let row_h = (26.0 * p.text_scale).clamp(24.0, 30.0);
                        for (idx, (task, avg)) in averages.iter().enumerate() {
                            if idx > 0 {
                                ui.add_space(4.0);
                            }
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.set_min_width(ui.available_width());
                                color_bar(ui, p.task_color(task.id), (row_h - 8.0).max(12.0));
                                ui.add_space(10.0);
                                let mut name = RichText::new(&task.name);
                                if task.archived {
                                    name = name.color(p.dim);
                                }
                                ui.add(egui::Label::new(name).truncate());
                                if task.archived {
                                    ui.add_space(6.0);
                                    muted_tag(ui, &p, "archived");
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        ui.label(
                                            RichText::new(format_hm(*avg)).strong().color(p.text),
                                        );
                                        ui.label(RichText::new("avg").size(p.small()).color(p.dim));
                                    },
                                );
                            });
                        }
                    });
            }
        });
}

fn kpi_tiles(ui: &mut Ui, p: &Palette, tiles: &[(&str, String, String)]) {
    let gap = 10.0;
    let full_w = ui.available_width();
    let cols = if full_w >= 600.0 { 4 } else { 2 };
    let cw = ((full_w - gap * (cols as f32 - 1.0)) / cols as f32).max(100.0);
    for (row, chunk) in tiles.chunks(cols).enumerate() {
        if row > 0 {
            ui.add_space(gap);
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (i, (label, value, sub)) in chunk.iter().enumerate() {
                if i > 0 {
                    ui.add_space(gap);
                }
                ui.allocate_ui_with_layout(
                    egui::vec2(cw, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_width(cw);
                        kpi_card(ui, p, label, value, sub);
                    },
                );
            }
        });
    }
}

fn kpi_card(ui: &mut Ui, p: &Palette, label: &str, value: &str, sub: &str) {
    card(p)
        .inner_margin(Margin {
            left: 12,
            right: 12,
            top: 9,
            bottom: 9,
        })
        .show(ui, |ui| {
            fill_width(ui);
            ui.label(RichText::new(label).size(p.small()).color(p.dim));
            ui.add_space(1.0);
            ui.label(
                RichText::new(value)
                    .size(21.0 * p.text_scale)
                    .strong()
                    .color(p.text),
            );
            ui.add_space(1.0);
            ui.label(RichText::new(sub).size(p.small()).color(p.faint));
        });
}

fn activity_chart(ui: &mut Ui, p: &Palette, days: &[(NaiveDate, i64)], max_raw: i64) {
    let scale = p.text_scale;
    let height = (205.0 * scale).clamp(170.0, 280.0);
    let (_, _) = ui.allocate_exact_size(egui::vec2(0.0, 0.0), egui::Sense::hover());
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            fill_width(ui);
            let (resp, painter) = ui.allocate_painter(
                egui::vec2(ui.available_width(), height),
                egui::Sense::hover(),
            );
            let rect = resp.rect;
            let left_gutter = (54.0 * scale).max(42.0);
            let right_pad = 4.0;
            let top_pad = (24.0 * scale).max(22.0);
            let bottom_pad = (24.0 * scale).max(22.0);
            let plot = egui::Rect::from_min_max(
                egui::pos2(rect.left() + left_gutter, rect.top() + top_pad),
                egui::pos2(rect.right() - right_pad, rect.bottom() - bottom_pad),
            );
            let n = days.len().max(1);
            let slot_w = plot.width() / n as f32;
            let max_secs = max_raw.max(1) as f32;
            let label_font = FontId::new((p.small() * 0.82).max(9.0), egui::FontFamily::Monospace);

            for frac in [0.0f32, 0.5, 1.0] {
                let y = plot.bottom() - plot.height() * frac;
                let line_color = if frac == 0.0 {
                    p.mix(p.card(), p.faint, 0.32)
                } else {
                    p.mix(p.card(), p.faint, 0.16)
                };
                painter.line_segment(
                    [egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
                    Stroke::new(1.0, line_color),
                );
                painter.text(
                    egui::pos2(plot.left() - 8.0, y),
                    Align2::RIGHT_CENTER,
                    format_hm((max_secs * frac) as i64),
                    label_font.clone(),
                    p.faint,
                );
            }

            let mut slots = Vec::with_capacity(n);
            for i in 0..n {
                let x0 = plot.left() + i as f32 * slot_w;
                let srect = egui::Rect::from_min_size(
                    egui::pos2(x0, plot.top()),
                    egui::vec2(slot_w, plot.height()),
                );
                slots.push(ui.interact(
                    srect,
                    ui.scope_id().with(("stat-slot", i)),
                    egui::Sense::hover(),
                ));
            }

            let bar_w = (slot_w * 0.52).clamp(2.0, 58.0 * scale);
            let best_i = days
                .iter()
                .enumerate()
                .max_by_key(|(_, (_, s))| *s)
                .map(|(i, _)| i)
                .unwrap_or(0);

            for (i, (d, secs)) in days.iter().enumerate() {
                let x0 = plot.left() + i as f32 * slot_w;
                let hovered = slots[i].hovered();
                if hovered {
                    let bg = egui::Rect::from_min_size(
                        egui::pos2(x0 + 2.0, plot.top()),
                        egui::vec2((slot_w - 4.0).max(0.0), plot.height()),
                    );
                    painter.rect_filled(bg, CornerRadius::same(6), p.mix(p.card(), p.text, 0.045));
                }
                if *secs > 0 {
                    let h = (*secs as f32 / max_secs) * plot.height();
                    let bar = egui::Rect::from_min_max(
                        egui::pos2(x0 + (slot_w - bar_w) / 2.0, plot.bottom() - h),
                        egui::pos2(x0 + (slot_w + bar_w) / 2.0, plot.bottom()),
                    );
                    let highlight = hovered || i == n - 1 || i == best_i;
                    let fill = if highlight {
                        p.accent
                    } else {
                        p.mix(p.accent, p.card(), 0.22)
                    };
                    painter.rect_filled(
                        bar,
                        CornerRadius {
                            nw: 4,
                            ne: 4,
                            sw: 0,
                            se: 0,
                        },
                        fill,
                    );
                    if n <= 10 || i == best_i || i == n - 1 || hovered {
                        painter.text(
                            egui::pos2(bar.center().x, bar.top() - 4.0),
                            Align2::CENTER_BOTTOM,
                            format_hm(*secs),
                            label_font.clone(),
                            if i == n - 1 { p.text } else { p.dim },
                        );
                    }
                }
                if n <= 10 || i % 5 == 0 || i == n - 1 {
                    painter.text(
                        egui::pos2(x0 + slot_w / 2.0, rect.bottom() - 2.0),
                        Align2::CENTER_BOTTOM,
                        d.format("%b %d").to_string(),
                        label_font.clone(),
                        if i == n - 1 { p.text } else { p.dim },
                    );
                }
            }

            if max_raw == 0 {
                painter.text(
                    plot.center(),
                    Align2::CENTER_CENTER,
                    "No activity in this range",
                    label_font,
                    p.dim,
                );
            }

            for (resp, (d, secs)) in slots.into_iter().zip(days.iter()) {
                let _ = resp.on_hover_ui(|ui| {
                    ui.label(RichText::new(d.format("%a, %b %d").to_string()).strong());
                    if *secs > 0 {
                        ui.label(format!("{} tracked", format_hm(*secs)));
                    } else {
                        ui.label(RichText::new("No activity").color(p.dim));
                    }
                });
            }
        },
    );
}
