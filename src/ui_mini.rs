use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};

use crate::app::TrackerApp;
use crate::model::{format_hm, format_hms, now_ts, today};
use crate::theme::Palette;
use crate::ui_kit::{Kind, icon_action, styled_button};

/// Floating always-on-top mini timer (separate OS window).
/// Shown only while `app.mini_visible`; closing the window hides it.
pub fn show(app: &mut TrackerApp, ctx: &egui::Context) {
    if !app.mini_visible {
        return;
    }
    let now = now_ts();
    let p = app.palette.clone();

    ctx.show_viewport_immediate(
        egui::ViewportId::from_hash_of("task_tracker_mini_timer"),
        egui::ViewportBuilder::default()
            .with_title("Task Timer")
            .with_inner_size([260.0, 150.0])
            .with_resizable(false)
            .with_always_on_top(),
        |ui, _class| {
            // User pressed X on the mini window -> hide it (reopen from main).
            if ui.input(|i| i.viewport().close_requested()) {
                app.mini_visible = false;
            }

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(p.panel).inner_margin(Margin {
                    left: 16,
                    right: 12,
                    top: 12,
                    bottom: 12,
                }))
                .show(ui, |ui| match app.active_task_id() {
                    Some(id) => {
                        let paused = app.paused_task_id() == Some(id);
                        let secs = app.active_secs(now).unwrap_or(0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(RichText::new(app.task_name(id)).strong());
                            if paused {
                                ui.label(RichText::new("Paused").size(p.small()).color(p.dim));
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_action(
                                        ui,
                                        &p,
                                        "×",
                                        "Hide mini timer",
                                        24.0,
                                        24.0,
                                        Kind::Ghost,
                                    ) {
                                        app.mini_visible = false;
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format_hms(secs))
                                .size(30.0 * p.text_scale)
                                .strong()
                                .color(if paused { p.dim } else { p.accent }),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if styled_button(
                                ui,
                                &p,
                                if paused { "Resume" } else { "Pause" },
                                68.0,
                                26.0,
                                egui::vec2(10.0, 2.0),
                                Kind::Primary,
                            )
                            .clicked()
                            {
                                if paused {
                                    app.resume_running();
                                } else {
                                    app.pause_running();
                                }
                            }
                            if styled_button(
                                ui,
                                &p,
                                "Stop",
                                0.0,
                                26.0,
                                egui::vec2(12.0, 2.0),
                                Kind::Secondary,
                            )
                            .clicked()
                            {
                                app.stop_running();
                            }
                        });
                    }
                    None => {
                        ui.label(RichText::new("No timer running").color(p.dim));
                        ui.add_space(6.0);
                        mini_stat(ui, &p, "Today", &format_hm(app.day_total(today(), now)));
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Start a timer from Projects.")
                                .size(p.small())
                                .color(p.faint),
                        );
                    }
                });

            // Keep the live counter ticking.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        },
    );
}

fn mini_stat(ui: &mut egui::Ui, p: &Palette, label: &str, value: &str) {
    egui::Frame::new()
        .fill(p.card())
        .stroke(Stroke::new(1.0, p.border()))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin {
            left: 10,
            right: 10,
            top: 6,
            bottom: 6,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).size(p.small()).color(p.dim));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(value).strong().color(p.text));
                });
            });
        });
}
