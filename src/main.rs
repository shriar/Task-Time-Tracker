#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[cfg(target_os = "linux")]
mod hypr;
#[cfg(target_os = "linux")]
mod ipc;
mod model;
mod pomodoro;
#[cfg(target_os = "linux")]
mod power;
#[cfg(target_os = "linux")]
mod state;
mod store;
mod theme;
#[cfg(windows)]
mod tray;
mod ui_graph;
mod ui_history;
mod ui_kit;
#[cfg(windows)]
mod ui_mini;
mod ui_today;

use app::TrackerApp;

#[cfg(target_os = "linux")]
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    #[cfg(target_os = "linux")]
    if handle_cli() {
        return;
    }
    run_gui();
}

/// Headless commands that need no display: `open` (default), `stop`, `quit`,
/// `status`, `--help`, `--version`. Returns true when the process is done and
/// should not start a window.
#[cfg(target_os = "linux")]
fn handle_cli() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("--help") | Some("-h") => {
            print_help();
            true
        }
        Some("--version") | Some("-V") => {
            println!("task-time-tracker {VERSION}");
            true
        }
        Some("status") => {
            print_status(args.iter().any(|a| a == "--json"));
            true
        }
        Some("pause") => {
            pause_timer();
            true
        }
        Some("resume") => {
            resume_timer();
            true
        }
        Some("stop") => {
            stop_timer();
            true
        }
        Some("log") => {
            log_entry();
            true
        }
        Some("start") => {
            let Some(id) = args.get(1).and_then(|a| a.parse::<u64>().ok()) else {
                eprintln!("task-time-tracker: start needs a project id\n");
                print_help();
                std::process::exit(2);
            };
            start_timer(id);
            true
        }
        Some("pomodoro") => {
            let id = args.get(1).and_then(|a| a.parse::<u64>().ok());
            let mins = match args.get(2) {
                Some(m) => m.parse::<u32>().ok(),
                None => Some(crate::pomodoro::DEFAULT_MINS),
            };
            let (Some(id), Some(mins)) = (id, mins) else {
                eprintln!("task-time-tracker: usage: task-time-tracker pomodoro <id> [minutes]\n");
                print_help();
                std::process::exit(2);
            };
            if !(crate::pomodoro::MIN_MINS..=crate::pomodoro::MAX_MINS).contains(&mins) {
                eprintln!(
                    "task-time-tracker: pomodoro minutes must be {} to {}\n",
                    crate::pomodoro::MIN_MINS,
                    crate::pomodoro::MAX_MINS
                );
                std::process::exit(2);
            }
            pomodoro_timer(id, mins);
            true
        }
        Some("quit") => {
            let _ = ipc::send("quit");
            true
        }
        Some("open") | None => {
            // Ask the running window to come forward; if nobody answers,
            // fall through and start it.
            ipc::send("show").is_ok()
        }
        Some(other) => {
            eprintln!("task-time-tracker: unknown command '{other}'\n");
            print_help();
            std::process::exit(2);
        }
    }
}

#[cfg(target_os = "linux")]
fn print_help() {
    println!(
        "Task Time Tracker {VERSION}

Usage:
  task-time-tracker [open]       Show the timer window (default)
  task-time-tracker pause        Pause the running timer
  task-time-tracker resume       Resume a paused timer
  task-time-tracker stop         Stop the running or paused timer
  task-time-tracker pomodoro <id> [minutes]
                                 Start a pomodoro countdown on a project (default 25 minutes)
  task-time-tracker start <id>   Start a timer for a project (bar reminder)
  task-time-tracker log          Open the Log tab with the Add entry dialog
  task-time-tracker quit         Quit the running app (stops its timer)
  task-time-tracker status [--json]
                                 Print the running timer and today's total
  task-time-tracker --version
  task-time-tracker --help

Shortcuts in the window:
  1-3                            Projects / Log / Stats
  Ctrl+Q                         Quit (asks first while a timer runs)
  Ctrl+H                         Hide the window; a running timer keeps counting
  ? or F1                        Keyboard shortcuts
  Esc                            Close a dialog or help

The running timer is shown in the Omarchy bar (widget: shriar.task-timer).
Click the bar timer for Pause/Resume, Stop and Open; closing the window hides
the app while an active timer keeps counting (or stays paused). After five
minutes with no timer the bar offers a small reminder to start a project or
log time."
    );
}

/// Start a timer from the bar reminder, launching the app if it isn't open.
#[cfg(target_os = "linux")]
fn start_timer(id: u64) {
    if ipc::send(&format!("start {id}")).is_ok_and(|reply| reply == "ok") {
        return;
    }
    spawn_with_autostart(&format!("start:{id}"));
}

/// Start a pomodoro on a project, launching the app if needed.
#[cfg(target_os = "linux")]
fn pomodoro_timer(id: u64, mins: u32) {
    if ipc::send(&format!("pomodoro {id} {mins}")).is_ok_and(|reply| reply == "ok") {
        return;
    }
    spawn_with_autostart(&format!("pomodoro:{id}:{mins}"));
}

