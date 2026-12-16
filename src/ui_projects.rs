use eframe::egui;

use crate::app::{CONTROL_HEIGHT, TrackerApp, button};

const ACCENT_W: f32 = 4.0;
const ACCENT_GAP: f32 = 12.0;
const INDENT: f32 = 20.0;
const TREE_W: f32 = 16.0;
const SUB_BAR_W: f32 = 3.0;
const SUB_GAP: f32 = 10.0;
const ACTION_GAP: f32 = 6.0;

/// Width a monospace button needs for `chars` characters, including padding
/// and a little breathing room, so every row's action columns line up.
fn text_button_width(text_scale: f32, chars: usize) -> f32 {
    16.0 * text_scale * 0.6 * chars as f32 + 28.0
}

/// Projects tab: add / rename / archive / unarchive / delete.
/// Archived projects are hidden from Track but keep their Log & Stats history.
pub fn show(app: &mut TrackerApp, ui: &mut egui::Ui) {
    let dim = app.palette.dim;
    let small = app.palette.small();

    ui.heading("Projects");
    ui.separator();

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let add_w = text_button_width(app.palette.text_scale, 11);
        let field_w = (ui.available_width() - add_w - 6.0).max(120.0);
        ui.add_sized(
            [field_w, CONTROL_HEIGHT],
            egui::TextEdit::singleline(&mut app.new_project).hint_text("New project"),
        );
        ui.add_space(6.0);
        if button(ui, "Add project", add_w).clicked() {
            let name = app.new_project.clone();
            app.add_task(&name, None);
            app.new_project.clear();
        }
    });
    ui.separator();

    ui.spacing_mut().item_spacing.y = 8.0;

    let active: Vec<_> = app
        .all_projects()
        .into_iter()
        .filter(|t| !t.archived)
        .collect();
    let archived = app.archived_projects();

    if active.is_empty() {
        ui.label(
            egui::RichText::new("No active projects.")
                .size(small)
                .color(dim),
        );
    }
    for task in active {
        let n_subs = app.all_subtasks(task.id).len();
        task_row(app, ui, task.id, &task.name, false, false, n_subs);
        for sub in app.all_subtasks(task.id) {
            task_row(app, ui, sub.id, &sub.name, sub.archived, true, 0);
        }
    }

    ui.separator();
    ui.label(egui::RichText::new("Archived").strong());
    ui.label(
        egui::RichText::new("Hidden from Track. History in Log & Stats is kept.")
            .size(small)
            .color(dim),
    );
    if archived.is_empty() {
        ui.label(
            egui::RichText::new("Nothing archived.")
                .size(small)
                .color(dim),
        );
    }
    for task in archived {
        task_row(app, ui, task.id, &task.name, true, false, 0);
        for sub in app.all_subtasks(task.id) {
            task_row(app, ui, sub.id, &sub.name, sub.archived, true, 0);
        }
    }
}

fn task_row(
    app: &mut TrackerApp,
    ui: &mut egui::Ui,
    id: u64,
    name: &str,
    archived: bool,
    is_sub: bool,
    n_subs: usize,
) {
    let dim = app.palette.dim;
    let small = app.palette.small();
    let scale = app.palette.text_scale;
    let content_x = if is_sub {
        INDENT + TREE_W + SUB_BAR_W + SUB_GAP
    } else {
        ACCENT_W + ACCENT_GAP
    };

    // Inline rename editor.
    if app.rename_id == Some(id) {
        let save_w = text_button_width(scale, 4);
        let cancel_w = text_button_width(scale, 6);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.set_min_width(ui.available_width());
            ui.add_space(content_x);
            let field_w = (ui.available_width() - save_w - cancel_w - 12.0).max(120.0);
            ui.add_sized(
                [field_w, CONTROL_HEIGHT],
                egui::TextEdit::singleline(&mut app.rename_text),
            );
            ui.add_space(6.0);
            if button(ui, "Save", save_w).clicked() {
                let new_name = app.rename_text.clone();
                app.rename_task(id, &new_name);
                app.rename_id = None;
            }
            ui.add_space(6.0);
            if button(ui, "Cancel", cancel_w).clicked() {
                app.rename_id = None;
            }
        });
        return;
    }

    let color = if is_sub {
        dim
    } else {
        app.palette.task_color(id)
    };
    let rename_w = text_button_width(scale, 6);
    let mid_w = text_button_width(scale, 9);
    let del_w = text_button_width(scale, 6);
    let body_h = ui.text_style_height(&egui::TextStyle::Body);
    let trimmed_name = name.trim();

    let resp = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.set_min_width(ui.available_width());
        if is_sub {
            ui.add_space(INDENT);
            ui.add_sized(
                [TREE_W, body_h],
                egui::Label::new(egui::RichText::new("└").size(small).color(dim)),
            );
            ui.add_space(SUB_BAR_W + SUB_GAP);
        } else {
            ui.add_space(ACCENT_W + ACCENT_GAP);
        }

        let name_text = if archived {
            format!("{trimmed_name} [completed]")
        } else {
            trimmed_name.to_owned()
        };
        if is_sub || archived {
            ui.label(egui::RichText::new(name_text).color(dim));
        } else {
            ui.label(egui::RichText::new(name_text).strong());
            if n_subs > 0 {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(format!(
                        "({} subtask{})",
                        n_subs,
                        if n_subs == 1 { "" } else { "s" }
                    ))
                    .size(small)
                    .color(dim),
                );
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = ACTION_GAP;
            if button(ui, "Delete", del_w).clicked() {
                app.delete_task(id);
            }
            if archived {
                if button(ui, "Unarchive", mid_w).clicked() {
                    app.set_archived(id, false);
                }
            } else if is_sub {
                if button(ui, "Complete", mid_w).clicked() {
                    app.complete_task(id);
                }
            } else if button(ui, "Archive", mid_w).clicked() {
                app.set_archived(id, true);
            }
            if button(ui, "Rename", rename_w).clicked() {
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
            egui::pos2(bar_x, rect.top()),
            egui::vec2(bar_w, rect.height()),
        ),
        egui::CornerRadius::same(2),
        color,
    );
}
