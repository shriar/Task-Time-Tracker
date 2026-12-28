use std::collections::BTreeSet;
use std::path::PathBuf;

use chrono::NaiveDate;
use eframe::egui::{self, RichText};

use crate::model::*;
use crate::pomodoro::{DEFAULT_MINS, MAX_MINS, MIN_MINS, Pomodoro, PomodoroEvent};
use crate::store::*;
use crate::theme::{self, Palette};
#[cfg(windows)]
use crate::tray::{self, AppTray, MENU_QUIT, MENU_SHOW};
#[cfg(windows)]
use crate::ui_mini;
#[cfg(target_os = "linux")]
use crate::{ipc, state};
use crate::{ui_graph, ui_history, ui_today};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Track,
    Log,
    Stats,
}

use crate::ui_kit::{
    self, CONTENT_MARGIN_X, CONTROL_HEIGHT, Kind, button, chip_step_button, danger_confirm_button,
    icon_action, nav_button, primary_button, soft_button,
};

/// Time added or removed by one click on the live timer's `−` / `+` buttons.
const ADJUST_STEP_SECS: i64 = 5 * 60;

/// Inline modal editor for adding or editing one time-log entry.
pub struct EntryEditor {
    pub entry_id: Option<u64>,
    pub task_id: Option<u64>,
    pub start_date: String,
    pub start_time: String,
    pub end_date: String,
    pub end_time: String,
    pub running: bool,
    pub paused: bool,
    pub error: Option<String>,
    /// False on the frame the dialog opens, so the Enter that opened it
    /// doesn't submit the defaults straight away.
    pub armed: bool,
}

/// Small modal asking how many minutes the next pomodoro should run.
pub struct PomodoroPrompt {
    pub task_id: u64,
    pub minutes: String,
    pub error: Option<String>,
    /// False on the frame the dialog opens, so the Enter that activated the
    /// stopwatch button doesn't submit the default straight away.
    pub armed: bool,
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
    pub log_editor: Option<EntryEditor>,
    pub entry_delete: Option<u64>,
    /// Task waiting for the "Delete project?" confirmation dialog.
    pub task_delete: Option<u64>,
    /// Inline "new project" form open on Track.
    pub adding_project: bool,
    /// Collapsible archived projects section on Track.
    pub archived_open: bool,
    /// Top-level project ids excluded from the Stats tab.
    pub stats_hidden: BTreeSet<u64>,
    /// Whether the Stats project filter panel is expanded.
    pub stats_filter_open: bool,
    /// One-shot focus requests for inline editor fields.
    pub focus_project: bool,
    pub focus_rename: bool,
    pub focus_sub: bool,
    /// Running pomodoro focus block or its break, if any.
    pub pomodoro: Option<Pomodoro>,
    /// True after a pomodoro's time is crossed while tracking continues.
    pub pomodoro_overrun: bool,
    pub pomodoro_prompt: Option<PomodoroPrompt>,
    /// Minutes the user chose last time; the prompt starts pre-filled with it.
    pub last_pomodoro_mins: u32,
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
    #[cfg(windows)]
    pub tray_was_paused: bool,
    #[cfg(target_os = "linux")]
    pub ipc_rx: Option<std::sync::mpsc::Receiver<ipc::Command>>,
    #[cfg(target_os = "linux")]
    pub theme_rx: Option<std::sync::mpsc::Receiver<Palette>>,
    /// Lock, suspend, and shutdown events from the session watcher.
    #[cfg(target_os = "linux")]
    pub power_rx: Option<std::sync::mpsc::Receiver<crate::power::PowerEvent>>,
    #[cfg(target_os = "linux")]
    pub state_path: PathBuf,
    /// When the current timer-less stretch started; `None` while a timer is
    /// active. Drives the bar's record-time reminder.
    #[cfg(target_os = "linux")]
    pub idle_since: Option<i64>,
    /// Last remembered floating window size, the latest floating/size
    /// observation, and when Hyprland was last asked about it.
    #[cfg(target_os = "linux")]
    pub window_size_saved: Option<(i64, i64)>,
    #[cfg(target_os = "linux")]
    pub window_obs: Option<(bool, i64, i64)>,
    #[cfg(target_os = "linux")]
    pub window_size_checked: Option<std::time::Instant>,
}