/// Open the tracker with the Add entry dialog, launching it if needed.
#[cfg(target_os = "linux")]
fn log_entry() {
    if ipc::send("log").is_ok_and(|reply| reply == "ok") {
        return;
    }
    spawn_with_autostart("log");
}

/// Launch this executable detached with an initial action for `TrackerApp::new`.
#[cfg(target_os = "linux")]
fn spawn_with_autostart(spec: &str) {
    use std::process::{Command, Stdio};
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let _ = Command::new(exe)
        .env("TASK_TIME_TRACKER_AUTOSTART", spec)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

#[cfg(target_os = "linux")]
fn publish_bar_state(db: &store::Db) {
    let now = model::now_ts();
    let st = match db.entries.iter().find(|e| e.is_active()) {
        Some(entry) => {
            let name = db
                .tasks
                .iter()
                .find(|t| t.id == entry.task_id)
                .map(|t| t.name.clone())
                .unwrap_or_else(|| "(deleted)".to_owned());
            if entry.is_paused() {
                state::BarState::paused(name, entry.task_id, entry.duration_secs(now))
            } else {
                state::BarState::running_with_elapsed(
                    name,
                    entry.task_id,
                    now,
                    entry.duration_secs(now),
                )
            }
        }
        None => state::BarState::idle(),
    };
    if let Err(err) = state::write_state(&st) {
        eprintln!("task-time-tracker: could not update bar state: {err}");
    }
}

#[cfg(target_os = "linux")]
fn pause_timer() {
    if ipc::send("pause").is_ok() {
        return;
    }
    // No window open: pause whatever active timer the data file still has.
    let path = store::data_path();
    let mut db = store::Db::load(&path);
    let now = model::now_ts();
    let mut changed = false;
    for entry in db.entries.iter_mut().filter(|e| e.is_running()) {
        changed |= entry.pause_at(now);
    }
    if changed {
        db.save(&path);
    }
    publish_bar_state(&db);
}

#[cfg(target_os = "linux")]
fn resume_timer() {
    if ipc::send("resume").is_ok() {
        return;
    }
    let path = store::data_path();
    let mut db = store::Db::load(&path);
    let now = model::now_ts();
    let mut changed = false;
    for entry in db.entries.iter_mut().filter(|e| e.is_paused()) {
        changed |= entry.resume_at(now);
    }
    if changed {
        db.save(&path);
    }
    publish_bar_state(&db);
}

#[cfg(target_os = "linux")]
fn stop_timer() {
    if ipc::send("stop").is_ok() {
        return;
    }
    // No window open: stop whatever active timer the data file still has.
    let path = store::data_path();
    let mut db = store::Db::load(&path);
    let now = model::now_ts();
    let mut stopped = false;
    for entry in db.entries.iter_mut().filter(|e| e.is_active()) {
        stopped |= entry.stop_at(now);
    }
    if stopped {
        db.save(&path);
    }
    publish_bar_state(&db);
}

#[cfg(target_os = "linux")]
fn print_status(json: bool) {
    let db = store::Db::load(&store::data_path());
    let now = model::now_ts();
    let today = model::today();
    let today_secs: i64 = db
        .entries
        .iter()
        .filter(|e| model::day_of(e.start) == today)
        .map(|e| e.duration_secs(now))
        .sum();
    let active = db.entries.iter().find(|e| e.is_active());
    let task = active.map(|e| {
        db.tasks
            .iter()
            .find(|t| t.id == e.task_id)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| "(deleted)".to_owned())
    });
    let elapsed_secs = active.map(|e| e.duration_secs(now));
    let running = active.is_some_and(|e| e.is_running());
    let paused = active.is_some_and(|e| e.is_paused());

    if json {
        let value = serde_json::json!({
            "running": running,
            "paused": paused,
            "task": task,
            "elapsedSecs": elapsed_secs,
            "todaySecs": today_secs,
        });
        match serde_json::to_string_pretty(&value) {
            Ok(text) => println!("{text}"),
            Err(err) => eprintln!("task-time-tracker: {err}"),
        }
    } else {
        match (&task, elapsed_secs, paused) {
            (Some(name), Some(secs), true) => {
                println!("Paused: {name}  ({})", model::format_hms(secs));
            }
            (Some(name), Some(secs), false) => {
                println!("Running: {name}  ({})", model::format_hms(secs));
            }
            _ => println!("No timer running"),
        }
        println!("Today: {}", model::format_hm(today_secs));
    }
}

fn run_gui() {
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Task Time Tracker")
        .with_app_id("task-time-tracker")
        .with_inner_size([760.0, 640.0])
        .with_min_inner_size([520.0, 420.0]);
    #[cfg(target_os = "linux")]
    let viewport = match store::load_window_size() {
        Some((width, height)) => viewport.with_inner_size([width as f32, height as f32]),
        None => viewport,
    };
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let _ = eframe::run_native(
        "Task Time Tracker",
        options,
        Box::new(|cc| Ok(Box::new(TrackerApp::new(cc)))),
    );
}
