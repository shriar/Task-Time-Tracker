use chrono::{Days, NaiveDate};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, RichText, Stroke, Ui};

use crate::app::{Tab, TrackerApp};
use crate::model::{format_hm, now_ts, today};
use crate::theme::Palette;
use crate::ui_kit::{
    CONTROL_HEIGHT, Kind, button, card, color_bar, empty_state, fill_width, ghost_button,
    muted_tag, segment_button, soft_button, styled_button,
};

/// Stats tab: metric tiles, a rounded activity chart, and project averages.
pub fn show(app: &mut TrackerApp, ui: &mut Ui) {
    let p = app.palette.clone();
    let now = now_ts();
    let n = app.graph_days.max(1) as u64;
    let all_projects = app.all_projects();
    if all_projects.is_empty() {
        app.stats_filter_open = false;
    }
    let hidden_live = all_projects
        .iter()
        .filter(|t| !app.project_stats_visible(t.id))
        .count();
    let visible_count = all_projects.len() - hidden_live;
    let all_hidden = !all_projects.is_empty() && visible_count == 0;
    let days: Vec<(NaiveDate, i64)> = (0..n)
        .map(|i| {
            let d = today().checked_sub_days(Days::new(i)).unwrap_or_else(today);
            (d, app.stats_day_total(d, now))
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
    let streak = app.stats_streak(now);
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
    let range_label = if n == 1 {
        format!("Today · {}", range_end.format("%b %d"))
    } else {
        format!(
            "Last {} days · {} – {}",
            n,
            range_start.format("%b %d"),
            range_end.format("%b %d")
        )
    };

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
            ui.horizontal(|ui| {
                ui.heading("Stats");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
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
                                if segment_button(ui, &p, "1 day", app.graph_days == 1, 44.0)
                                    .clicked()
                                {
                                    app.graph_days = 1;
                                }
                            });
                        });
                    if !all_projects.is_empty() {
                        let label = if hidden_live == 0 {
                            "Projects".to_owned()
                        } else {
                            format!("Projects ({visible_count}/{})", all_projects.len())
                        };
                        let resp = if app.stats_filter_open || hidden_live > 0 {
                            soft_button(ui, &p, &label, 0.0, CONTROL_HEIGHT)
                        } else {
                            button(ui, &p, &label, 0.0)
                        };
                        if resp
                            .on_hover_text("Choose which projects are shown in Stats")
                            .clicked()
                        {
                            app.stats_filter_open = !app.stats_filter_open;
                        }
                    }
                });
            });
            ui.label(RichText::new(range_label).size(p.small()).color(p.dim));
            if app.stats_filter_open && !all_projects.is_empty() {
                ui.add_space(10.0);
                stats_filter_panel(app, ui, &p, &all_projects, hidden_live);
                ui.add_space(10.0);
            } else {
                ui.add_space(12.0);
            }

            if all_hidden {
                if empty_state(
                    ui,
                    &p,
                    "○",
                    "All projects are hidden",
                    "Turn a project back on to see its Stats.",
                    Some("Show all projects"),
                ) {
                    app.show_all_stats_projects();
                }
                return;
            }

            if total == 0 {
                // One quiet empty state beats a stack of zeroed cards.
                let wider_range: Option<i64> = if app.graph_days == 1 {
                    Some(7)
                } else if app.graph_days == 7 {
                    Some(30)
                } else {
                    None
                };
                let has_older = !app.db.entries.is_empty() && wider_range.is_some();
                let action = if has_older {
                    if wider_range == Some(7) {
                        "Show 7 days"
                    } else {
                        "Show 30 days"
                    }
                } else {
                    "Go to Projects"
                };
                if empty_state(
                    ui,
                    &p,
                    "○",
                    "No activity in this range",
                    "Start a timer in Projects or add an entry in Log.",
                    Some(action),
                ) {
                    if has_older && let Some(days) = wider_range {
                        app.graph_days = days;
                    } else {
                        app.tab = Tab::Track;
                    }
                }
                return;
            }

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

            let mut shares: Vec<(crate::model::Task, i64)> = all_projects
                .iter()
                .filter(|task| app.project_stats_visible(task.id))
                .filter_map(|task| {
                    let secs = app.combined_range_secs(task.id, range_start, range_end, now);
                    (secs > 0).then(|| (task.clone(), secs))
                })
                .collect();
            shares.sort_by(|a, b| {
                b.1.cmp(&a.1)
                    .then_with(|| a.0.name.to_lowercase().cmp(&b.0.name.to_lowercase()))
            });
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
                        ui.label(RichText::new("Time by project").strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let note = if n == 1 {
                                "today".to_owned()
                            } else {
                                format!("last {} days", n)
                            };
                            ui.label(RichText::new(note).size(p.small()).color(p.dim));
                        });
                    });
                    ui.add_space(8.0);
                    project_pie(ui, &p, &shares, total);
                });
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Project averages").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("per active day").size(p.small()).color(p.dim));
                });
            });
            ui.add_space(6.0);

            let averages: Vec<(crate::model::Task, i64)> = all_projects
                .iter()
                .filter(|task| app.project_stats_visible(task.id))
                .filter_map(|task| {
                    let avg = app.combined_avg_per_day(task.id, now);
                    (avg > 0).then(|| (task.clone(), avg))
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

fn stats_filter_panel(
    app: &mut TrackerApp,
    ui: &mut Ui,
    p: &Palette,
    all_projects: &[crate::model::Task],
    hidden_live: usize,
) {
    card(p)
        .inner_margin(Margin {
            left: 12,
            right: 12,
            top: 10,
            bottom: 10,
        })
        .show(ui, |ui| {
            fill_width(ui);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Projects shown in Stats").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if hidden_live > 0
                        && ghost_button(ui, p, "Show all", 0.0, 24.0)
                            .on_hover_text("Show every project in Stats")
                            .clicked()
                    {
                        app.show_all_stats_projects();
                    }
                });
            });
            ui.add_space(3.0);
            ui.label(
                RichText::new("Click a project to include or hide its time in Stats.")
                    .size(p.small())
                    .color(p.dim),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                for task in all_projects {
                    let visible = app.project_stats_visible(task.id);
                    let mut label = format!("{}  {}", if visible { "✓" } else { "○" }, task.name);
                    if task.archived {
                        label.push_str(" · archived");
                    }
                    let kind = if visible {
                        Kind::SoftAccent
                    } else {
                        Kind::Secondary
                    };
                    let resp = styled_button(ui, p, &label, 0.0, 28.0, egui::vec2(10.0, 2.0), kind)
                        .on_hover_text(if visible {
                            "Hide from Stats"
                        } else {
                            "Show in Stats"
                        });
                    if resp.clicked() {
                        app.set_project_stats_visible(task.id, !visible);
                    }
                }
            });
        });
}

