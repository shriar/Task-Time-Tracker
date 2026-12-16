use std::collections::BTreeSet;
use std::path::PathBuf;

use chrono::{Datelike, Days, NaiveDate};
use eframe::egui;

use crate::model::*;
use crate::store::*;
use crate::theme::{self, Palette};
#[cfg(windows)]
use crate::tray::{self, AppTray, MENU_QUIT, MENU_SHOW};
#[cfg(windows)]
use crate::ui_mini;
#[cfg(target_os = "linux")]
use crate::{ipc, state};
use crate::{ui_graph, ui_history, ui_projects, ui_today};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Track,
    Log,
    Stats,
    Projects,
}

/// Shared horizontal inset for the top bar, content and bottom status bar so
/// every left edge and right edge lines up.
pub const CONTENT_MARGIN_X: i8 = 16;
/// Shared height for tabs and action buttons.
pub const CONTROL_HEIGHT: f32 = 28.0;

/// Standard-height button with an optional minimum width (0 = fit text).
pub fn button(ui: &mut egui::Ui, text: &str, min_width: f32) -> egui::Response {
    ui.add(egui::Button::new(text).min_size(egui::vec2(min_width, CONTROL_HEIGHT)))
}

/// Standard-height selectable button (tabs, range toggles).
pub fn selectable_button(
    ui: &mut egui::Ui,
    text: &str,
    selected: bool,
    min_width: f32,
) -> egui::Response {
    ui.add(egui::Button::selectable(selected, text).min_size(egui::vec2(min_width, CONTROL_HEIGHT)))
}

/// Fixed-size icon button with a hover tooltip.
pub fn icon_button(ui: &mut egui::Ui, icon: &str, tooltip: &str, width: f32) -> bool {
    ui.add(egui::Button::new(icon).min_size(egui::vec2(width, CONTROL_HEIGHT)))
        .on_hover_text(tooltip)
        .clicked()
}

/// Thin vertical accent bar.
pub fn color_bar(ui: &mut egui::Ui, color: egui::Color32, height: f32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(4.0, height), egui::Sense::hover());
    ui.painter()
        .rect_filled(r, egui::CornerRadius::same(2), color);
}

/// Slim horizontal progress bar, fixed width.
pub fn progress_bar(
    ui: &mut egui::Ui,
    frac: f32,
    color: egui::Color32,
    track: egui::Color32,
    width: f32,
) {
    let h = 6.0;
    let (r, _) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, egui::CornerRadius::same(3), track);
    let w = r.width() * frac.clamp(0.0, 1.0);
    if w >= 1.0 {
        let fill = egui::Rect::from_min_size(r.min, egui::vec2(w.max(5.0), h));
        p.rect_filled(fill, egui::CornerRadius::same(3), color);
    }
}

pub struct TrackerApp {
    pub db: Db,
    pub data_path: PathBuf,
    pub tab: Tab,
    pub sub_for: Option<u64>,
    pub sub_name: String,
    pub history_date: NaiveDate,
    pub graph_days: i64,
    pub new_project: String,
    pub rename_id: Option<u64>,
    pub rename_text: String,
    pub palette: Palette,
    /// True while the window is hidden (to the tray on Windows, or to the
    /// Omarchy bar) but the app keeps running so a timer keeps counting.
    pub window_hidden: bool,
    /// Set right before asking eframe to close the window for real.
    pub allow_close: bool,
    pub confirm_quit: bool,
    pub show_help: bool,
    #[cfg(windows)]
    pub mini_visible: bool,
    #[cfg(windows)]
    pub tray: Option<AppTray>,
    #[cfg(windows)]
    pub tray_was_running: bool,
    #[cfg(target_os = "linux")]
    pub ipc_rx: Option<std::sync::mpsc::Receiver<ipc::Command>>,
    #[cfg(target_os = "linux")]
    pub theme_rx: Option<std::sync::mpsc::Receiver<Palette>>,
    #[cfg(target_os = "linux")]
    pub state_path: PathBuf,
}

