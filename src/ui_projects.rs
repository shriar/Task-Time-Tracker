use eframe::egui::{self, Margin, RichText, Ui};

use crate::app::TrackerApp;
use crate::theme::Palette;
use crate::ui_kit::{
    CONTROL_HEIGHT, Kind, button_width, card, danger_button, divider, empty_state, fill_width,
    ghost_button, muted_tag, primary_button, styled_button,
};

const ACCENT_W: f32 = 4.0;
const ACCENT_GAP: f32 = 12.0;
const INDENT: f32 = 20.0;
const TREE_W: f32 = 16.0;
const SUB_BAR_W: f32 = 3.0;
const SUB_GAP: f32 = 10.0;
const ACTION_GAP: f32 = 4.0;

/// Projects tab: add / rename / archive / unarchive / delete.
/// Archived projects are hidden from Track but keep their Log & Stats history.
pub fn show(app: &mut TrackerApp, ui: &mut Ui) {
    let p = app.palette.clone();
    let scale = p.text_scale;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.heading("Projects");

            let active: Vec<_> = app
                .all_projects()
                .into_iter()
                .filter(|t| !t.archived)
                .collect();
            let archived = app.archived_projects();

            ui.label(
                RichText::new(format!(
                    "{} active project{} · {} archived",
                    active.len(),
                    if active.len() == 1 { "" } else { "s" },
                    archived.len()
                ))
                .size(p.small())
                .color(p.dim),
            );
            ui.add_space(12.0);

            // Add project bar: full-width field + primary action.
            card(&p)
                .inner_margin(Margin {
                    left: 12,
                    right: 12,
                    top: 10,
                    bottom: 10,
                })
                .show(ui, |ui| {
                    fill_width(ui);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let add_w = button_width(scale, 11).max(104.0);
                        let field_w = (ui.available_width() - add_w - 8.0).max(120.0);
                        let enter = ui
                            .add_sized(
                                [field_w, CONTROL_HEIGHT],
                                egui::TextEdit::singleline(&mut app.new_project)
                                    .hint_text("New project name"),
                            )
                            .lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if primary_button(ui, &p, "Add project", add_w).clicked() || enter {
                            let name = app.new_project.clone();
                            app.add_task(&name, None);
                            app.new_project.clear();
                        }
                    });
                });
            ui.add_space(12.0);

            if active.is_empty() {
                empty_state(
                    ui,
                    &p,
                    "○",
                    "No active projects",
                    "Type a name above and press Enter to start tracking.",
                    None,
                );
            } else {
                card(&p)
                    .inner_margin(Margin {
                        left: 12,
                        right: 12,
                        top: 6,
                        bottom: 6,
                    })
                    .show(ui, |ui| {
                        fill_width(ui);
                        let mut first = true;
                        for task in &active {
                            if !first {
                                divider(ui, &p);
                            }
                            first = false;
                            let n_subs = app.all_subtasks(task.id).len();
                            task_row(app, ui, &p, task.id, &task.name, false, false, n_subs);
                            for sub in app.all_subtasks(task.id) {
                                divider(ui, &p);
                                task_row(app, ui, &p, sub.id, &sub.name, sub.archived, true, 0);
                            }
                        }
                    });
            }

            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new("Archived").strong());
                muted_tag(ui, &p, &archived.len().to_string());
            });
            ui.add_space(1.0);
            ui.label(
                RichText::new("Hidden from Track. History in Log & Stats is kept.")
                    .size(p.small())
                    .color(p.dim),
            );
            ui.add_space(8.0);

            if archived.is_empty() {
                ui.label(
                    RichText::new("Nothing archived.")
                        .size(p.small())
                        .color(p.faint),
                );
            } else {
                card(&p)
                    .inner_margin(Margin {
                        left: 12,
                        right: 12,
                        top: 6,
                        bottom: 6,
                    })
                    .show(ui, |ui| {
                        fill_width(ui);
                        let mut first = true;
                        for task in &archived {
                            if !first {
                                divider(ui, &p);
                            }
                            first = false;
                            task_row(app, ui, &p, task.id, &task.name, true, false, 0);
                            for sub in app.all_subtasks(task.id) {
                                divider(ui, &p);
                                task_row(app, ui, &p, sub.id, &sub.name, sub.archived, true, 0);
                            }
                        }
                    });
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn task_row(
    app: &mut TrackerApp,
    ui: &mut Ui,
    p: &Palette,
    id: u64,
    name: &str,
    archived: bool,
    is_sub: bool,
    n_subs: usize,
) {
    let scale = p.text_scale;
    let row_h = (28.0 * scale).clamp(26.0, 34.0);
    let action_h = (24.0 * scale).clamp(22.0, 28.0);
    let content_x = if is_sub {
        INDENT + TREE_W + SUB_BAR_W + SUB_GAP
    } else {
        ACCENT_W + ACCENT_GAP
    };

    // Inline rename editor.
    if app.rename_id == Some(id) {
        let save_w = button_width(scale, 4);
        let cancel_w = button_width(scale, 6);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.set_min_width(ui.available_width());
            ui.add_space(content_x);
            let field_w = (ui.available_width() - save_w - cancel_w - 12.0).max(120.0);
            let enter = ui
                .add_sized(
                    [field_w, CONTROL_HEIGHT],
                    egui::TextEdit::singleline(&mut app.rename_text),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(6.0);
            if styled_button(
                ui,
                p,
                "Save",
                save_w,
                CONTROL_HEIGHT,
                egui::vec2(10.0, 2.0),
                Kind::Primary,
            )
            .clicked()
                || enter
            {
                let new_name = app.rename_text.clone();
                app.rename_task(id, &new_name);
                app.rename_id = None;
            }
            ui.add_space(4.0);
            if ghost_button(ui, p, "Cancel", cancel_w, CONTROL_HEIGHT).clicked() {
                app.rename_id = None;
            }
        });
        return;
    }

    let color = if is_sub { p.faint } else { p.task_color(id) };
    let rename_w = button_width(scale, 6).max(64.0);
    let mid_w = button_width(scale, 9).max(78.0);
    let del_w = button_width(scale, 6).max(64.0);
    let trimmed_name = name.trim();

    let resp = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.set_min_width(ui.available_width());
        if is_sub {
            ui.add_space(INDENT);
            ui.add_sized(
                [TREE_W, row_h],
                egui::Label::new(RichText::new("└").size(p.small()).color(p.faint)),
            );
            ui.add_space(SUB_BAR_W + SUB_GAP);
        } else {
            ui.add_space(ACCENT_W + ACCENT_GAP);
        }

        if is_sub || archived {
            ui.add(egui::Label::new(RichText::new(trimmed_name).color(p.dim)).truncate());
        } else {
            ui.add(egui::Label::new(RichText::new(trimmed_name).strong()).truncate());
        }
        if archived {
            ui.add_space(6.0);
            muted_tag(ui, p, "completed");
        }
        if !is_sub && n_subs > 0 {
            ui.add_space(6.0);
            muted_tag(
                ui,
                p,
                &format!("{} subtask{}", n_subs, if n_subs == 1 { "" } else { "s" }),
            );
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = ACTION_GAP;
            if danger_button(ui, p, "Delete", del_w, action_h).clicked() {
                app.delete_task(id);
            }
            if archived {
                if ghost_button(ui, p, "Unarchive", mid_w, action_h).clicked() {
                    app.set_archived(id, false);
                }
            } else if is_sub {
                if ghost_button(ui, p, "Complete", mid_w, action_h).clicked() {
                    app.complete_task(id);
                }
            } else if ghost_button(ui, p, "Archive", mid_w, action_h).clicked() {
                app.set_archived(id, true);
            }
            if ghost_button(ui, p, "Rename", rename_w, action_h).clicked() {
                app.rename_id = Some(id);
                app.rename_text = name.to_owned();
            }
        });
    });

    let rect = resp.response.rect;
    let bar_x = rect.left() + if is_sub { INDENT + TREE_W } else { 0.0 };
    let bar_w = if is_sub { SUB_BAR_W } else { ACCENT_W };
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(bar_x, rect.top() + 2.0),
            egui::vec2(bar_w, (rect.height() - 4.0).max(2.0)),
        ),
        egui::CornerRadius::same(2),
        color,
    );
}