fn project_pie(ui: &mut Ui, p: &Palette, items: &[(crate::model::Task, i64)], total: i64) {
    if items.is_empty() || total <= 0 {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("No tracked time in this range").color(p.dim));
        });
        ui.add_space(12.0);
        return;
    }
    let size = (190.0 * p.text_scale).clamp(150.0, 235.0);
    let colors: Vec<Color32> = items.iter().map(|(t, _)| p.task_color(t.id)).collect();
    if ui.available_width() >= 520.0 {
        ui.horizontal(|ui| {
            let hovered = pie_disc(ui, p, items, &colors, total, size);
            ui.add_space(22.0);
            let avail = ui.available_width();
            ui.allocate_ui_with_layout(
                egui::vec2(avail, size),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_width(avail);
                    pie_legend(ui, p, items, &colors, total, hovered);
                },
            );
        });
    } else {
        ui.vertical_centered(|ui| {
            let _ = pie_disc(ui, p, items, &colors, total, size);
        });
        ui.add_space(12.0);
        pie_legend(ui, p, items, &colors, total, None);
    }
}

fn pie_disc(
    ui: &mut Ui,
    p: &Palette,
    items: &[(crate::model::Task, i64)],
    colors: &[Color32],
    total: i64,
    size: f32,
) -> Option<usize> {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let radius = (size * 0.5 - 4.5).max(1.0);

    let mut hovered = None;
    if resp.hovered()
        && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
    {
        let v = pos - center;
        if v.length() <= radius {
            let relative = v.y.atan2(v.x) + std::f32::consts::FRAC_PI_2;
            let angle = relative.rem_euclid(std::f32::consts::TAU);
            let frac = angle / std::f32::consts::TAU;
            let mut acc = 0.0f32;
            for (i, (_, secs)) in items.iter().enumerate() {
                let share = *secs as f32 / total as f32;
                if frac >= acc && frac < acc + share {
                    hovered = Some(i);
                    break;
                }
                acc += share;
            }
        }
    }

    let gap = if items.len() > 1 { 0.012 } else { 0.0 };
    let mut start = -std::f32::consts::FRAC_PI_2;
    for (i, ((_, secs), color)) in items.iter().zip(colors).enumerate() {
        let sweep = std::f32::consts::TAU * (*secs as f32 / total as f32);
        let a0 = start + gap * 0.5;
        let a1 = start + sweep - gap * 0.5;
        if a1 > a0 {
            let fill = if hovered == Some(i) {
                p.mix(*color, Color32::WHITE, 0.18)
            } else {
                *color
            };
            let r = radius + if hovered == Some(i) { 3.0 } else { 0.0 };
            draw_wedge(&painter, center, r, a0, a1, fill);
        }
        start += sweep;
    }
    painter.circle_stroke(center, radius + 1.0, Stroke::new(1.0, p.border()));

    if let Some(idx) = hovered
        && let Some((task, secs)) = items.get(idx)
    {
        let pct = (*secs as f32 / total as f32) * 100.0;
        let _ = resp.on_hover_ui_at_pointer(|ui| {
            ui.label(RichText::new(&task.name).strong());
            ui.label(format!("{} · {:.1}%", format_hm(*secs), pct));
        });
    }
    hovered
}