impl TrackerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let palette = theme::load();
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, &palette);

        let data_path = data_path();
        let mut db = Db::load(&data_path);
        // If the app was killed while a timer ran, stop it now so it
        // can't silently inflate. Normal quit already stops timers (on_exit).
        let now = now_ts();
        let mut dirty = false;
        for e in db.entries.iter_mut().filter(|e| e.is_running()) {
            e.end = Some(now);
            dirty = true;
        }
        if dirty {
            db.save(&data_path);
        }

        // Screenshot/testing hook: TASK_TRACKER_TAB=track|log|stats|projects
        let tab = std::env::var("TASK_TRACKER_TAB")
            .ok()
            .and_then(|s| match s.to_lowercase().as_str() {
                "log" => Some(Tab::Log),
                "stats" => Some(Tab::Stats),
                "projects" => Some(Tab::Projects),
                _ => Some(Tab::Track),
            })
            .unwrap_or(Tab::Track);

        let app = Self {
            db,
            data_path,
            tab,
            sub_for: None,
            sub_name: String::new(),
            history_date: today(),
            graph_days: 7,
            new_project: String::new(),
            rename_id: None,
            rename_text: String::new(),
            palette,
            window_hidden: false,
            allow_close: false,
            confirm_quit: false,
            show_help: false,
            #[cfg(windows)]
            mini_visible: false,
            #[cfg(windows)]
            tray: AppTray::new(),
            #[cfg(windows)]
            tray_was_running: false,
            #[cfg(target_os = "linux")]
            ipc_rx: ipc::serve(cc.egui_ctx.clone()),
            #[cfg(target_os = "linux")]
            theme_rx: theme::watch(cc.egui_ctx.clone()),
            #[cfg(target_os = "linux")]
            state_path: state::state_path(),
        };
        #[cfg(target_os = "linux")]
        app.sync_bar_state();
        app
    }

    fn persist(&self) {
        self.db.save(&self.data_path);
        #[cfg(target_os = "linux")]
        self.sync_bar_state();
    }

    /// Publish the running timer for the Omarchy bar widget.
    #[cfg(target_os = "linux")]
    fn sync_bar_state(&self) {
        let state = match self.db.entries.iter().find(|e| e.is_running()) {
            Some(entry) => {
                state::BarState::running(self.task_name(entry.task_id), entry.task_id, entry.start)
            }
            None => state::BarState::idle(),
        };
        if let Err(err) = state::write_state_to(&self.state_path, &state) {
            eprintln!("task-time-tracker: could not write bar state: {err}");
        }
    }

    fn set_window_visible(&mut self, ctx: &egui::Context, visible: bool) {
        self.window_hidden = !visible;
        // On Omarchy, park the window on a private Hyprland special workspace
        // while hidden so it can be restored later (Wayland cannot unminimize).
        #[cfg(target_os = "linux")]
        if visible {
            crate::hypr::show_window();
        } else {
            crate::hypr::hide_window();
        }
        #[cfg(windows)]
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(visible));
            if let Some(tray) = &self.tray {
                tray.set_shown(visible);
            }
        }
        if visible {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    #[cfg(windows)]
    fn poll_tray(&mut self, ctx: &egui::Context) {
        // Tray menu clicks (menu only offers Show + Quit).
        for id in tray::poll_menu() {
            if id == MENU_SHOW {
                self.set_window_visible(ctx, true);
            } else if id == MENU_QUIT {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        // Left-click toggles the window.
        if tray::poll_left_click() {
            let visible = self.window_hidden;
            self.set_window_visible(ctx, visible);
        }
        // Icon color follows the timer state.
        let running_id = self.running_task_id();
        let running = running_id.is_some();
        if running != self.tray_was_running {
            self.tray_was_running = running;
            if let Some(t) = &self.tray {
                let now = now_ts();
                let tip = match running_id {
                    Some(id) => format!(
                        "Task Time Tracker — {} {}",
                        self.task_name(id),
                        format_hms(self.running_secs(now).unwrap_or(0))
                    ),
                    None => "Task Time Tracker".to_owned(),
                };
                t.set_running(running, &tip);
            }
        }
    }

    fn request_quit(&mut self, ctx: &egui::Context) {
        if self.running_task_id().is_some() {
            self.confirm_quit = true;
        } else {
            self.quit_now(ctx);
        }
    }

    fn quit_now(&mut self, ctx: &egui::Context) {
        self.allow_close = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.confirm_quit {
                self.confirm_quit = false;
            } else if self.show_help {
                self.show_help = false;
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Q)) {
            self.request_quit(ctx);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::H)) {
            self.set_window_visible(ctx, false);
        }
        // Bare keys must not fire while the user is typing in a text field.
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F1))
            || ctx.input(|i| i.key_pressed(egui::Key::Questionmark))
        {
            self.show_help = !self.show_help;
        }
        if !self.show_help && !self.confirm_quit {
            if ctx.input(|i| i.key_pressed(egui::Key::Num1)) {
                self.tab = Tab::Track;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Num2)) {
                self.tab = Tab::Log;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Num3)) {
                self.tab = Tab::Stats;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Num4)) {
                self.tab = Tab::Projects;
            }
        }
    }

    fn overlays(&mut self, ctx: &egui::Context) {
        if self.confirm_quit {
            egui::Window::new("Quit Task Time Tracker?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("A timer is still running. Quitting will stop it.");
                    ui.horizontal(|ui| {
                        if ui.button("Stop timer & quit").clicked() {
                            self.quit_now(ctx);
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_quit = false;
                        }
                    });
                });
        }
        if self.show_help {
            egui::Window::new("Keyboard shortcuts")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    let rows = [
                        ("1 – 4", "Switch tab"),
                        ("Ctrl+Q", "Quit (asks first while a timer runs)"),
                        ("Ctrl+H", "Hide the window; a running timer keeps counting"),
                        ("?", "Show or hide this help"),
                        ("Esc", "Close this help"),
                    ];
                    egui::Grid::new("shortcut-grid")
                        .num_columns(2)
                        .spacing([16.0, 6.0])
                        .show(ui, |ui| {
                            for (keys, action) in rows {
                                ui.label(egui::RichText::new(keys).strong());
                                ui.label(action);
                                ui.end_row();
                            }
                        });
                });
        }
    }

    pub fn running_task_id(&self) -> Option<u64> {
        self.db
            .entries
            .iter()
            .find(|e| e.is_running())
            .map(|e| e.task_id)
    }

    pub fn running_secs(&self, now: i64) -> Option<i64> {
        self.db
            .entries
            .iter()
            .find(|e| e.is_running())
            .map(|e| e.duration_secs(now))
    }

    /// Start a timer; stops any other running timer first (single active timer).
    pub fn start(&mut self, task_id: u64) {
        let now = now_ts();
        for e in self.db.entries.iter_mut().filter(|e| e.is_running()) {
            e.end = Some(now);
        }
        let id = self.db.alloc_id();
        self.db.entries.push(TimeEntry {
            id,
            task_id,
            start: now,
            end: None,
        });
        self.persist();
    }

    pub fn stop_running(&mut self) {
        let now = now_ts();
        let mut stopped = false;
        for e in self.db.entries.iter_mut().filter(|e| e.is_running()) {
            e.end = Some(now);
            stopped = true;
        }
        if stopped {
            self.persist();
        }
    }

    pub fn add_task(&mut self, name: &str, parent_id: Option<u64>) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let id = self.db.alloc_id();
        self.db.tasks.push(Task {
            id,
            name: name.to_owned(),
            parent_id,
            created_at: now_ts(),
            archived: false,
        });
        self.persist();
    }

    pub fn set_archived(&mut self, id: u64, archived: bool) {
        if let Some(t) = self.db.tasks.iter_mut().find(|t| t.id == id) {
            t.archived = archived;
        }
        if archived {
            // Stop any running timer on it or its subtasks.
            let mut ids = vec![id];
            ids.extend(
                self.db
                    .tasks
                    .iter()
                    .filter(|t| t.parent_id == Some(id))
                    .map(|t| t.id),
            );
            let now = now_ts();
            let mut stopped = false;
            for e in self.db.entries.iter_mut().filter(|e| e.is_running()) {
                if ids.contains(&e.task_id) {
                    e.end = Some(now);
                    stopped = true;
                }
            }
            if stopped {
                self.persist();
            }
        }
        self.persist();
    }

    /// Complete a project/subtask: stops its timer and moves it to archive.
    pub fn complete_task(&mut self, id: u64) {
        self.set_archived(id, true);
    }

    /// Delete a task, its subtasks, and all their entries.
    pub fn delete_task(&mut self, id: u64) {
        let mut ids = vec![id];
        ids.extend(
            self.db
                .tasks
                .iter()
                .filter(|t| t.parent_id == Some(id))
                .map(|t| t.id),
        );
        self.db.tasks.retain(|t| !ids.contains(&t.id));
        self.db.entries.retain(|e| !ids.contains(&e.task_id));
        if self.sub_for == Some(id) {
            self.sub_for = None;
            self.sub_name.clear();
        }
        self.persist();
    }

    /// Rename a task or subtask (empty names are ignored).
    pub fn rename_task(&mut self, id: u64, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if let Some(t) = self.db.tasks.iter_mut().find(|t| t.id == id) {
            t.name = name.to_owned();
        }
        self.persist();
    }

    /// Top-level, non-archived projects (Track tab).
    pub fn active_projects(&self) -> Vec<Task> {
        let mut v: Vec<Task> = self
            .db
            .tasks
            .iter()
            .filter(|t| t.parent_id.is_none() && !t.archived)
            .cloned()
            .collect();
        v.sort_by_key(|t| t.id);
        v
    }

    /// Top-level archived projects (Projects tab).
    pub fn archived_projects(&self) -> Vec<Task> {
        let mut v: Vec<Task> = self
            .db
            .tasks
            .iter()
            .filter(|t| t.parent_id.is_none() && t.archived)
            .cloned()
            .collect();
        v.sort_by_key(|t| t.id);
        v
    }

    /// All top-level projects (Projects tab).
    pub fn all_projects(&self) -> Vec<Task> {
        let mut v: Vec<Task> = self
            .db
            .tasks
            .iter()
            .filter(|t| t.parent_id.is_none())
            .cloned()
            .collect();
        v.sort_by_key(|t| t.id);
        v
    }

    /// Visible subtasks of a project (Track tab hides archived/completed).
    pub fn subtasks(&self, parent: u64) -> Vec<Task> {
        let mut v: Vec<Task> = self
            .db
            .tasks
            .iter()
            .filter(|t| t.parent_id == Some(parent) && !t.archived)
            .cloned()
            .collect();
        v.sort_by_key(|t| t.id);
        v
    }

    /// All subtasks including archived (Projects/Log tabs).
    pub fn all_subtasks(&self, parent: u64) -> Vec<Task> {
        let mut v: Vec<Task> = self
            .db
            .tasks
            .iter()
            .filter(|t| t.parent_id == Some(parent))
            .cloned()
            .collect();
        v.sort_by_key(|t| t.id);
        v
    }

    pub fn task_name(&self, id: u64) -> String {
        self.db
            .tasks
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| "(deleted)".to_owned())
    }

    /// Own entries only, for one day.
    pub fn task_secs_on_day(&self, task_id: u64, day: NaiveDate, now: i64) -> i64 {
        self.db
            .entries
            .iter()
            .filter(|e| e.task_id == task_id && day_of(e.start) == day)
            .map(|e| e.duration_secs(now))
            .sum()
    }

    /// Own + subtasks, for one day.
    pub fn combined_secs_on_day(&self, task_id: u64, day: NaiveDate, now: i64) -> i64 {
        let mut total = self.task_secs_on_day(task_id, day, now);
        for sub in self
            .db
            .tasks
            .iter()
            .filter(|t| t.parent_id == Some(task_id))
        {
            total += self.task_secs_on_day(sub.id, day, now);
        }
        total
    }

    pub fn day_total(&self, day: NaiveDate, now: i64) -> i64 {
        self.db
            .entries
            .iter()
            .filter(|e| day_of(e.start) == day)
            .map(|e| e.duration_secs(now))
            .sum()
    }

    pub fn sessions_on_day(&self, task_id: u64, day: NaiveDate) -> usize {
        self.db
            .entries
            .iter()
            .filter(|e| e.task_id == task_id && day_of(e.start) == day)
            .count()
    }

    /// Monday-start week containing today.
    pub fn week_total(&self, now: i64) -> i64 {
        let dow = today().weekday().num_days_from_monday() as u64;
        let start = today()
            .checked_sub_days(Days::new(dow))
            .unwrap_or_else(today);
        (0..7)
            .filter_map(|i| start.checked_add_days(Days::new(i)))
            .map(|d| self.day_total(d, now))
            .sum()
    }

    /// Consecutive days with tracked time (today, or yesterday if today is empty).
    pub fn streak(&self, now: i64) -> u32 {
        let mut day = today();
        if self.day_total(day, now) == 0 {
            match day.pred_opt() {
                Some(d) => day = d,
                None => return 0,
            }
        }
        let mut n = 0;
        loop {
            if self.day_total(day, now) == 0 {
                break;
            }
            n += 1;
            match day.pred_opt() {
                Some(d) => day = d,
                None => break,
            }
        }
        n
    }

    /// Average per active day for a project (own + subtasks).
    pub fn combined_avg_per_day(&self, task_id: u64, now: i64) -> i64 {
        let mut ids = vec![task_id];
        ids.extend(
            self.db
                .tasks
                .iter()
                .filter(|t| t.parent_id == Some(task_id))
                .map(|t| t.id),
        );
        let mut days = BTreeSet::new();
        let mut total = 0;
        for e in self.db.entries.iter().filter(|e| ids.contains(&e.task_id)) {
            days.insert(day_of(e.start));
            total += e.duration_secs(now);
        }
        if days.is_empty() {
            0
        } else {
            total / days.len() as i64
        }
    }
}