impl TrackerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let palette = theme::load();
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, &palette);

        let data_path = data_path();
        let stats_hidden = crate::store::load_stats_hidden(&stats_hidden_path(&data_path));
        let mut db = Db::load(&data_path);
        // If the app was killed while a timer ran (or was paused), stop it
        // now so it can't silently linger or inflate. Normal quit already
        // stops active timers (on_exit).
        let now = now_ts();
        let mut dirty = false;
        for e in db.entries.iter_mut().filter(|e| e.is_active()) {
            dirty |= e.stop_at(now);
        }
        if dirty {
            db.save(&data_path);
        }

        #[cfg(target_os = "linux")]
        let (power_tx, power_rx) = std::sync::mpsc::channel();
        #[cfg(target_os = "linux")]
        crate::power::watch(cc.egui_ctx.clone(), power_tx);

        // Screenshot/testing hook: TASK_TRACKER_TAB=track|log|stats
        let tab = std::env::var("TASK_TRACKER_TAB")
            .ok()
            .map(|s| match s.to_lowercase().as_str() {
                "log" => Tab::Log,
                "stats" => Tab::Stats,
                _ => Tab::Track,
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
            log_editor: None,
            entry_delete: None,
            task_delete: None,
            adding_project: false,
            archived_open: false,
            stats_hidden,
            stats_filter_open: false,
            focus_project: false,
            focus_rename: false,
            focus_sub: false,
            pomodoro: None,
            pomodoro_overrun: false,
            pomodoro_prompt: None,
            last_pomodoro_mins: DEFAULT_MINS,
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
            #[cfg(windows)]
            tray_was_paused: false,
            #[cfg(target_os = "linux")]
            ipc_rx: ipc::serve(cc.egui_ctx.clone()),
            #[cfg(target_os = "linux")]
            theme_rx: theme::watch(cc.egui_ctx.clone()),
            #[cfg(target_os = "linux")]
            power_rx: Some(power_rx),
            #[cfg(target_os = "linux")]
            state_path: state::state_path(),
            #[cfg(target_os = "linux")]
            idle_since: None,
            #[cfg(target_os = "linux")]
            window_size_saved: crate::store::load_window_size()
                .map(|(w, h)| (i64::from(w), i64::from(h))),
            #[cfg(target_os = "linux")]
            window_obs: None,
            #[cfg(target_os = "linux")]
            window_size_checked: None,
        };
        #[cfg(target_os = "linux")]
        let mut app = app;
        // When the bar reminder starts the app (no instance was running), it
        // passes the action through this variable.
        #[cfg(target_os = "linux")]
        if let Ok(spec) = std::env::var("TASK_TIME_TRACKER_AUTOSTART") {
            if let Some(rest) = spec.strip_prefix("pomodoro:") {
                let mut parts = rest.split(':');
                let id = parts.next().and_then(|s| s.parse::<u64>().ok());
                let mins = parts.next().and_then(|s| s.parse::<u32>().ok());
                if let (Some(id), Some(mins)) = (id, mins)
                    && (MIN_MINS..=MAX_MINS).contains(&mins)
                    && app.db.tasks.iter().any(|t| t.id == id && !t.archived)
                {
                    app.start_pomodoro(id, i64::from(mins) * 60);
                }
            } else if let Some(id) = spec
                .strip_prefix("start:")
                .and_then(|s| s.parse::<u64>().ok())
            {
                if app.db.tasks.iter().any(|t| t.id == id && !t.archived) {
                    app.start(id);
                }
            } else if spec == "log" {
                app.tab = Tab::Log;
                app.history_date = today();
                app.open_add_entry(today());
            }
        }
        #[cfg(target_os = "linux")]
        app.sync_bar_state();
        app
    }

    pub fn has_modal(&self) -> bool {
        self.confirm_quit
            || self.show_help
            || self.log_editor.is_some()
            || self.entry_delete.is_some()
            || self.task_delete.is_some()
            || self.pomodoro_prompt.is_some()
    }

    fn persist(&mut self) {
        self.db.save(&self.data_path);
        #[cfg(target_os = "linux")]
        self.sync_bar_state();
    }

    /// Keep the floating window at the size the user chose: remember resizes,
    /// restore the saved size when it opens or floats again, and leave a tiled
    /// window's size to the compositor.
    #[cfg(target_os = "linux")]
    fn sync_floating_window_size(&mut self) {
        if self.window_hidden {
            return;
        }
        let now = std::time::Instant::now();
        if let Some(last) = self.window_size_checked
            && now.duration_since(last) < std::time::Duration::from_millis(600)
        {
            return;
        }
        self.window_size_checked = Some(now);
        let Some(state) = crate::hypr::window_state() else {
            return;
        };
        if state.width <= 0 || state.height <= 0 {
            return;
        }
        let size = (state.width, state.height);
        let prev = self
            .window_obs
            .replace((state.floating, state.width, state.height));
        match window_size_action(self.window_size_saved, prev, state.floating, size) {
            WindowSizeAction::None => {}
            WindowSizeAction::Remember(w, h) => {
                self.window_size_saved = Some((w, h));
                crate::store::save_window_size(w as u32, h as u32);
            }
            WindowSizeAction::Enforce(w, h) => {
                crate::hypr::set_floating_size(w, h);
            }
        }
    }

    /// Publish the bar state: the active timer, or an idle state carrying the
    /// projects the widget can offer once the idle stretch gets long.
    #[cfg(target_os = "linux")]
    fn sync_bar_state(&mut self) {
        let now = now_ts();
        let active = self.db.entries.iter().find(|e| e.is_active()).cloned();
        let pomodoro = self.bar_pomodoro(now);
        let state = match active {
            Some(entry) => {
                self.idle_since = None;
                let name = self.task_name(entry.task_id);
                let base = if entry.is_paused() {
                    state::BarState::paused(name, entry.task_id, entry.duration_secs(now))
                } else {
                    state::BarState::running_with_elapsed(
                        name,
                        entry.task_id,
                        now,
                        entry.duration_secs(now),
                    )
                };
                base.with_pomodoro(pomodoro)
            }
            None => {
                let since = *self.idle_since.get_or_insert(now);
                state::BarState::idle_with_projects(since, self.bar_projects())
                    .with_recent(self.bar_recent())
            }
        }
        .with_pomodoro_overrun(self.pomodoro_overrun);
        if let Err(err) = state::write_state_to(&self.state_path, &state) {
            eprintln!("task-time-tracker: could not write bar state: {err}");
        }
    }

    /// The current pomodoro in the shape the bar widget renders.
    #[cfg(target_os = "linux")]
    fn bar_pomodoro(&self, now: i64) -> Option<state::BarPomodoro> {
        let p = self.pomodoro?;
        Some(state::BarPomodoro {
            task: self.task_name(p.task_id),
            task_id: p.task_id,
            ends_at: if p.is_paused() { None } else { Some(p.ends_at) },
            remaining_secs: p.remaining(now),
            total_secs: p.total_secs,
            paused: p.is_paused(),
        })
    }

    /// Active projects and their subtasks, in Track order, with palette colors.
    #[cfg(target_os = "linux")]
    fn bar_projects(&self) -> Vec<state::BarProject> {
        let mut out = Vec::new();
        for task in self.active_projects() {
            if out.len() >= 24 {
                break;
            }
            out.push(self.bar_project(task.id, &task.name, false));
            for subtask in self.subtasks(task.id) {
                if out.len() >= 24 {
                    break;
                }
                out.push(self.bar_project(subtask.id, &subtask.name, true));
            }
        }
        out
    }

    /// One bar row with the task's palette colour.
    #[cfg(target_os = "linux")]
    fn bar_project(&self, id: u64, name: &str, sub: bool) -> state::BarProject {
        let c = self.palette.task_color(id);
        state::BarProject {
            id,
            name: name.to_owned(),
            sub,
            color: Some(format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())),
        }
    }

    /// Active projects and subtasks sorted by when they were last tracked
    /// (most recent first); never-tracked ones follow in Track order.
    #[cfg(target_os = "linux")]
    fn bar_recent(&self) -> Vec<state::BarProject> {
        let last_used = |id: u64| {
            self.db
                .entries
                .iter()
                .filter(|e| e.task_id == id)
                .map(|e| e.end.unwrap_or(e.start).max(e.start))
                .max()
                .unwrap_or(0)
        };
        let mut rows: Vec<(i64, state::BarProject)> = Vec::new();
        for task in self.active_projects() {
            if rows.len() >= 24 {
                break;
            }
            rows.push((
                last_used(task.id),
                self.bar_project(task.id, &task.name, false),
            ));
            for subtask in self.subtasks(task.id) {
                if rows.len() >= 24 {
                    break;
                }
                rows.push((
                    last_used(subtask.id),
                    self.bar_project(subtask.id, &subtask.name, true),
                ));
            }
        }
        // Stable sort: ties keep their Track order.
        rows.sort_by_key(|(last, _)| std::cmp::Reverse(*last));
        rows.into_iter().map(|(_, row)| row).collect()
    }

    fn set_window_visible(&mut self, ctx: &egui::Context, visible: bool) {
        self.window_hidden = !visible;
        // On Omarchy, park the window on a private Hyprland special workspace
        // while hidden so it can be restored later (Wayland cannot unminimize).
        #[cfg(target_os = "linux")]
        if visible {
            crate::hypr::show_window();
            // Re-check the floating size once it is back on screen.
            self.window_obs = None;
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
        // Tray icon/tooltip follows running / paused / idle.
        let active_id = self.active_task_id();
        let paused = active_id.is_some() && self.paused_task_id() == active_id;
        let running = active_id.is_some();
        if running != self.tray_was_running || paused != self.tray_was_paused {
            self.tray_was_running = running;
            self.tray_was_paused = paused;
            if let Some(t) = &self.tray {
                let now = now_ts();
                let tip = match active_id {
                    Some(id) => format!(
                        "Task Time Tracker — {} {} ({})",
                        self.task_name(id),
                        format_hms(self.active_secs(now).unwrap_or(0)),
                        if paused { "paused" } else { "running" }
                    ),
                    None => "Task Time Tracker".to_owned(),
                };
                t.set_state(running, paused, &tip);
            }
        }
    }

    fn request_quit(&mut self, ctx: &egui::Context) {
        if self.active_task_id().is_some() {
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
            if self.log_editor.is_some() {
                self.log_editor = None;
            } else if self.entry_delete.is_some() {
                self.entry_delete = None;
            } else if self.task_delete.is_some() {
                self.task_delete = None;
            } else if self.pomodoro_prompt.is_some() {
                self.pomodoro_prompt = None;
            } else if self.confirm_quit {
                self.confirm_quit = false;
            } else if self.show_help {
                self.show_help = false;
            } else if self.rename_id.is_some() {
                self.rename_id = None;
                self.focus_rename = false;
            } else if self.sub_for.is_some() {
                self.sub_for = None;
                self.sub_name.clear();
                self.focus_sub = false;
            } else if self.adding_project {
                self.adding_project = false;
                self.new_project.clear();
                self.focus_project = false;
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Q)) {
            self.request_quit(ctx);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::H)) {
            self.set_window_visible(ctx, false);
        }
        // Bare keys must not fire while the user is typing in a text field
        // or a modal dialog is open.
        if ctx.egui_wants_keyboard_input()
            || self.log_editor.is_some()
            || self.entry_delete.is_some()
            || self.task_delete.is_some()
            || self.pomodoro_prompt.is_some()
        {
            return;
        }
        if (ctx.input(|i| i.key_pressed(egui::Key::F1))
            || ctx.input(|i| i.key_pressed(egui::Key::Questionmark)))
            && !self.confirm_quit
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
        }
    }

    fn overlays(&mut self, ctx: &egui::Context) {
        let p = self.palette.clone();
        if self.confirm_quit {
            app_modal(ctx, &p, "quit-dialog", |ui| {
                ui.set_width(360.0);
                ui.label(
                    egui::RichText::new("Quit while timing?")
                        .size(18.0 * p.text_scale)
                        .strong(),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(if self.paused_task_id().is_some() {
                        "A paused timer is still active. Quitting stops it and saves the time so far."
                    } else {
                        "A timer is still running. Quitting stops it and saves the time so far."
                    })
                    .size(p.small())
                    .color(p.dim),
                );
                ui.add_space(14.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(ui, &p, "Stop timer & quit", 0.0).clicked() {
                        self.quit_now(ctx);
                    }
                    if button(ui, &p, "Cancel", 0.0).clicked() {
                        self.confirm_quit = false;
                    }
                });
            });
        }
        if self.show_help {
            let resp = app_modal(ctx, &p, "help-dialog", |ui| {
                ui.set_width(420.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Shortcuts")
                            .size(18.0 * p.text_scale)
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new("Esc to close")
                                .size(p.small())
                                .color(p.faint),
                        );
                    });
                });
                ui.add_space(10.0);
                ui_kit::divider(ui, &p);
                ui.add_space(10.0);
                let rows = [
                    ("1 – 3", "Switch tab"),
                    ("Right-click", "Rename, archive or delete"),
                    ("Ctrl+Q", "Quit (asks if a timer is running)"),
                    ("Ctrl+H", "Hide window (timer keeps running)"),
                    ("?", "Toggle this help"),
                    ("Esc", "Close this dialog"),
                ];
                egui::Grid::new("shortcut-grid")
                    .num_columns(2)
                    .spacing([14.0, 9.0])
                    .show(ui, |ui| {
                        for (keys, action) in rows {
                            ui_kit::tag(ui, &p, keys, p.accent, p.soft_accent());
                            ui.label(action);
                            ui.end_row();
                        }
                    });
            });
            if resp.backdrop_response.clicked() {
                self.show_help = false;
            }
        }
        if self.log_editor.is_some() {
            self.entry_editor_overlay(ctx);
        }
        if self.entry_delete.is_some() {
            self.entry_delete_overlay(ctx);
        }
        if self.task_delete.is_some() {
            self.task_delete_overlay(ctx);
        }
        if self.pomodoro_prompt.is_some() {
            self.pomodoro_prompt_overlay(ctx);
        }
    }

    /// Small modal asking how long the pomodoro should run before starting it.
    fn pomodoro_prompt_overlay(&mut self, ctx: &egui::Context) {
        let p = self.palette.clone();
        let Some(mut prompt) = self.pomodoro_prompt.take() else {
            return;
        };
        let task_name = self.task_name(prompt.task_id);
        let mut start = false;
        let mut cancel = false;
        app_modal(ctx, &p, "pomodoro-prompt-dialog", |ui| {
            ui.set_width(410.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Start pomodoro")
                        .size(18.0 * p.text_scale)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("Esc to close").size(p.small()).color(p.faint));
                });
            });
            ui.add_space(10.0);
            ui_kit::divider(ui, &p);
            ui.add_space(10.0);

            if let Some(err) = &prompt.error {
                egui::Frame::new()
                    .fill(p.soft_red())
                    .stroke(egui::Stroke::new(1.0, p.mix(p.card(), p.red, 0.45)))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin {
                        left: 10,
                        right: 10,
                        top: 6,
                        bottom: 6,
                    })
                    .show(ui, |ui| {
                        ui.label(RichText::new(err).size(p.small()).color(p.red));
                    });
                ui.add_space(8.0);
            }

            ui.label(RichText::new("Project").size(p.small()).color(p.dim));
            ui.add_space(2.0);
            ui.label(RichText::new(&task_name).strong());
            ui.add_space(10.0);

            ui.label(
                RichText::new("Pomodoro length")
                    .size(p.small())
                    .color(p.dim),
            );
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let field = ui.add_sized(
                    [58.0, CONTROL_HEIGHT],
                    egui::TextEdit::singleline(&mut prompt.minutes).hint_text("25"),
                );
                // Focus the length on open so a custom value can be
                // typed straight away.
                if !prompt.armed {
                    field.request_focus();
                }
                if field.changed() {
                    // Minutes only: keep this a plain number field.
                    prompt.minutes = prompt
                        .minutes
                        .chars()
                        .filter(|c| c.is_ascii_digit())
                        .take(3)
                        .collect();
                    prompt.error = None;
                }
                ui.label(RichText::new("minutes").size(p.small()).color(p.dim));
                ui.add_space(6.0);
                for preset in [15u32, 25, 45, 60] {
                    let label = preset.to_string();
                    let selected = prompt.minutes.trim() == label;
                    let clicked = if selected {
                        soft_button(ui, &p, &label, 0.0, CONTROL_HEIGHT).clicked()
                    } else {
                        button(ui, &p, &label, 0.0).clicked()
                    };
                    if clicked {
                        prompt.minutes = label;
                        prompt.error = None;
                    }
                }
            });
            ui.add_space(8.0);
            let preview = prompt
                .minutes
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|m| (MIN_MINS..=MAX_MINS).contains(m));
            match preview {
                Some(mins) => {
                    ui.label(
                        RichText::new(format!(
                            "{} countdown. A notification pops up when it's done; tracking continues.",
                            format_mmss(i64::from(mins) * 60)
                        ))
                        .size(p.small())
                        .color(p.dim),
                    );
                }
                None => {
                    ui.label(
                        RichText::new(format!("Choose {MIN_MINS}–{MAX_MINS} minutes."))
                            .size(p.small())
                            .color(p.dim),
                    );
                }
            }
            let enter = prompt.armed && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if enter {
                start = true;
            }

            ui.add_space(14.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if primary_button(ui, &p, "Start pomodoro", 0.0).clicked() {
                    start = true;
                }
                if button(ui, &p, "Cancel", 0.0).clicked() {
                    cancel = true;
                }
            });
        });
        if start {
            prompt.armed = true;
            self.pomodoro_prompt = Some(prompt);
            // On invalid minutes this leaves the prompt open with an error.
            self.submit_pomodoro_prompt();
        } else if !cancel {
            prompt.armed = true;
            self.pomodoro_prompt = Some(prompt);
        }
    }

    fn entry_editor_overlay(&mut self, ctx: &egui::Context) {
        let p = self.palette.clone();
        let Some(mut editor) = self.log_editor.take() else {
            return;
        };
        let tasks = self.picker_tasks();
        let now = now_ts();
        let editing = editor.entry_id.is_some();
        let mut close = false;
        app_modal(ctx, &p, "entry-editor-dialog", |ui| {
            ui.set_width(430.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if editing {
                        "Edit log entry"
                    } else {
                        "Add log entry"
                    })
                    .size(18.0 * p.text_scale)
                    .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("Esc to close").size(p.small()).color(p.faint));
                });
            });
            ui.add_space(10.0);
            ui_kit::divider(ui, &p);
            ui.add_space(10.0);

            if let Some(err) = &editor.error {
                egui::Frame::new()
                    .fill(p.soft_red())
                    .stroke(egui::Stroke::new(1.0, p.mix(p.card(), p.red, 0.45)))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin {
                        left: 10,
                        right: 10,
                        top: 6,
                        bottom: 6,
                    })
                    .show(ui, |ui| {
                        ui.label(RichText::new(err).size(p.small()).color(p.red));
                    });
                ui.add_space(8.0);
            }

            ui.label(RichText::new("Project").size(p.small()).color(p.dim));
            ui.add_space(3.0);
            let selected_task = editor
                .task_id
                .and_then(|id| {
                    tasks
                        .iter()
                        .find(|(tid, _)| *tid == id)
                        .map(|(_, label)| label.clone())
                })
                .unwrap_or_else(|| "Choose a project".to_owned());
            egui::ComboBox::from_id_salt("entry-task-combo")
                .width(ui.available_width())
                .selected_text(selected_task)
                .show_ui(ui, |ui| {
                    for (id, label) in &tasks {
                        ui.selectable_value(&mut editor.task_id, Some(*id), label);
                    }
                });
            ui.add_space(10.0);

            ui.label(RichText::new("Start").size(p.small()).color(p.dim));
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_sized(
                    [132.0, CONTROL_HEIGHT],
                    egui::TextEdit::singleline(&mut editor.start_date).hint_text("YYYY-MM-DD"),
                );
                ui.add_sized(
                    [78.0, CONTROL_HEIGHT],
                    egui::TextEdit::singleline(&mut editor.start_time).hint_text("HH:MM"),
                );
            });
            ui.add_space(10.0);

            if editor.running {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(RichText::new("End").size(p.small()).color(p.dim));
                    if editor.paused {
                        ui_kit::muted_tag(ui, &p, "paused");
                    } else {
                        ui_kit::accent_tag(ui, &p, "running");
                    }
                });
                ui.add_space(3.0);
                ui.label(
                    RichText::new(if editor.paused {
                        "The timer is paused. Its end is set when you stop it."
                    } else {
                        "The timer is still running. Its end is set when you stop it."
                    })
                    .size(p.small())
                    .color(p.dim),
                );
            } else {
                ui.label(RichText::new("End").size(p.small()).color(p.dim));
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.add_sized(
                        [132.0, CONTROL_HEIGHT],
                        egui::TextEdit::singleline(&mut editor.end_date).hint_text("YYYY-MM-DD"),
                    );
                    ui.add_sized(
                        [78.0, CONTROL_HEIGHT],
                        egui::TextEdit::singleline(&mut editor.end_time).hint_text("HH:MM"),
                    );
                });
            }

            // Live duration preview once both timestamps parse.
            let active_ref = if editor.paused {
                editor
                    .entry_id
                    .and_then(|id| {
                        self.db
                            .entries
                            .iter()
                            .find(|e| e.id == id)
                            .and_then(|e| e.paused_at)
                    })
                    .unwrap_or(now)
            } else {
                now
            };
            if let Some(start) = parse_local_datetime(&editor.start_date, &editor.start_time) {
                let end = if editor.running {
                    Some(active_ref)
                } else {
                    parse_local_datetime(&editor.end_date, &editor.end_time)
                };
                if let Some(end) = end.filter(|end| *end > start) {
                    ui.add_space(8.0);
                    let secs = end - start;
                    let preview = if editor.running {
                        format_hms(secs)
                    } else {
                        format_hm(secs)
                    };
                    ui.label(
                        RichText::new(format!("Duration: {preview}"))
                            .size(p.small())
                            .color(p.dim),
                    );
                }
            }

            ui.add_space(14.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let save_clicked = if editing {
                    primary_button(ui, &p, "Save changes", 0.0).clicked()
                } else {
                    primary_button(ui, &p, "Add entry", 0.0).clicked()
                };
                let cancel_clicked = button(ui, &p, "Cancel", 0.0).clicked();
                let enter = editor.armed && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if cancel_clicked {
                    close = true;
                }
                if save_clicked || enter {
                    match editor.task_id {
                        None => {
                            editor.error = Some("Pick a project or subtask.".to_owned());
                        }
                        Some(task_id) => {
                            let start =
                                parse_local_datetime(&editor.start_date, &editor.start_time);
                            let end = if editor.running {
                                None
                            } else {
                                parse_local_datetime(&editor.end_date, &editor.end_time)
                            };
                            match (start, editor.running, end) {
                                (None, _, _) => {
                                    editor.error = Some(
                                        "Start must be YYYY-MM-DD and HH:MM (24-hour).".to_owned(),
                                    );
                                }
                                (Some(_), false, None) => {
                                    editor.error = Some(
                                        "End must be YYYY-MM-DD and HH:MM (24-hour).".to_owned(),
                                    );
                                }
                                (Some(start), running, end) => {
                                    match self.save_log_entry(
                                        editor.entry_id,
                                        task_id,
                                        start,
                                        if running { None } else { end },
                                    ) {
                                        Ok(()) => close = true,
                                        Err(err) => editor.error = Some(err),
                                    }
                                }
                            }
                        }
                    }
                }
            });
        });
        if !close {
            editor.armed = true;
            self.log_editor = Some(editor);
        }
    }

    /// Confirmation dialog for deleting a project or subtask and its history.
    fn task_delete_overlay(&mut self, ctx: &egui::Context) {
        let p = self.palette.clone();
        let Some(id) = self.task_delete else {
            return;
        };
        let Some(task) = self.db.tasks.iter().find(|t| t.id == id).cloned() else {
            self.task_delete = None;
            return;
        };
        let now = now_ts();
        let is_sub = task.parent_id.is_some();
        let ids: Vec<u64> = self
            .db
            .tasks
            .iter()
            .filter(|t| t.parent_id == Some(id))
            .map(|t| t.id)
            .chain(std::iter::once(id))
            .collect();
        let sub_count = ids.len() - 1;
        let entries: Vec<&TimeEntry> = self
            .db
            .entries
            .iter()
            .filter(|e| ids.contains(&e.task_id))
            .collect();
        let entry_count = entries.len();
        let tracked: i64 = entries.iter().map(|e| e.duration_secs(now)).sum();
        let active = entries.iter().any(|e| e.is_active());
        let kind = if is_sub { "subtask" } else { "project" };
        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let body = {
            let mut text = String::new();
            if active {
                text.push_str("This stops the active timer. ");
            }
            let has_history = entry_count > 0;
            match (is_sub, sub_count > 0, has_history) {
                (true, _, true) => text.push_str(
                    "This subtask and its logged time will be permanently removed from Log and Stats.",
                ),
                (true, _, false) => {
                    text.push_str("This subtask will be permanently removed.");
                }
                (false, true, true) => text.push_str(
                    "This project, its subtasks, and all their logged time will be permanently removed from Log and Stats.",
                ),
                (false, true, false) => {
                    text.push_str("This project and its subtasks will be permanently removed.");
                }
                (false, false, true) => text.push_str(
                    "This project and its logged time will be permanently removed from Log and Stats.",
                ),
                (false, false, false) => {
                    text.push_str("This project will be permanently removed.");
                }
            }
            text.push_str(" This can't be undone.");
            text
        };
        let mut remove = false;
        let mut cancel = false;
        app_modal(ctx, &p, "task-delete-dialog", |ui| {
            ui.set_width(380.0);
            ui.label(
                RichText::new(format!("Delete {kind}?"))
                    .size(18.0 * p.text_scale)
                    .strong(),
            );
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(&task.name).strong()).truncate());
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if sub_count > 0 {
                    ui_kit::muted_tag(ui, &p, &plural(sub_count, "subtask", "subtasks"));
                }
                if entry_count > 0 {
                    ui_kit::muted_tag(ui, &p, &plural(entry_count, "entry", "entries"));
                    ui_kit::muted_tag(ui, &p, &format_hm(tracked));
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new(body).size(p.small()).color(p.dim));
            ui.add_space(14.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if danger_confirm_button(ui, &p, &format!("Delete {kind}"), 0.0).clicked() {
                    remove = true;
                }
                if button(ui, &p, "Cancel", 0.0).clicked() {
                    cancel = true;
                }
            });
        });
        if remove {
            self.delete_task(id);
            self.task_delete = None;
        } else if cancel {
            self.task_delete = None;
        }
    }

    fn entry_delete_overlay(&mut self, ctx: &egui::Context) {
        let p = self.palette.clone();
        let Some(id) = self.entry_delete else {
            return;
        };
        let Some(entry) = self.db.entries.iter().find(|e| e.id == id).cloned() else {
            self.entry_delete = None;
            return;
        };
        let now = now_ts();
        let label = self
            .entry_editor_task_label(entry.task_id)
            .trim_start()
            .to_owned();
        let secs = entry.duration_secs(now);
        let active = entry.is_active();
        let paused = entry.is_paused();
        let (sd, st) = local_date_and_time(entry.start);
        let (ed, et) = local_date_and_time(entry.end.or(entry.paused_at).unwrap_or(now));
        let when = if sd == ed {
            format!("{sd} · {st} – {et}")
        } else {
            format!("{sd} {st} – {ed} {et}")
        };
        let mut remove = false;
        let mut cancel = false;
        app_modal(ctx, &p, "entry-delete-dialog", |ui| {
            ui.set_width(360.0);
            ui.label(
                RichText::new("Remove log entry?")
                    .size(18.0 * p.text_scale)
                    .strong(),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new(label).strong());
                ui_kit::muted_tag(
                    ui,
                    &p,
                    &if active {
                        format!(
                            "{} {}",
                            format_hms(secs),
                            if paused { "paused" } else { "running" }
                        )
                    } else {
                        format_hm(secs)
                    },
                );
            });
            ui.label(RichText::new(when).size(p.small()).color(p.dim));
            ui.add_space(8.0);
            ui.label(
                RichText::new(if active {
                    "This stops the active timer and discards the time from this entry."
                } else {
                    "This session will be permanently removed from your log and totals."
                })
                .size(p.small())
                .color(p.dim),
            );
            ui.add_space(14.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if danger_confirm_button(ui, &p, "Remove entry", 0.0).clicked() {
                    remove = true;
                }
                if button(ui, &p, "Cancel", 0.0).clicked() {
                    cancel = true;
                }
            });
        });
        if remove {
            self.delete_log_entry(id);
            self.entry_delete = None;
        } else if cancel {
            self.entry_delete = None;
        }
    }

    /// Task of the active timer (running or paused).
    pub fn active_task_id(&self) -> Option<u64> {
        self.db
            .entries
            .iter()
            .find(|e| e.is_active())
            .map(|e| e.task_id)
    }

    /// Task of the actively counting timer, if not paused.
    pub fn running_task_id(&self) -> Option<u64> {
        self.db
            .entries
            .iter()
            .find(|e| e.is_running())
            .map(|e| e.task_id)
    }

    pub fn paused_task_id(&self) -> Option<u64> {
        self.db
            .entries
            .iter()
            .find(|e| e.is_paused())
            .map(|e| e.task_id)
    }

    /// Elapsed time of the active timer (frozen while paused).
    pub fn active_secs(&self, now: i64) -> Option<i64> {
        self.db
            .entries
            .iter()
            .find(|e| e.is_active())
            .map(|e| e.duration_secs(now))
    }

    /// Add (positive `delta_secs`) or subtract (negative) time from the
    /// active timer, running or paused. Moving the recorded start keeps the
    /// Log's start/end range and the duration in agreement; subtracting stops
    /// at zero. Returns true when the entry changed.
    pub fn adjust_running(&mut self, delta_secs: i64) -> bool {
        let now = now_ts();
        let Some(entry) = self.db.entries.iter_mut().find(|e| e.is_active()) else {
            return false;
        };
        let elapsed = entry.duration_secs(now);
        let delta = if delta_secs >= 0 {
            delta_secs
        } else {
            delta_secs.max(-elapsed)
        };
        if delta == 0 {
            return false;
        }
        entry.start -= delta;
        self.persist();
        true
    }

    /// Start a timer; stops any other active timer (and pomodoro) first.
    pub fn start(&mut self, task_id: u64) {
        let now = now_ts();
        for e in self.db.entries.iter_mut().filter(|e| e.is_active()) {
            e.stop_at(now);
        }
        self.pomodoro = None;
        self.pomodoro_overrun = false;
        let id = self.db.alloc_id();
        self.db.entries.push(TimeEntry {
            id,
            task_id,
            start: now,
            end: None,
            paused_at: None,
            paused_secs: 0,
        });
        self.persist();
    }

    /// Start a target countdown of `focus_secs` on `task_id`: it begins
    /// tracking the task right away. Replaces any active timer or pomodoro.
    pub fn start_pomodoro(&mut self, task_id: u64, focus_secs: i64) {
        let now = now_ts();
        let lo = i64::from(MIN_MINS) * 60;
        let hi = i64::from(MAX_MINS) * 60;
        let focus_secs = focus_secs.clamp(lo, hi);
        for e in self.db.entries.iter_mut().filter(|e| e.is_active()) {
            e.stop_at(now);
        }
        let id = self.db.alloc_id();
        self.db.entries.push(TimeEntry {
            id,
            task_id,
            start: now,
            end: None,
            paused_at: None,
            paused_secs: 0,
        });
        self.pomodoro = Some(Pomodoro::start(task_id, now, focus_secs));
        self.pomodoro_overrun = false;
        self.last_pomodoro_mins = (focus_secs / 60) as u32;
        self.persist();
    }

    /// Open the "Start pomodoro" dialog for `task_id`, prefilled with the
    /// length used last (25 minutes by default).
    pub fn open_pomodoro_prompt(&mut self, task_id: u64) {
        self.pomodoro_prompt = Some(PomodoroPrompt {
            task_id,
            minutes: self.last_pomodoro_mins.to_string(),
            error: None,
            armed: false,
        });
    }

    /// Validate the open prompt's minutes and start the pomodoro. Keeps the
    /// prompt open with an error when the value isn't a whole 1–180 minutes.
    pub fn submit_pomodoro_prompt(&mut self) -> bool {
        let parsed = self
            .pomodoro_prompt
            .as_ref()
            .map(|p| (p.task_id, p.minutes.trim().parse::<u32>()));
        let Some((task_id, parsed)) = parsed else {
            return false;
        };
        match parsed {
            Ok(mins) if (MIN_MINS..=MAX_MINS).contains(&mins) => {
                self.pomodoro_prompt = None;
                self.start_pomodoro(task_id, i64::from(mins) * 60);
                true
            }
            _ => {
                if let Some(prompt) = &mut self.pomodoro_prompt {
                    prompt.error = Some(format!(
                        "Enter a whole number of minutes from {MIN_MINS} to {MAX_MINS}."
                    ));
                }
                false
            }
        }
    }

    /// Move the pomodoro target clock up to `now`. When it runs out the
    /// countdown clears and the project keeps being tracked as usual, so the
    /// caller only has to announce the completion.
    pub fn advance_pomodoro(&mut self, now: i64) -> Vec<PomodoroEvent> {
        let Some(p) = self.pomodoro else {
            return Vec::new();
        };
        if p.is_paused() || now < p.ends_at {
            return Vec::new();
        }
        self.pomodoro = None;
        self.pomodoro_overrun = true;
        self.persist();
        vec![PomodoroEvent::Completed { task_id: p.task_id }]
    }

    /// Freeze the running timer without ending it. Returns true if paused.
    pub fn pause_running(&mut self) -> bool {
        let now = now_ts();
        let mut paused = false;
        for e in self.db.entries.iter_mut().filter(|e| e.is_running()) {
            paused |= e.pause_at(now);
        }
        if let Some(p) = &mut self.pomodoro
            && !p.is_paused()
        {
            p.paused_left = Some((p.ends_at - now).max(0));
            paused = true;
        }
        if paused {
            self.persist();
        }
        paused
    }

    /// Continue a paused timer, skipping the paused interval. Returns true if resumed.
    pub fn resume_running(&mut self) -> bool {
        let now = now_ts();
        let mut resumed = false;
        for e in self.db.entries.iter_mut().filter(|e| e.is_paused()) {
            resumed |= e.resume_at(now);
        }
        if let Some(p) = &mut self.pomodoro
            && let Some(left) = p.paused_left.take()
        {
            p.ends_at = now + left.max(0);
            resumed = true;
        }
        if resumed {
            self.persist();
        }
        resumed
    }

    /// Stop the active timer (running or paused) and any pomodoro or break.
    pub fn stop_running(&mut self) {
        self.stop_running_at(now_ts());
    }

    /// Stop the active timer at a specific timestamp. Used by lock/sleep and
    /// shutdown handling so time away from the machine is never counted.
    pub fn stop_running_at(&mut self, now: i64) {
        let mut stopped = false;
        for e in self.db.entries.iter_mut().filter(|e| e.is_active()) {
            stopped |= e.stop_at(now);
        }
        if self.pomodoro.take().is_some() {
            stopped = true;
        }
        if stopped {
            self.pomodoro_overrun = false;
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
            for e in self.db.entries.iter_mut().filter(|e| e.is_active()) {
                if ids.contains(&e.task_id) {
                    stopped |= e.stop_at(now);
                }
            }
            if self.pomodoro.is_some_and(|p| ids.contains(&p.task_id)) {
                self.pomodoro = None;
                stopped = true;
            }
            if stopped {
                self.pomodoro_overrun = false;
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
        let active_removed = self
            .db
            .entries
            .iter()
            .any(|e| e.is_active() && ids.contains(&e.task_id));
        self.db.entries.retain(|e| !ids.contains(&e.task_id));
        if self.pomodoro.is_some_and(|p| ids.contains(&p.task_id)) {
            self.pomodoro = None;
        }
        if active_removed {
            self.pomodoro_overrun = false;
        }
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

    /// Every task (top-level and subtasks, active and archived) for log pickers.
    pub fn picker_tasks(&self) -> Vec<(u64, String)> {
        let mut out = Vec::new();
        for top in self.all_projects() {
            let mut label = top.name.clone();
            if top.archived {
                label.push_str(" (archived)");
            }
            out.push((top.id, label));
            for sub in self.all_subtasks(top.id) {
                let mut label = format!("{} / {}", top.name, sub.name);
                if sub.archived || top.archived {
                    label.push_str(" (archived)");
                }
                out.push((sub.id, label));
            }
        }
        out
    }

    pub fn entry_editor_task_label(&self, task_id: u64) -> String {
        self.picker_tasks()
            .into_iter()
            .find(|(id, _)| *id == task_id)
            .map(|(_, label)| label)
            .unwrap_or_else(|| "(deleted)".to_owned())
    }

    /// Switch to Track and open the inline add-project form focused.
    pub fn open_add_project(&mut self) {
        self.tab = Tab::Track;
        self.adding_project = true;
        self.focus_project = true;
        self.new_project.clear();
    }

    /// Open the modal editor for a new manual entry on `day`.
    pub fn open_add_entry(&mut self, day: NaiveDate) {
        let tasks = self.picker_tasks();
        let default_task = tasks
            .iter()
            .find(|(id, _)| self.db.tasks.iter().any(|t| t.id == *id && !t.archived))
            .or_else(|| tasks.first())
            .map(|(id, _)| *id);
        let now = now_ts();
        let (start_ts, end_ts) = if day == today() {
            let end = now - now.rem_euclid(60);
            (end - 30 * 60, end)
        } else {
            let date = day.format("%Y-%m-%d").to_string();
            let start = parse_local_datetime(&date, "09:00").unwrap_or_else(|| now - 30 * 60);
            let end = parse_local_datetime(&date, "10:00").unwrap_or_else(|| now - 30 * 60);
            (start, end)
        };
        let (start_date, start_time) = local_date_and_time(start_ts);
        let (end_date, end_time) = local_date_and_time(end_ts);
        self.log_editor = Some(EntryEditor {
            entry_id: None,
            task_id: default_task,
            start_date,
            start_time,
            end_date,
            end_time,
            running: false,
            paused: false,
            error: None,
            armed: false,
        });
    }

    /// Open the modal editor for an existing log entry.
    pub fn open_edit_entry(&mut self, entry_id: u64) {
        let Some(entry) = self.db.entries.iter().find(|e| e.id == entry_id).cloned() else {
            return;
        };
        let now = now_ts();
        let (start_date, start_time) = local_date_and_time(entry.start);
        let (end_date, end_time) = local_date_and_time(entry.end.unwrap_or(now));
        self.log_editor = Some(EntryEditor {
            entry_id: Some(entry.id),
            task_id: Some(entry.task_id),
            start_date,
            start_time,
            end_date,
            end_time,
            running: entry.is_active(),
            paused: entry.is_paused(),
            error: None,
            armed: false,
        });
    }

    /// Add (`entry_id = None`) or update a log entry, saving atomically.
    pub fn save_log_entry(
        &mut self,
        entry_id: Option<u64>,
        task_id: u64,
        start: i64,
        end: Option<i64>,
    ) -> Result<(), String> {
        if !self.db.tasks.iter().any(|t| t.id == task_id) {
            return Err("Pick a project or subtask.".to_owned());
        }
        let now = now_ts();
        if start > now + 60 {
            return Err("Start cannot be in the future.".to_owned());
        }
        if let Some(end) = end {
            if end <= start {
                return Err("End must be after start.".to_owned());
            }
            if end > now + 60 {
                return Err("End cannot be in the future.".to_owned());
            }
        }
        let mut active_task = None;
        match entry_id {
            Some(id) => {
                let Some(entry) = self.db.entries.iter_mut().find(|e| e.id == id) else {
                    return Err("That entry no longer exists.".to_owned());
                };
                if !entry.is_active() && end.is_none() {
                    return Err("A stopped entry needs an end time.".to_owned());
                }
                if let Some(pa) = entry.paused_at
                    && start > pa
                {
                    return Err("Start cannot be after pause time.".to_owned());
                }
                entry.task_id = task_id;
                entry.start = start;
                entry.end = end;
                if entry.is_active() {
                    active_task = Some(task_id);
                }
            }
            None => {
                let Some(end) = end else {
                    return Err("Choose an end time.".to_owned());
                };
                let id = self.db.alloc_id();
                self.db.entries.push(TimeEntry {
                    id,
                    task_id,
                    start,
                    end: Some(end),
                    paused_at: None,
                    paused_secs: 0,
                });
            }
        }
        // Retiming or moving the active entry keeps the pomodoro on it.
        if let (Some(task_id), Some(p)) = (active_task, &mut self.pomodoro) {
            p.task_id = task_id;
        }
        self.persist();
        Ok(())
    }

    /// Remove one log entry (a running timer is stopped by removing it).
    pub fn delete_log_entry(&mut self, id: u64) -> bool {
        let was_active = self.db.entries.iter().any(|e| e.id == id && e.is_active());
        let before = self.db.entries.len();
        self.db.entries.retain(|e| e.id != id);
        if self.db.entries.len() == before {
            return false;
        }
        if was_active {
            self.pomodoro = None;
        }
        self.persist();
        true
    }

    /// Reorder `dragged_id` right before (`after == false`) or right after
    /// (`after == true`) `target_id` within the same parent group.
    pub fn reorder_task(&mut self, dragged_id: u64, target_id: u64, after: bool) -> bool {
        if dragged_id == target_id {
            return false;
        }
        let Some(dragged_parent) = self
            .db
            .tasks
            .iter()
            .find(|t| t.id == dragged_id)
            .map(|t| t.parent_id)
        else {
            return false;
        };
        let Some(target_parent) = self
            .db
            .tasks
            .iter()
            .find(|t| t.id == target_id)
            .map(|t| t.parent_id)
        else {
            return false;
        };
        if dragged_parent != target_parent {
            return false;
        }
        let Some(src_idx) = self.db.tasks.iter().position(|t| t.id == dragged_id) else {
            return false;
        };
        let task = self.db.tasks.remove(src_idx);
        let Some(target_idx) = self.db.tasks.iter().position(|t| t.id == target_id) else {
            self.db.tasks.insert(src_idx, task);
            return false;
        };
        let insert_at = if after { target_idx + 1 } else { target_idx };
        self.db.tasks.insert(insert_at, task);
        self.persist();
        true
    }

    /// Sort all subtasks belonging to `parent_id` by name (A → Z) in place.
    pub fn sort_subtasks_by_name(&mut self, parent_id: u64) {
        let slots: Vec<usize> = self
            .db
            .tasks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.parent_id == Some(parent_id))
            .map(|(i, _)| i)
            .collect();
        if slots.len() < 2 {
            return;
        }
        let mut items: Vec<Task> = slots.iter().map(|&i| self.db.tasks[i].clone()).collect();
        items.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        for (slot, task) in slots.iter().zip(items) {
            self.db.tasks[*slot] = task;
        }
        self.persist();
    }

    /// Top-level, non-archived projects (Track tab).
    pub fn active_projects(&self) -> Vec<Task> {
        self.db
            .tasks
            .iter()
            .filter(|t| t.parent_id.is_none() && !t.archived)
            .cloned()
            .collect()
    }

    /// Top-level archived projects (Track's Archived dropdown).
    pub fn archived_projects(&self) -> Vec<Task> {
        self.db
            .tasks
            .iter()
            .filter(|t| t.parent_id.is_none() && t.archived)
            .cloned()
            .collect()
    }

    /// All top-level projects (active and archived).
    pub fn all_projects(&self) -> Vec<Task> {
        self.db
            .tasks
            .iter()
            .filter(|t| t.parent_id.is_none())
            .cloned()
            .collect()
    }

    /// Visible subtasks of a project (Track tab hides archived/completed).
    pub fn subtasks(&self, parent: u64) -> Vec<Task> {
        self.db
            .tasks
            .iter()
            .filter(|t| t.parent_id == Some(parent) && !t.archived)
            .cloned()
            .collect()
    }

    /// All subtasks including archived (Log tab, archived dropdown).
    pub fn all_subtasks(&self, parent: u64) -> Vec<Task> {
        self.db
            .tasks
            .iter()
            .filter(|t| t.parent_id == Some(parent))
            .cloned()
            .collect()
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

    /// Own + subtasks whose start day falls between `from` and `to` (inclusive).
    pub fn combined_range_secs(
        &self,
        task_id: u64,
        from: NaiveDate,
        to: NaiveDate,
        now: i64,
    ) -> i64 {
        let mut ids = vec![task_id];
        ids.extend(
            self.db
                .tasks
                .iter()
                .filter(|t| t.parent_id == Some(task_id))
                .map(|t| t.id),
        );
        self.db
            .entries
            .iter()
            .filter(|e| {
                let d = day_of(e.start);
                ids.contains(&e.task_id) && d >= from && d <= to
            })
            .map(|e| e.duration_secs(now))
            .sum()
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

    /// Whether `project_id`'s top-level project is included in Stats.
    pub fn project_stats_visible(&self, project_id: u64) -> bool {
        !self.stats_hidden.contains(&project_id)
    }

    /// Show or hide a project's stats (and its subtasks' entries) and save the
    /// choice beside the data file.
    pub fn set_project_stats_visible(&mut self, project_id: u64, visible: bool) {
        let changed = if visible {
            self.stats_hidden.remove(&project_id)
        } else {
            self.stats_hidden.insert(project_id)
        };
        if changed {
            crate::store::save_stats_hidden(
                &stats_hidden_path(&self.data_path),
                &self.stats_hidden,
            );
        }
    }

    /// Clear the Stats project filter so every project is shown again.
    pub fn show_all_stats_projects(&mut self) {
        if !self.stats_hidden.is_empty() {
            self.stats_hidden.clear();
            crate::store::save_stats_hidden(
                &stats_hidden_path(&self.data_path),
                &self.stats_hidden,
            );
        }
    }

    fn stats_entry_visible(&self, task_id: u64) -> bool {
        let root = self
            .db
            .tasks
            .iter()
            .find(|t| t.id == task_id)
            .map(|t| t.parent_id.unwrap_or(t.id))
            .unwrap_or(task_id);
        self.project_stats_visible(root)
    }

    /// Day total limited to projects currently shown on Stats.
    pub fn stats_day_total(&self, day: NaiveDate, now: i64) -> i64 {
        self.db
            .entries
            .iter()
            .filter(|e| day_of(e.start) == day && self.stats_entry_visible(e.task_id))
            .map(|e| e.duration_secs(now))
            .sum()
    }

    /// Consecutive tracked days counting only projects shown on Stats.
    pub fn stats_streak(&self, now: i64) -> u32 {
        let mut day = today();
        if self.stats_day_total(day, now) == 0 {
            match day.pred_opt() {
                Some(d) => day = d,
                None => return 0,
            }
        }
        let mut n = 0;
        loop {
            if self.stats_day_total(day, now) == 0 {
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
        // Close inline editors when leaving Track.
        if self.tab != Tab::Track {
            self.rename_id = None;
            self.focus_rename = false;
            self.sub_for = None;
            self.sub_name.clear();
            self.focus_sub = false;
            self.adding_project = false;
            self.new_project.clear();
            self.focus_project = false;
        }
        // Finish pomodoro phases on time, even when the window is hidden
        // (a repaint is scheduled for the phase boundary below).
        let now = now_ts();
        // Locking the screen, suspending, or shutting down ends the active
        // timer instead of counting time away from the computer.
        #[cfg(target_os = "linux")]
        if let Some(rx) = &self.power_rx {
            let mut events = Vec::new();
            while let Ok(event) = rx.try_recv() {
                events.push(event);
            }
            for event in events {
                self.stop_running_at(event.at.unwrap_or(now));
                if let Some(ack) = event.ack {
                    let _ = ack.send(());
                }
            }
        }
        for event in self.advance_pomodoro(now) {
            match event {
                PomodoroEvent::Completed { task_id } => {
                    let name = self.task_name(task_id);
                    notify(
                        "Pomodoro time is completed",
                        &format!("{name} — tracking continues."),
                        "󱎫",
                    );
                    #[cfg(target_os = "linux")]
                    play_pomodoro_sound();
                }
            }
        }
        #[cfg(target_os = "linux")]
        self.sync_floating_window_size();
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
                    ipc::Command::Pause => {
                        self.pause_running();
                    }
                    ipc::Command::Resume => {
                        self.resume_running();
                    }
                    ipc::Command::Stop => self.stop_running(),
                    ipc::Command::Start(task_id) => {
                        let valid = self.db.tasks.iter().any(|t| t.id == task_id && !t.archived);
                        if valid {
                            self.start(task_id);
                        }
                    }
                    ipc::Command::Pomodoro(task_id, mins) => {
                        let valid = self.db.tasks.iter().any(|t| t.id == task_id && !t.archived);
                        if valid && (MIN_MINS..=MAX_MINS).contains(&mins) {
                            self.start_pomodoro(task_id, i64::from(mins) * 60);
                        }
                    }
                    ipc::Command::Log => {
                        self.tab = Tab::Log;
                        self.history_date = today();
                        self.open_add_entry(today());
                        self.set_window_visible(ctx, true);
                    }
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

        // Keep the live counter ticking while visible, wake up for a hidden
        // pomodoro's phase boundary, and keep processing tray events on
        // Windows (where they are polled, not socket-driven).
        if cfg!(windows) {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        } else if !self.window_hidden {
            let ms = if self.running_task_id().is_some() || self.pomodoro.is_some() {
                250
            } else {
                1000
            };
            ctx.request_repaint_after(std::time::Duration::from_millis(ms));
        } else if let Some(p) = self.pomodoro
            && !p.is_paused()
        {
            let left = (p.ends_at - now_ts()).max(0) as u64;
            ctx.request_repaint_after(std::time::Duration::from_millis(left + 50));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let palette = self.palette.clone();
        let now = now_ts();
        let active_id = self.active_task_id();
        let paused = active_id.is_some() && active_id == self.paused_task_id();
        let active_name = active_id.map(|id| self.task_name(id));
        let active_secs = self.active_secs(now);
        let pomodoro = self.pomodoro;

        // Top chrome: tabs, live timer and help.
        egui::Panel::top("tabs")
            .frame(
                egui::Frame::NONE
                    .fill(palette.card())
                    .inner_margin(egui::Margin {
                        left: CONTENT_MARGIN_X,
                        right: CONTENT_MARGIN_X,
                        top: 8,
                        bottom: 8,
                    }),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Tighten the tabs slightly at the 520 px minimum width to
                    // leave room for the timer's adjustment buttons.
                    let compact_tabs = ui.available_width() < 560.0;
                    ui.spacing_mut().item_spacing.x = if compact_tabs { 3.0 } else { 4.0 };
                    let tab_pad = if compact_tabs { 8.0 } else { 11.0 };
                    for (tab, label) in [
                        (Tab::Track, "Projects"),
                        (Tab::Log, "Log"),
                        (Tab::Stats, "Stats"),
                    ] {
                        if nav_button(ui, &palette, label, self.tab == tab, 0.0, tab_pad).clicked()
                        {
                            self.tab = tab;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if icon_action(
                            ui,
                            &palette,
                            "?",
                            "Shortcuts (?)",
                            CONTROL_HEIGHT,
                            CONTROL_HEIGHT,
                            Kind::Ghost,
                        ) {
                            self.show_help = !self.show_help;
                        }
                        // What's left of the bar for the live timer, after the
                        // tabs and the help button.
                        let room = ui.available_width();
                        if active_id.is_some()
                            && let (Some(name), Some(secs)) = (&active_name, active_secs)
                        {
                            let (time_text, is_pomodoro) = match pomodoro {
                                Some(p) => (format_mmss(p.remaining(now)), true),
                                None => (format_hms(secs), false),
                            };
                            let adjust = !is_pomodoro;
                            let cw = (palette.small() * 0.6).max(1.0);
                            let time_w = time_text.chars().count() as f32 * cw;
                            let marker_w = if is_pomodoro || paused { 10.0 } else { 7.0 };
                            // Normal controls: two 26 px exit buttons and a
                            // chip carrying the marker, −/+ steppers around
                            // the time, and (when they fit) paused/name.
                            let normal_exits = 26.0 * 2.0 + 6.0 * 2.0;
                            let normal_chip = if adjust {
                                18.0 + marker_w + 3.0 * 6.0 + 22.0 * 2.0 + time_w
                            } else {
                                18.0 + marker_w + 6.0 + time_w
                            };
                            let normal_base = normal_exits + normal_chip;
                            let compact = room < normal_base + 4.0;
                            let (btn_w, gap, pad, chip_gap) = if compact {
                                if adjust {
                                    // No marker at compact widths: the chip
                                    // is [− time +] flanked by Pause and Stop.
                                    (24.0, 4.0, 4.0, 2.0)
                                } else {
                                    (24.0, 4.0, 6.0, 4.0)
                                }
                            } else {
                                (26.0, 6.0, 9.0, 6.0)
                            };
                            let step_w = if compact { 20.0 } else { 22.0 };
                            let exits = btn_w * 2.0 + gap * 2.0;
                            let base = exits
                                + pad * 2.0
                                + if adjust {
                                    if compact {
                                        2.0 * step_w + 2.0 * chip_gap + time_w
                                    } else {
                                        marker_w + 3.0 * chip_gap + 2.0 * step_w + time_w
                                    }
                                } else {
                                    marker_w + chip_gap + time_w
                                };
                            if room > base + 2.0 {
                                ui.spacing_mut().item_spacing.x = gap;
                                if icon_action(
                                    ui,
                                    &palette,
                                    "■",
                                    "Stop timer",
                                    btn_w,
                                    CONTROL_HEIGHT,
                                    Kind::Secondary,
                                ) {
                                    self.stop_running();
                                }
                                let (glyph, tip, action) = if paused {
                                    ("▶", "Resume timer", None)
                                } else {
                                    ("󰏤", "Pause timer", Some(()))
                                };
                                if icon_action(
                                    ui,
                                    &palette,
                                    glyph,
                                    tip,
                                    btn_w,
                                    CONTROL_HEIGHT,
                                    Kind::Primary,
                                ) {
                                    if action.is_some() {
                                        self.pause_running();
                                    } else {
                                        self.resume_running();
                                    }
                                }
                                // The paused word, then the task name, only
                                // appear when they fit without crowding.
                                let paused_extra = if paused { chip_gap + 6.0 * cw } else { 0.0 };
                                let show_paused = paused && room > base + paused_extra + 2.0;
                                let used_paused = if show_paused { paused_extra } else { 0.0 };
                                let name_budget = room - base - used_paused - chip_gap - 2.0;
                                let name_chars =
                                    (name_budget / cw).floor().clamp(0.0, 18.0) as usize;
                                let delta = running_chip(
                                    ui,
                                    &palette,
                                    name,
                                    &time_text,
                                    is_pomodoro,
                                    paused,
                                    show_paused,
                                    if name_chars >= 12 { name_chars } else { 0 },
                                    compact,
                                );
                                if delta != 0 {
                                    self.adjust_running(delta);
                                    // A paused timer only repaints once a
                                    // second otherwise; show the new frozen
                                    // time right away.
                                    ui.ctx().request_repaint();
                                }
                            }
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
                    .fill(palette.panel)
                    .inner_margin(egui::Margin {
                        left: CONTENT_MARGIN_X,
                        right: CONTENT_MARGIN_X,
                        top: 16,
                        bottom: 14,
                    }),
            )
            .show(ui, |ui| match tab {
                Tab::Track => ui_today::show(self, ui),
                Tab::Log => ui_history::show(self, ui),
                Tab::Stats => ui_graph::show(self, ui),
            });

        let ctx = ui.ctx().clone();
        self.overlays(&ctx);
    }

    /// Closing the app stops a running timer so it can't inflate overnight.
    fn on_exit(&mut self) {
        let now = now_ts();
        for e in self.db.entries.iter_mut().filter(|e| e.is_active()) {
            e.stop_at(now);
        }
        self.persist();
        #[cfg(target_os = "linux")]
        {
            // With the app gone the bar can't start timers any more, so leave
            // a plain idle state instead of a record-time reminder.
            let _ = state::write_state_to(&self.state_path, &state::BarState::idle());
            ipc::cleanup();
        }
    }
}

fn modal_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.card())
        .stroke(egui::Stroke::new(1.0, p.border()))
        .corner_radius(egui::CornerRadius::same(14))
        .shadow(egui::epaint::Shadow {
            offset: [0, 12],
            blur: 36,
            spread: 0,
            color: egui::Color32::from_black_alpha(120),
        })
        .inner_margin(egui::Margin {
            left: 18,
            right: 18,
            top: 16,
            bottom: 16,
        })
}

/// Centered modal dialog with a dimmed, input-blocking backdrop. Backdrop
/// and content share one layer, so the dialog always paints and receives
/// input above the scrim.
fn app_modal<R>(
    ctx: &egui::Context,
    p: &Palette,
    id: &str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::ModalResponse<R> {
    egui::Modal::new(egui::Id::unique(id))
        .backdrop_color(egui::Color32::from_black_alpha(120))
        .frame(modal_frame(p))
        .show(ctx, add_contents)
}

fn short_name(name: &str, max_chars: usize) -> String {
    if name.chars().count() <= max_chars {
        return name.to_owned();
    }
    let mut out: String = name.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Minutes delta for one `−` / `+` click: 5 minutes normally, 10 with Shift
/// or the secondary mouse button.
fn step_adjust_delta(clicked: bool, secondary: bool, shift: bool, direction: i64) -> i64 {
    if secondary || (clicked && shift) {
        direction * 2 * ADJUST_STEP_SECS
    } else if clicked {
        direction * ADJUST_STEP_SECS
    } else {
        0
    }
}

#[allow(clippy::too_many_arguments)]
fn running_chip(
    ui: &mut egui::Ui,
    p: &Palette,
    name: &str,
    time_text: &str,
    pomodoro: bool,
    paused: bool,
    show_paused_word: bool,
    name_chars: usize,
    compact: bool,
) -> i64 {
    let name = if name_chars > 0 {
        short_name(name, name_chars)
    } else {
        String::new()
    };
    let adjust = !pomodoro;
    let fill = if paused {
        p.mix(p.card(), p.track, 0.32)
    } else {
        p.soft_accent()
    };
    let border = if paused {
        p.border()
    } else {
        p.mix(p.card(), p.accent, 0.32)
    };
    let time_color = if paused { p.dim } else { p.accent };
    let pad = if compact {
        if adjust { 4 } else { 6 }
    } else {
        9
    };
    let gap = if compact {
        if adjust { 2.0 } else { 4.0 }
    } else {
        6.0
    };
    let step_w = if compact { 20.0 } else { 22.0 };
    // At the 520 px minimum there isn't room for the status dot alongside
    // the stepper; the soft accent fill and row still identify the timer.
    let show_marker = !compact || !adjust;
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, border))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin {
            left: pad,
            right: pad,
            top: 4,
            bottom: 4,
        })
        .show(ui, |ui| {
            // The top bar lays out right-to-left, so emit the chip's parts in
            // reverse: +, time, −, paused word, name, then status marker.
            // That reads as `● Name paused − 00:00:00 +` on wide windows and
            // `− 00:00:00 +` at narrow widths.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let mut delta = 0i64;
                let shift = ui.input(|i| i.modifiers.shift);
                if adjust {
                    let plus = chip_step_button(
                        ui,
                        p,
                        "+",
                        "Add 5 minutes (Shift-click or right-click: 10 minutes)",
                        step_w,
                    );
                    delta += step_adjust_delta(plus.clicked(), plus.secondary_clicked(), shift, 1);
                }
                ui.label(
                    egui::RichText::new(time_text)
                        .size(p.small())
                        .strong()
                        .color(time_color),
                );
                if adjust {
                    let minus = chip_step_button(
                        ui,
                        p,
                        "−",
                        "Subtract 5 minutes (Shift-click or right-click: 10 minutes)",
                        step_w,
                    );
                    delta +=
                        step_adjust_delta(minus.clicked(), minus.secondary_clicked(), shift, -1);
                }
                if paused && show_paused_word {
                    ui.label(egui::RichText::new("paused").size(p.small()).color(p.dim));
                }
                if !name.is_empty() {
                    ui.label(egui::RichText::new(name).size(p.small()).color(p.text));
                }
                if show_marker {
                    if pomodoro {
                        ui.label(
                            egui::RichText::new(if paused { "󱫞" } else { "󱎫" })
                                .size(p.small() + 1.0)
                                .color(if paused { p.faint } else { p.accent }),
                        );
                    } else if paused {
                        ui.label(
                            egui::RichText::new("󰏤")
                                .size(p.small() + 1.0)
                                .color(p.faint),
                        );
                    } else {
                        let (dot, _) =
                            ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.0, p.accent);
                    }
                }
                delta
            })
            .inner
        })
        .inner
}

/// What to do about the app window's floating size on this observation.
#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowSizeAction {
    None,
    Remember(i64, i64),
    Enforce(i64, i64),
}

/// Decide whether a fresh Hyprland observation (`floating`, `size`) should
/// remember a user resize, restore the saved floating size, or leave things be.
#[cfg(target_os = "linux")]
fn window_size_action(
    saved: Option<(i64, i64)>,
    prev: Option<(bool, i64, i64)>,
    floating: bool,
    size: (i64, i64),
) -> WindowSizeAction {
    if !floating {
        // Tiled: the compositor owns the size; keep the remembered floating one.
        return WindowSizeAction::None;
    }
    match prev {
        Some((true, pw, ph)) => {
            // Still floating: a new size is a resize to remember, unless it is
            // just the saved size our own enforcement asked for.
            if (pw, ph) != size && saved != Some(size) {
                WindowSizeAction::Remember(size.0, size.1)
            } else {
                WindowSizeAction::None
            }
        }
        // Opened, shown, or just floated: restore the remembered size if any;
        // with none yet, adopt the size the window got while floating.
        _ => match saved {
            Some(s) if s != size => WindowSizeAction::Enforce(s.0, s.1),
            Some(_) => WindowSizeAction::None,
            None => WindowSizeAction::Remember(size.0, size.1),
        },
    }
}

/// Short, gentle completion chime played when a pomodoro finishes.
#[cfg(target_os = "linux")]
const POMODORO_SOUND: &str = "/usr/share/sounds/freedesktop/stereo/complete.oga";

/// Play the pomodoro completion sound detached, trying the usual desktop
/// audio players in turn. Errors (no audio server/player) stay quiet so the
/// timer and notification are unaffected.
#[cfg(target_os = "linux")]
fn play_pomodoro_sound() {
    if !std::path::Path::new(POMODORO_SOUND).is_file() {
        return;
    }
    std::thread::spawn(|| {
        use std::process::{Command, Stdio};
        let run = |program: &str, args: &[&str]| {
            Command::new(program)
                .args(args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        };
        // A little below full scale so the chime stays subtle.
        if run(
            "paplay",
            &[
                "--volume=48000",
                "--client-name=Task Time Tracker",
                POMODORO_SOUND,
            ],
        ) {
            return;
        }
        if run("pw-play", &["--volume=0.68", POMODORO_SOUND]) {
            return;
        }
        let _ = run("mpv", &["--no-video", "--volume=65", POMODORO_SOUND]);
    });
}

/// Send a desktop notification about a finished pomodoro, auto-dismissed after
/// ten seconds. Runs detached so the UI thread never waits on the daemon.
fn notify(summary: &str, body: &str, glyph: &str) {
    #[cfg(target_os = "linux")]
    {
        let summary = summary.to_owned();
        let body = body.to_owned();
        let glyph = glyph.to_owned();
        std::thread::spawn(move || {
            use std::process::{Command, Stdio};
            let sent = Command::new("omarchy")
                .args([
                    "notification",
                    "send",
                    "--app-name",
                    "Task Time Tracker",
                    "--transient",
                    "-t",
                    "10000",
                    "-g",
                    &glyph,
                    &summary,
                    &body,
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !sent {
                let _ = Command::new("notify-send")
                    .args([
                        "--app-name=Task Time Tracker",
                        "-u",
                        "low",
                        "-t",
                        "10000",
                        &summary,
                        &body,
                    ])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        });
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (summary, body, glyph);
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
            log_editor: None,
            entry_delete: None,
            task_delete: None,
            adding_project: false,
            archived_open: false,
            stats_hidden: BTreeSet::new(),
            stats_filter_open: false,
            focus_project: false,
            focus_rename: false,
            focus_sub: false,
            pomodoro: None,
            pomodoro_overrun: false,
            pomodoro_prompt: None,
            last_pomodoro_mins: DEFAULT_MINS,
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
            #[cfg(windows)]
            tray_was_paused: false,
            #[cfg(target_os = "linux")]
            ipc_rx: None,
            #[cfg(target_os = "linux")]
            theme_rx: None,
            #[cfg(target_os = "linux")]
            power_rx: None,
            #[cfg(target_os = "linux")]
            state_path: dir.join("state/state.json"),
            #[cfg(target_os = "linux")]
            idle_since: None,
            #[cfg(target_os = "linux")]
            window_size_saved: None,
            #[cfg(target_os = "linux")]
            window_obs: None,
            #[cfg(target_os = "linux")]
            window_size_checked: None,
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

    #[test]
    fn open_add_project_switches_to_track_and_focuses_form() {
        let (mut app, dir) = test_app("add-project");
        app.tab = Tab::Stats;
        app.new_project = "old text".to_owned();
        app.open_add_project();
        assert!(app.tab == Tab::Track);
        assert!(app.adding_project);
        assert!(app.focus_project);
        assert!(app.new_project.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn stats_filter_excludes_projects_and_persists() {
        let (mut app, dir) = test_app("stats-filter");
        app.add_task("Alpha", None);
        app.add_task("Beta", None);
        let a = app.db.tasks[0].id;
        let b = app.db.tasks[1].id;
        app.add_task("Sub", Some(a));
        let s = app.db.tasks[2].id;
        let day = today();
        let noon = Local
            .from_local_datetime(&day.and_hms_opt(12, 0, 0).unwrap())
            .single()
            .unwrap()
            .timestamp();
        for (task_id, start, secs) in [(a, noon, 1000), (s, noon + 10, 500), (b, noon + 20, 2000)] {
            let id = app.db.alloc_id();
            app.db.entries.push(TimeEntry {
                id,
                task_id,
                start,
                end: Some(start + secs),
                paused_at: None,
                paused_secs: 0,
            });
        }
        let now = noon + 10_000;
        assert_eq!(app.stats_day_total(day, now), 3500);
        assert!(app.project_stats_visible(a));
        assert!(app.project_stats_visible(b));

        app.set_project_stats_visible(a, false);
        assert!(!app.project_stats_visible(a));
        assert_eq!(app.stats_day_total(day, now), 2000);
        let file = crate::store::stats_hidden_path(&app.data_path);
        assert_eq!(
            crate::store::load_stats_hidden(&file)
                .into_iter()
                .collect::<Vec<_>>(),
            vec![a]
        );

        app.set_project_stats_visible(b, false);
        assert_eq!(app.stats_day_total(day, now), 0);
        assert_eq!(app.stats_streak(now), 0);
        app.set_project_stats_visible(a, true);
        assert_eq!(app.stats_day_total(day, now), 1500);
        app.show_all_stats_projects();
        assert_eq!(app.stats_day_total(day, now), 3500);
        assert!(crate::store::load_stats_hidden(&file).is_empty());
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
        assert_eq!(app.active_task_id(), Some(a));
        let st = bar_state(&app);
        assert!(st.running);
        assert!(!st.paused);
        assert_eq!(st.task.as_deref(), Some("A"));
        assert!(st.started_at.is_some());
        assert_eq!(st.elapsed_secs, Some(0));

        // Pausing freezes the timer and publishes a paused bar state.
        assert!(app.pause_running());
        assert!(!app.pause_running());
        assert_eq!(app.running_task_id(), None);
        assert_eq!(app.paused_task_id(), Some(a));
        assert_eq!(app.active_task_id(), Some(a));
        let st = bar_state(&app);
        assert!(st.running);
        assert!(st.paused);
        assert_eq!(st.task.as_deref(), Some("A"));
        assert!(st.started_at.is_none());
        assert!(st.elapsed_secs.is_some());

        // Resuming continues the same entry and publishes a ticking state.
        assert!(app.resume_running());
        assert!(!app.resume_running());
        assert_eq!(app.running_task_id(), Some(a));
        assert_eq!(app.paused_task_id(), None);
        let st = bar_state(&app);
        assert!(st.running);
        assert!(!st.paused);
        assert!(st.started_at.is_some());

        // Starting another project stops the first one (even when paused).
        app.pause_running();
        app.start(b);
        assert_eq!(app.running_task_id(), Some(b));
        assert_eq!(app.paused_task_id(), None);
        assert_eq!(app.db.entries.iter().filter(|e| e.is_active()).count(), 1);
        assert_eq!(bar_state(&app).task.as_deref(), Some("B"));

        app.pause_running();
        app.stop_running();
        assert_eq!(app.running_task_id(), None);
        assert_eq!(app.paused_task_id(), None);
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
    fn modal_button_clicks_work_after_a_previous_modal_closed() {
        use eframe::egui::{Event, PointerButton, Pos2, RawInput, Rect, vec2};
        let ctx = egui::Context::default();
        let p = Palette::fallback();
        theme::apply(&ctx, &p);
        let base = || {
            let mut input = RawInput::default();
            input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(520.0, 532.0)));
            input
        };
        let run_modal = |ctx: &egui::Context,
                         input: RawInput,
                         id: &str,
                         rect: &mut Rect,
                         clicked: &mut bool| {
            let out = ctx.run_ui(input, |ui| {
                let ctx = ui.ctx().clone();
                app_modal(&ctx, &p, id, |ui| {
                    ui.set_width(180.0);
                    let r = primary_button(ui, &p, "Start", 0.0);
                    *rect = r.rect;
                    if r.clicked() {
                        *clicked = true;
                    }
                });
            });
            out.drop_without_applying_deltas();
        };
        let mut rect = Rect::NOTHING;
        let mut clicked = false;
        // Use one modal (like the Add entry dialog), close it, then open a
        // second one (like the Pomodoro prompt) and click its button.
        run_modal(&ctx, base(), "entry-editor-dialog", &mut rect, &mut clicked);
        let mut out = ctx.run_pass(base(), |_| {});
        out.textures_delta.clear();
        let mut out = ctx.run_pass(base(), |_| {});
        out.textures_delta.clear();
        rect = Rect::NOTHING;
        clicked = false;
        run_modal(
            &ctx,
            base(),
            "pomodoro-prompt-dialog",
            &mut rect,
            &mut clicked,
        );
        // The modal settles at its centered position on the second frame.
        run_modal(
            &ctx,
            base(),
            "pomodoro-prompt-dialog",
            &mut rect,
            &mut clicked,
        );
        let pos = rect.center();
        let mut input = base();
        input.events.push(Event::PointerMoved(pos));
        run_modal(
            &ctx,
            input,
            "pomodoro-prompt-dialog",
            &mut rect,
            &mut clicked,
        );
        let mut input = base();
        input.events.push(Event::PointerMoved(pos));
        input.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        });
        run_modal(
            &ctx,
            input,
            "pomodoro-prompt-dialog",
            &mut rect,
            &mut clicked,
        );
        let mut input = base();
        input.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        });
        run_modal(
            &ctx,
            input,
            "pomodoro-prompt-dialog",
            &mut rect,
            &mut clicked,
        );
        assert!(clicked, "modal button did not receive the click");
    }

    #[test]
    fn power_stop_ends_active_timer_and_pomodoro_at_checkpoint() {
        let (mut app, dir) = test_app("power-stop");
        app.add_task("P", None);
        let pid = app.db.tasks[0].id;
        let start = 1_700_000_000;
        let id = app.db.alloc_id();
        app.db.entries.push(TimeEntry {
            id,
            task_id: pid,
            start,
            end: None,
            paused_at: None,
            paused_secs: 0,
        });
        app.pomodoro = Some(Pomodoro::start(pid, start, 25 * 60));
        let stop = start + 90;
        app.stop_running_at(stop);
        assert_eq!(app.db.entries[0].end, Some(stop));
        assert_eq!(app.db.entries[0].duration_secs(stop + 3600), 90);
        assert!(app.pomodoro.is_none());
        assert!(app.running_task_id().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn step_adjust_clicks_use_five_or_ten_minutes() {
        assert_eq!(step_adjust_delta(true, false, false, 1), 300);
        assert_eq!(step_adjust_delta(true, false, false, -1), -300);
        assert_eq!(step_adjust_delta(true, false, true, 1), 600);
        assert_eq!(step_adjust_delta(true, false, true, -1), -600);
        assert_eq!(step_adjust_delta(false, true, false, 1), 600);
        assert_eq!(step_adjust_delta(false, true, false, -1), -600);
        assert_eq!(step_adjust_delta(false, false, true, 1), 0);
        assert_eq!(step_adjust_delta(false, false, false, 1), 0);
    }

    #[test]
    fn adjust_running_timer_adds_and_subtracts_time() {
        let (mut app, dir) = test_app("adjust");
        app.add_task("Focus", None);
        let task_id = app.db.tasks[0].id;
        let now = now_ts();
        let entry_id = app.db.alloc_id();
        app.db.entries.push(TimeEntry {
            id: entry_id,
            task_id,
            start: now - 100,
            end: None,
            paused_at: None,
            paused_secs: 0,
        });
        // Pause at `now` so the elapsed duration stays deterministic.
        assert!(app.db.entries[0].pause_at(now));
        assert_eq!(app.active_secs(now), Some(100));
        assert_eq!(app.active_secs(now + 50), Some(100));

        // One 5-minute step, plus the ten-minute jump.
        assert!(app.adjust_running(ADJUST_STEP_SECS));
        assert_eq!(app.active_secs(now), Some(400));
        assert_eq!(app.db.entries[0].start, now - 400);
        #[cfg(target_os = "linux")]
        {
            let st = bar_state(&app);
            assert!(st.paused);
            assert_eq!(st.elapsed_secs, Some(400));
        }
        assert!(app.adjust_running(2 * ADJUST_STEP_SECS));
        assert_eq!(app.active_secs(now), Some(1000));

        // Subtracting reaches zero and then becomes a no-op.
        assert!(app.adjust_running(-ADJUST_STEP_SECS));
        assert_eq!(app.active_secs(now), Some(700));
        assert!(app.adjust_running(-ADJUST_STEP_SECS));
        assert_eq!(app.active_secs(now), Some(400));
        assert!(app.adjust_running(-ADJUST_STEP_SECS));
        assert_eq!(app.active_secs(now), Some(100));
        assert!(app.adjust_running(-ADJUST_STEP_SECS));
        assert_eq!(app.active_secs(now), Some(0));
        assert!(!app.adjust_running(-ADJUST_STEP_SECS));

        // Adding again, then stopping, keeps the recorded start and end in
        // agreement with the adjusted duration across a reload.
        assert!(app.adjust_running(ADJUST_STEP_SECS));
        assert_eq!(app.active_secs(now), Some(300));
        app.stop_running();
        let reloaded = Db::load(&app.data_path);
        let saved = reloaded.entries.iter().find(|e| e.id == entry_id).unwrap();
        assert_eq!(saved.start, now - 300);
        assert_eq!(saved.end, Some(now));
        assert_eq!(saved.duration_secs(now + 9999), 300);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn idle_state_publishes_reminder_projects() {
        let (mut app, dir) = test_app("idle-reminder");
        app.add_task("Alpha", None);
        let pid = app.db.tasks[0].id;
        app.add_task("Sub", Some(pid));
        app.add_task("Beta", None);
        app.add_task("Old", None);
        let old = app.db.tasks[3].id;
        app.set_archived(old, true);

        // Tracked at different times: recent order is most recent first.
        let base = now_ts();
        let sub = app.subtasks(pid)[0].id;
        let beta = app.db.tasks[2].id;
        for (task_id, end) in [
            (pid, base - 500),
            (sub, base - 100),
            (old, base - 10),
            (beta, base - 300),
        ] {
            let eid = app.db.alloc_id();
            app.db.entries.push(TimeEntry {
                id: eid,
                task_id,
                start: end - 60,
                end: Some(end),
                paused_at: None,
                paused_secs: 0,
            });
        }

        app.sync_bar_state();
        let st = bar_state(&app);
        assert!(!st.running);
        assert!(st.paused == false);
        let first = st.idle_since.expect("idle start is published");
        let ids: Vec<u64> = st.projects.iter().map(|p| p.id).collect();
        assert!(ids.contains(&pid));
        assert!(!ids.contains(&old));
        let parent = st.projects.iter().find(|p| p.id == pid).unwrap();
        assert!(!parent.sub);
        assert!(parent.color.as_deref().is_some_and(|c| c.starts_with('#')));
        assert!(st.projects.iter().any(|p| p.sub && p.name == "Sub"));
        let recent: Vec<u64> = st.recent.iter().map(|p| p.id).collect();
        assert_eq!(recent, vec![sub, beta, pid]);
        assert!(st.recent[0].sub);
        assert!(!recent.contains(&old));

        // Re-syncing during the same idle stretch keeps its start time.
        app.sync_bar_state();
        assert_eq!(bar_state(&app).idle_since, Some(first));

        // Starting a timer clears the idle fields; stopping begins a new one.
        app.start(pid);
        let st = bar_state(&app);
        assert!(st.running);
        assert!(st.idle_since.is_none());
        assert!(st.projects.is_empty());
        app.stop_running();
        let st = bar_state(&app);
        assert!(!st.running);
        assert!(st.idle_since.is_some());
        assert!(st.projects.iter().any(|p| p.id == pid));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn floating_window_size_remembers_and_restores() {
        use WindowSizeAction::{Enforce, None as Skip, Remember};
        // Tiled sizes are ignored, even when the window previously floated.
        assert_eq!(
            window_size_action(Some((520, 532)), Some((true, 520, 532)), false, (1536, 840)),
            Skip
        );
        // First ever floating observation is adopted.
        assert_eq!(
            window_size_action(None, None, true, (760, 640)),
            Remember(760, 640)
        );
        // A saved size is restored whenever the window opens or floats again.
        assert_eq!(
            window_size_action(Some((520, 532)), None, true, (760, 640)),
            Enforce(520, 532)
        );
        assert_eq!(
            window_size_action(Some((520, 532)), Some((false, 1536, 840)), true, (760, 640)),
            Enforce(520, 532)
        );
        // Same size needs no work.
        assert_eq!(
            window_size_action(Some((520, 532)), None, true, (520, 532)),
            Skip
        );
        assert_eq!(
            window_size_action(Some((520, 532)), Some((false, 1536, 840)), true, (520, 532)),
            Skip
        );
        // Resizing while floating updates the remembered size.
        assert_eq!(
            window_size_action(Some((520, 532)), Some((true, 520, 532)), true, (600, 700)),
            Remember(600, 700)
        );
        // The resize our own enforcement triggered is not re-saved or fought.
        assert_eq!(
            window_size_action(Some((520, 532)), Some((true, 760, 640)), true, (520, 532)),
            Skip
        );
        // Floating for the first time with no saved size adopts that size.
        assert_eq!(
            window_size_action(None, Some((false, 1536, 840)), true, (700, 600)),
            Remember(700, 600)
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn pomodoro_completion_notifies_and_keeps_tracking() {
        let (mut app, dir) = test_app("pomodoro");
        app.add_task("P", None);
        let pid = app.db.tasks[0].id;
        let focus = 20 * 60;
        app.start_pomodoro(pid, focus);
        let p = app.pomodoro.expect("pomodoro running");
        assert_eq!(p.total_secs, focus);
        // The project is tracked right away and the bar sees the target.
        assert_eq!(app.running_task_id(), Some(pid));
        let st = bar_state(&app);
        assert!(st.running);
        let bp = st.pomodoro.expect("bar pomodoro");
        assert_eq!(bp.task, "P");
        assert!(bp.ends_at.is_some());

        // Not done yet.
        assert!(app.advance_pomodoro(p.ends_at - 1).is_empty());
        assert!(app.pomodoro.is_some());

        // At the mark the target clears and only the completion event fires:
        // the entry stays active and keeps counting across the boundary.
        let events = app.advance_pomodoro(p.ends_at);
        assert_eq!(events, vec![PomodoroEvent::Completed { task_id: pid }]);
        assert!(app.pomodoro.is_none());
        assert!(app.pomodoro_overrun);
        let entry = app.db.entries.last().unwrap();
        assert_eq!(entry.end, None);
        assert!(entry.is_running());
        assert_eq!(app.running_task_id(), Some(pid));
        assert_eq!(app.active_secs(p.ends_at), Some(focus));
        assert_eq!(app.active_secs(p.ends_at + 30), Some(focus + 30));
        let st = bar_state(&app);
        assert!(st.running);
        assert!(st.pomodoro.is_none());
        assert!(st.pomodoro_overrun);
        assert!(st.elapsed_secs.is_some());
        // Advancing again is a no-op once the target is gone.
        assert!(app.advance_pomodoro(p.ends_at + 30).is_empty());

        // The timer still stops normally afterwards.
        app.stop_running();
        assert!(app.running_task_id().is_none());
        assert!(!app.pomodoro_overrun);
        assert!(!bar_state(&app).pomodoro_overrun);
        assert!(app.db.entries.last().unwrap().end.is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn pomodoro_pauses_resumes_and_cancels_with_timer() {
        let (mut app, dir) = test_app("pomodoro-pause");
        app.add_task("P", None);
        let pid = app.db.tasks[0].id;
        app.add_task("Q", None);
        let qid = app.db.tasks[1].id;
        let focus = 25 * 60;

        app.start_pomodoro(pid, focus);
        assert!(app.pause_running());
        let paused = app.pomodoro.unwrap();
        assert!(paused.is_paused());
        let left = paused.paused_left.unwrap();
        assert!(left > focus - 10 && left <= focus);
        let st = bar_state(&app);
        assert!(st.paused);
        let bp = st.pomodoro.unwrap();
        assert!(bp.paused && bp.ends_at.is_none() && bp.remaining_secs == left);

        // A paused pomodoro never expires on its own.
        assert!(app.advance_pomodoro(now_ts() + 10_000).is_empty());

        // Resuming re-arms the countdown with the saved time left.
        assert!(app.resume_running());
        let resumed = app.pomodoro.unwrap();
        assert!(!resumed.is_paused());
        let slack = (resumed.ends_at - left - now_ts()).abs();
        assert!(slack <= 2, "countdown re-armed near now, off by {slack}s");

        // Stopping the timer cancels the pomodoro.
        app.stop_running();
        assert!(app.pomodoro.is_none());
        assert!(app.running_task_id().is_none());

        // Reaching the mark leaves the timer running and clears the target.
        app.start_pomodoro(pid, focus);
        let ends = app.pomodoro.unwrap().ends_at;
        assert_eq!(
            app.advance_pomodoro(ends),
            vec![PomodoroEvent::Completed { task_id: pid }]
        );
        assert!(app.pomodoro.is_none());
        assert_eq!(app.running_task_id(), Some(pid));

        // Starting another timer replaces the target; archiving cancels it.
        app.start_pomodoro(pid, focus);
        app.start(qid);
        assert!(app.pomodoro.is_none());
        assert_eq!(app.running_task_id(), Some(qid));

        app.start_pomodoro(qid, focus);
        app.set_archived(qid, true);
        assert!(app.pomodoro.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pomodoro_prompt_validates_minutes_and_remembers_them() {
        let (mut app, dir) = test_app("pomodoro-prompt");
        app.add_task("P", None);
        let pid = app.db.tasks[0].id;

        app.open_pomodoro_prompt(pid);
        let prompt = app.pomodoro_prompt.as_ref().unwrap();
        assert_eq!(prompt.task_id, pid);
        assert_eq!(prompt.minutes, "25");

        for bad in ["", "abc", "0", "181", "10.5"] {
            app.pomodoro_prompt.as_mut().unwrap().minutes = bad.to_owned();
            assert!(!app.submit_pomodoro_prompt(), "{bad:?} must be rejected");
            let prompt = app.pomodoro_prompt.as_ref().unwrap();
            assert!(prompt.error.is_some());
            assert!(app.pomodoro.is_none());
            assert!(app.running_task_id().is_none());
        }

        // A valid custom length starts tracking with that countdown.
        app.pomodoro_prompt.as_mut().unwrap().minutes = " 10 ".to_owned();
        assert!(app.submit_pomodoro_prompt());
        assert!(app.pomodoro_prompt.is_none());
        let p = app.pomodoro.unwrap();
        assert_eq!(p.total_secs, 10 * 60);
        assert_eq!(app.running_task_id(), Some(pid));

        // The next prompt is prefilled with the last used length.
        app.stop_running();
        app.open_pomodoro_prompt(pid);
        assert_eq!(app.pomodoro_prompt.as_ref().unwrap().minutes, "10");
        app.pomodoro_prompt.as_mut().unwrap().minutes = "180".to_owned();
        assert!(app.submit_pomodoro_prompt());
        assert_eq!(app.pomodoro.unwrap().total_secs, 180 * 60);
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
    fn add_edit_and_remove_log_entries() {
        let (mut app, dir) = test_app("log-edit");
        app.add_task("P", None);
        let pid = app.db.tasks[0].id;
        app.add_task("S", Some(pid));
        let sid = app.db.tasks[1].id;
        let now = now_ts();
        let start = now - 7200;
        let end = now - 3600;

        app.save_log_entry(None, sid, start, Some(end)).unwrap();
        assert_eq!(app.db.entries.len(), 1);
        let entry_id = app.db.entries[0].id;
        assert_eq!(app.db.entries[0].task_id, sid);

        // Invalid edits are rejected without touching the log.
        assert!(app.save_log_entry(None, pid, end, Some(start)).is_err());
        assert!(
            app.save_log_entry(None, pid, now + 600, Some(now + 1200))
                .is_err()
        );
        assert!(app.save_log_entry(None, 9999, start, Some(end)).is_err());
        assert!(
            app.save_log_entry(Some(entry_id), pid, start, None)
                .is_err()
        );
        assert_eq!(app.db.entries.len(), 1);

        // Edit the project, start and end, and check the file was updated.
        let new_start = now - 5400;
        let new_end = now - 1800;
        app.save_log_entry(Some(entry_id), pid, new_start, Some(new_end))
            .unwrap();
        let saved = &app.db.entries[0];
        assert_eq!(saved.task_id, pid);
        assert_eq!(saved.start, new_start);
        assert_eq!(saved.end, Some(new_end));
        let reloaded = Db::load(&app.data_path);
        assert_eq!(reloaded.entries.len(), 1);
        assert_eq!(reloaded.entries[0].task_id, pid);
        assert_eq!(reloaded.entries[0].start, new_start);
        assert_eq!(reloaded.entries[0].end, Some(new_end));

        assert!(app.delete_log_entry(entry_id));
        assert!(!app.delete_log_entry(entry_id));
        assert!(Db::load(&app.data_path).entries.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn running_entry_can_be_retimed_and_removed_with_bar_state() {
        let (mut app, dir) = test_app("log-running");
        app.add_task("P", None);
        let pid = app.db.tasks[0].id;
        app.add_task("S", Some(pid));
        let sid = app.db.tasks[1].id;
        app.start(pid);
        let entry_id = app.db.entries[0].id;
        assert!(bar_state(&app).running);

        // Retiming/reassigning a running entry keeps it running.
        let new_start = app.db.entries[0].start - 60;
        app.save_log_entry(Some(entry_id), sid, new_start, None)
            .unwrap();
        assert!(app.db.entries[0].is_running());
        assert_eq!(app.db.entries[0].task_id, sid);
        let st = bar_state(&app);
        assert!(st.running);
        assert_eq!(st.task.as_deref(), Some("S"));

        // Removing the running entry stops it on the bar immediately.
        assert!(app.delete_log_entry(entry_id));
        assert!(!bar_state(&app).running);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn paused_time_is_excluded_and_survives_reload() {
        let (mut app, dir) = test_app("pause-duration");
        app.add_task("P", None);
        let pid = app.db.tasks[0].id;
        app.start(pid);
        let now = now_ts();
        app.db.entries[0].start = now - 100;
        assert!(app.pause_running());
        assert_eq!(app.active_secs(now), Some(100));
        // Simulate a 40-second pause, then resume and stop right away.
        app.db.entries[0].paused_at = Some(now - 40);
        assert!(app.resume_running());
        assert_eq!(app.db.entries[0].paused_secs, 40);
        app.stop_running();
        assert!(!app.db.entries[0].is_active());
        assert_eq!(app.db.entries[0].duration_secs(now), 60);
        let reloaded = Db::load(&app.data_path);
        assert_eq!(reloaded.entries[0].duration_secs(now), 60);
        assert_eq!(reloaded.entries[0].paused_secs, 40);
        assert!(!bar_state(&app).running);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn editing_paused_entry_keeps_it_paused() {
        let (mut app, dir) = test_app("edit-paused");
        app.add_task("P", None);
        let pid = app.db.tasks[0].id;
        app.start(pid);
        app.pause_running();
        let id = app.db.entries[0].id;
        app.open_edit_entry(id);
        let editor = app.log_editor.as_ref().unwrap();
        assert!(editor.running);
        assert!(editor.paused);
        let start = app.db.entries[0].start - 60;
        app.save_log_entry(Some(id), pid, start, None).unwrap();
        assert!(app.db.entries[0].is_paused());
        assert_eq!(bar_state(&app).paused, true);
        app.log_editor = None;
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
                paused_at: None,
                paused_secs: 0,
            });
        };
        entry(pid, t0, 3600);
        entry(sid, t0 + 10, 1800);
        entry(qid, t0 + 20, 7200);
        entry(pid, y0, 7200);

        let now = t0 + 90_000;
        assert_eq!(app.task_secs_on_day(pid, day, now), 3600);
        assert_eq!(app.combined_secs_on_day(pid, day, now), 5400);
        assert_eq!(app.combined_range_secs(pid, day, day, now), 5400);
        assert_eq!(app.combined_range_secs(pid, day1, day, now), 12_600);
        assert_eq!(app.day_total(day, now), 12_600);
        assert_eq!(app.day_total(day1, now), 7200);
        assert_eq!(app.sessions_on_day(pid, day), 1);
        assert_eq!(app.combined_avg_per_day(pid, now), 6300);
        assert_eq!(app.stats_streak(now), 2);

        // Running entries count live time.
        let start = t0 + 100;
        app.db.entries.push(TimeEntry {
            id: 99,
            task_id: qid,
            start,
            end: None,
            paused_at: None,
            paused_secs: 0,
        });
        assert_eq!(app.day_total(day, start + 30), 12_600 + 30);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reorder_projects_and_sort_subtasks() {
        let (mut app, dir) = test_app("reorder");
        app.add_task("Charlie", None);
        app.add_task("Alpha", None);
        app.add_task("Bravo", None);
        let c = app.db.tasks[0].id;
        let a = app.db.tasks[1].id;
        let b = app.db.tasks[2].id;

        app.add_task("Zeta", Some(a));
        app.add_task("Beta", Some(a));
        let sz = app.db.tasks[3].id;
        let sb = app.db.tasks[4].id;

        // Track preserves custom order rather than sorting by id.
        let names = |app: &TrackerApp| -> Vec<String> {
            app.active_projects().into_iter().map(|t| t.name).collect()
        };
        assert_eq!(names(&app), vec!["Charlie", "Alpha", "Bravo"]);

        // Dragging Bravo to top (before Charlie).
        assert!(app.reorder_task(b, c, false));
        assert_eq!(names(&app), vec!["Bravo", "Charlie", "Alpha"]);

        // Cannot reorder across different parents (subtask onto top-level project).
        assert!(!app.reorder_task(sb, c, false));

        // Subtask reordering, then the right-click "sort subtasks" (A → Z).
        assert!(app.reorder_task(sb, sz, false));
        let sub_names = |app: &TrackerApp| -> Vec<String> {
            app.subtasks(a).into_iter().map(|t| t.name).collect()
        };
        assert_eq!(sub_names(&app), vec!["Beta", "Zeta"]);
        assert!(app.reorder_task(sb, sz, true));
        assert_eq!(sub_names(&app), vec!["Zeta", "Beta"]);
        app.sort_subtasks_by_name(a);
        assert_eq!(sub_names(&app), vec!["Beta", "Zeta"]);

        // Order and subtask sort survive a reload from disk.
        let reloaded = Db::load(&app.data_path);
        let mut reloaded_app = app;
        reloaded_app.db = reloaded;
        assert_eq!(
            reloaded_app
                .active_projects()
                .into_iter()
                .map(|t| t.name)
                .collect::<Vec<_>>(),
            vec!["Bravo", "Charlie", "Alpha"]
        );
        let alpha_id = reloaded_app
            .db
            .tasks
            .iter()
            .find(|t| t.name == "Alpha")
            .unwrap()
            .id;
        let subs: Vec<String> = reloaded_app
            .subtasks(alpha_id)
            .into_iter()
            .map(|t| t.name)
            .collect();
        assert_eq!(subs, vec!["Beta", "Zeta"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