fn draw_wedge(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    start: f32,
    end: f32,
    fill: Color32,
) {
    if radius <= 0.0 || end <= start {
        return;
    }
    let segs = (((end - start) / (std::f32::consts::TAU / 72.0)).ceil() as usize).max(1);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, fill);
    for i in 0..=segs {
        let a = start + (end - start) * (i as f32 / segs as f32);
        mesh.colored_vertex(center + egui::vec2(a.cos(), a.sin()) * radius, fill);
    }
    for i in 0..segs {
        mesh.add_triangle(0, i as u32 + 1, i as u32 + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn pie_legend(
    ui: &mut Ui,
    p: &Palette,
    items: &[(crate::model::Task, i64)],
    colors: &[Color32],
    total: i64,
    hovered: Option<usize>,
) {
    let row_h = (25.0 * p.text_scale).clamp(22.0, 30.0);
    for (idx, ((task, secs), color)) in items.iter().zip(colors).enumerate() {
        let pct = (*secs as f32 / total as f32) * 100.0;
        egui::Frame::new()
            .fill(if hovered == Some(idx) {
                p.mix(p.card(), p.text, 0.05)
            } else {
                Color32::TRANSPARENT
            })
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin {
                left: 4,
                right: 4,
                top: 2,
                bottom: 2,
            })
            .show(ui, |ui| {
                fill_width(ui);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.set_min_width(ui.available_width());
                    color_bar(ui, *color, (row_h - 8.0).max(12.0));
                    ui.add_space(8.0);
                    let mut name = RichText::new(&task.name);
                    if task.archived {
                        name = name.color(p.dim);
                    }
                    ui.add(egui::Label::new(name).truncate());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.label(
                            RichText::new(format!("{:.1}%", pct))
                                .size(p.small())
                                .color(p.dim),
                        );
                        ui.label(RichText::new(format_hm(*secs)).strong().color(p.text));
                    });
                });
            });
    }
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
                        // Right-align the final value so it never clips at the
                        // card edge, except for a single-day chart where the
                        // bar itself is centered.
                        let (pos, align) = if i == n - 1 && n > 1 {
                            (
                                egui::pos2(rect.right() - 2.0, bar.top() - 4.0),
                                Align2::RIGHT_BOTTOM,
                            )
                        } else {
                            (
                                egui::pos2(bar.center().x, bar.top() - 4.0),
                                Align2::CENTER_BOTTOM,
                            )
                        };
                        painter.text(
                            pos,
                            align,
                            format_hm(*secs),
                            label_font.clone(),
                            if i == n - 1 { p.text } else { p.dim },
                        );
                    }
                }
                // Anchor every-5th labels to the final day so the last two
                // labels don't collide in narrow 30-day charts.
                if n <= 10 || (n - 1 - i).is_multiple_of(5) {
                    let (pos, align) = if i == n - 1 && n > 1 {
                        (
                            egui::pos2(rect.right() - 2.0, rect.bottom() - 2.0),
                            Align2::RIGHT_BOTTOM,
                        )
                    } else {
                        (
                            egui::pos2(x0 + slot_w / 2.0, rect.bottom() - 2.0),
                            Align2::CENTER_BOTTOM,
                        )
                    };
                    painter.text(
                        pos,
                        align,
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