impl eframe::App for TrackerApp {
    /// Runs before every frame, and also while the window is hidden whenever
    /// something asks for a repaint (IPC command, theme change, tray tick).
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "linux")]
        {
            if let Some(rx) = &self.theme_rx {
                let mut latest = None;
                while let Ok(p) = rx.try_recv() {
                    latest = Some(p);
                }
                if let Some(p) = latest {
                    self.palette = p;
                    theme::apply(ctx, &self.palette);
                }
            }
            let mut commands = Vec::new();
            if let Some(rx) = &self.ipc_rx {
                while let Ok(c) = rx.try_recv() {
                    commands.push(c);
                }
            }
            for command in commands {
                match command {
                    ipc::Command::Show => self.set_window_visible(ctx, true),
                    ipc::Command::Stop => self.stop_running(),
                    ipc::Command::Quit => {
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }

        #[cfg(windows)]
        self.poll_tray(ctx);

        // The X button hides the window (to the tray or the bar) so a running
        // timer keeps counting; quit through the explicit actions instead.
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.set_window_visible(ctx, false);
        }

        if !self.window_hidden {
            self.handle_shortcuts(ctx);
        }

        // Keep the live counter ticking while visible, and keep processing
        // tray events on Windows (where they are polled, not socket-driven).
        if cfg!(windows) {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        } else if !self.window_hidden {
            let ms = if self.running_task_id().is_some() {
                250
            } else {
                1000
            };
            ctx.request_repaint_after(std::time::Duration::from_millis(ms));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // One shared inset and control height keep the top nav, each tab's
        // content and the bottom status bar aligned on the same grid.
        let palette = self.palette.clone();
        let panel_fill = palette.panel;

        // Top nav: Track | Log | Stats | Projects
        egui::Panel::top("tabs")
            .frame(
                egui::Frame::NONE
                    .fill(panel_fill)
                    .inner_margin(egui::Margin {
                        left: CONTENT_MARGIN_X,
                        right: CONTENT_MARGIN_X,
                        top: 8,
                        bottom: 8,
                    }),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (tab, label) in [
                        (Tab::Track, "Track"),
                        (Tab::Log, "Log"),
                        (Tab::Stats, "Stats"),
                        (Tab::Projects, "Projects"),
                    ] {
                        if selectable_button(ui, label, self.tab == tab, 0.0).clicked() {
                            self.tab = tab;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, "?", "Keyboard shortcuts", 32.0) {
                            self.show_help = !self.show_help;
                        }
                    });
                });
            });

        // Bottom status bar: Today · This week · streak | window actions
        egui::Panel::bottom("status")
            .frame(
                egui::Frame::NONE
                    .fill(panel_fill)
                    .inner_margin(egui::Margin {
                        left: CONTENT_MARGIN_X,
                        right: CONTENT_MARGIN_X,
                        top: 6,
                        bottom: 6,
                    }),
            )
            .show(ui, |ui| {
                let now = now_ts();
                let streak = self.streak(now);
                let streak_text = if streak == 1 {
                    "1 day in a row".to_owned()
                } else {
                    format!("{streak} days in a row")
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.label(
                        egui::RichText::new(format!(
                            "Today {}",
                            format_hm(self.day_total(today(), now))
                        ))
                        .size(palette.small())
                        .color(palette.dim),
                    );
                    ui.label(
                        egui::RichText::new("·")
                            .size(palette.small())
                            .color(palette.faint),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "This week {}",
                            format_hm(self.week_total(now))
                        ))
                        .size(palette.small())
                        .color(palette.dim),
                    );
                    ui.label(
                        egui::RichText::new("·")
                            .size(palette.small())
                            .color(palette.faint),
                    );
                    ui.label(
                        egui::RichText::new(streak_text)
                            .size(palette.small())
                            .color(palette.dim),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if button(ui, "Quit", 0.0)
                            .on_hover_text("Quit (Ctrl+Q)")
                            .clicked()
                        {
                            self.request_quit(ui.ctx());
                        }
                        if button(ui, "Hide", 0.0)
                            .on_hover_text(
                                "Hide the window; a running timer keeps counting (Ctrl+H)",
                            )
                            .clicked()
                        {
                            self.set_window_visible(ui.ctx(), false);
                        }
                    });
                });
            });

        // Floating always-on-top mini timer (Windows only).
        #[cfg(windows)]
        {
            let ctx = ui.ctx().clone();
            ui_mini::show(self, &ctx);
        }

        let tab = self.tab;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(panel_fill)
                    .inner_margin(egui::Margin {
                        left: CONTENT_MARGIN_X,
                        right: CONTENT_MARGIN_X,
                        top: 12,
                        bottom: 12,
                    }),
            )
            .show(ui, |ui| match tab {
                Tab::Track => ui_today::show(self, ui),
                Tab::Log => ui_history::show(self, ui),
                Tab::Stats => ui_graph::show(self, ui),
                Tab::Projects => ui_projects::show(self, ui),
            });

        let ctx = ui.ctx().clone();
        self.overlays(&ctx);
    }

    /// Closing the app stops a running timer so it can't inflate overnight.
    fn on_exit(&mut self) {
        let now = now_ts();
        for e in self.db.entries.iter_mut().filter(|e| e.is_running()) {
            e.end = Some(now);
        }
        self.persist();
        #[cfg(target_os = "linux")]
        ipc::cleanup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, TimeZone};

    fn test_app(tag: &str) -> (TrackerApp, PathBuf) {
        let dir = std::env::temp_dir().join(format!("ttt-app-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let data_path = dir.join("data/tasks_data.json");
        let app = TrackerApp {
            db: Db::load(&data_path),
            data_path,
            tab: Tab::Track,
            sub_for: None,
            sub_name: String::new(),
            history_date: today(),
            graph_days: 7,
            new_project: String::new(),
            rename_id: None,
            rename_text: String::new(),
            palette: Palette::fallback(),
            window_hidden: false,
            allow_close: false,
            confirm_quit: false,
            show_help: false,
            #[cfg(windows)]
            mini_visible: false,
            #[cfg(windows)]
            tray: None,
            #[cfg(windows)]
            tray_was_running: false,
            #[cfg(target_os = "linux")]
            ipc_rx: None,
            #[cfg(target_os = "linux")]
            theme_rx: None,
            #[cfg(target_os = "linux")]
            state_path: dir.join("state/state.json"),
        };
        (app, dir)
    }

    #[cfg(target_os = "linux")]
    fn bar_state(app: &TrackerApp) -> state::BarState {
        let text = std::fs::read_to_string(&app.state_path).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn add_rename_reload() {
        let (mut app, dir) = test_app("crud");
        app.add_task("  Alpha  ", None);
        let pid = app.db.tasks[0].id;
        app.add_task("Sub", Some(pid));
        app.rename_task(pid, "Beta");
        assert_eq!(app.task_name(pid), "Beta");
        assert_eq!(app.subtasks(pid).len(), 1);
        // Empty names are ignored.
        app.rename_task(pid, "   ");
        app.add_task("   ", None);
        assert_eq!(app.task_name(pid), "Beta");
        assert_eq!(app.db.tasks.len(), 2);
        let reloaded = Db::load(&app.data_path);
        assert_eq!(reloaded.tasks.len(), 2);
        assert_eq!(reloaded.tasks[0].name, "Beta");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn one_timer_at_a_time_and_bar_state() {
        let (mut app, dir) = test_app("timer");
        app.add_task("A", None);
        app.add_task("B", None);
        let a = app.db.tasks[0].id;
        let b = app.db.tasks[1].id;

        app.start(a);
        assert_eq!(app.running_task_id(), Some(a));
        let st = bar_state(&app);
        assert!(st.running);
        assert_eq!(st.task.as_deref(), Some("A"));
        assert!(st.started_at.is_some());

        // Starting another project stops the first one.
        app.start(b);
        assert_eq!(app.running_task_id(), Some(b));
        assert_eq!(app.db.entries.iter().filter(|e| e.is_running()).count(), 1);
        assert_eq!(bar_state(&app).task.as_deref(), Some("B"));

        app.stop_running();
        assert_eq!(app.running_task_id(), None);
        let st = bar_state(&app);
        assert!(!st.running);
        assert!(st.task.is_none());

        // Renaming the running task updates the bar label.
        app.start(a);
        app.rename_task(a, "Alpha renamed");
        assert_eq!(bar_state(&app).task.as_deref(), Some("Alpha renamed"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn archive_stops_timer_and_hides_from_track() {
        let (mut app, dir) = test_app("archive");
        app.add_task("P", None);
        let pid = app.db.tasks[0].id;
        app.add_task("S", Some(pid));
        let sid = app.db.tasks[1].id;
        app.start(sid);
        app.set_archived(pid, true);
        assert_eq!(app.running_task_id(), None);
        assert!(app.active_projects().is_empty());
        assert_eq!(app.archived_projects().len(), 1);
        assert_eq!(app.all_subtasks(pid).len(), 1);
        app.set_archived(pid, false);
        assert_eq!(app.active_projects().len(), 1);
        assert_eq!(app.subtasks(pid).len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn delete_removes_subtasks_entries_and_bar_state() {
        let (mut app, dir) = test_app("delete");
        app.add_task("P", None);
        let pid = app.db.tasks[0].id;
        app.add_task("S", Some(pid));
        let sid = app.db.tasks[1].id;
        app.start(sid);
        app.start(pid);
        app.delete_task(pid);
        assert!(app.db.tasks.is_empty());
        assert!(app.db.entries.is_empty());
        assert!(!bar_state(&app).running);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn totals_averages_streak_and_week() {
        let (mut app, dir) = test_app("totals");
        let day = today();
        let day1 = day.pred_opt().unwrap();
        let noon = |d: NaiveDate| {
            Local
                .from_local_datetime(&d.and_hms_opt(12, 0, 0).unwrap())
                .earliest()
                .unwrap()
                .timestamp()
        };
        let (t0, y0) = (noon(day), noon(day1));

        app.add_task("P", None);
        let pid = app.db.tasks[0].id;
        app.add_task("S", Some(pid));
        let sid = app.db.tasks[1].id;
        app.add_task("Q", None);
        let qid = app.db.tasks[2].id;

        let mut id = 0;
        let mut entry = |task_id: u64, start: i64, secs: i64| {
            id += 1;
            app.db.entries.push(TimeEntry {
                id,
                task_id,
                start,
                end: Some(start + secs),
            });
        };
        entry(pid, t0, 3600);
        entry(sid, t0 + 10, 1800);
        entry(qid, t0 + 20, 7200);
        entry(pid, y0, 7200);

        let now = t0 + 90_000;
        assert_eq!(app.task_secs_on_day(pid, day, now), 3600);
        assert_eq!(app.combined_secs_on_day(pid, day, now), 5400);
        assert_eq!(app.day_total(day, now), 12_600);
        assert_eq!(app.day_total(day1, now), 7200);
        assert_eq!(app.sessions_on_day(pid, day), 1);
        assert_eq!(app.combined_avg_per_day(pid, now), 6300);
        assert_eq!(app.streak(now), 2);

        let yesterday_in_week = day.weekday().num_days_from_monday() > 0;
        let expected_week = 12_600 + if yesterday_in_week { 7200 } else { 0 };
        assert_eq!(app.week_total(now), expected_week);

        // Running entries count live time.
        let start = t0 + 100;
        app.db.entries.push(TimeEntry {
            id: 99,
            task_id: qid,
            start,
            end: None,
        });
        assert_eq!(app.day_total(day, start + 30), 12_600 + 30);
        let _ = std::fs::remove_dir_all(dir);
    }
}
