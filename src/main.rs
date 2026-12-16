#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[cfg(target_os = "linux")]
mod hypr;
#[cfg(target_os = "linux")]
mod ipc;
mod model;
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
mod ui_projects;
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
        Some("stop") => {
            stop_timer();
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
  task-time-tracker stop         Stop the running timer
  task-time-tracker quit         Quit the running app (stops its timer)
  task-time-tracker status [--json]
                                 Print the running timer and today's total
  task-time-tracker --version
  task-time-tracker --help

Shortcuts in the window:
  1-4                            Track / Log / Stats / Projects
  Ctrl+Q                         Quit (asks first while a timer runs)
  Ctrl+H                         Hide the window; a running timer keeps counting
  ? or F1                        Keyboard shortcuts
  Esc                            Close a dialog or help

The running timer is shown in the Omarchy bar (widget: shriar.task-timer).
Closing the window hides it; click the bar timer to reopen."
    );
}

#[cfg(target_os = "linux")]
fn stop_timer() {
    if ipc::send("stop").is_ok() {
        return;
    }
    // No window open: stop whatever the data file still has marked running.
    let path = store::data_path();
    let mut db = store::Db::load(&path);
    let now = model::now_ts();
    let mut stopped = false;
    for entry in db.entries.iter_mut().filter(|e| e.is_running()) {
        entry.end = Some(now);
        stopped = true;
    }
    if stopped {
        db.save(&path);
    }
    if let Err(err) = state::write_state(&state::BarState::idle()) {
        eprintln!("task-time-tracker: could not update bar state: {err}");
    }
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
    let running = db.entries.iter().find(|e| e.is_running());
    let task = running.map(|e| {
        db.tasks
            .iter()
            .find(|t| t.id == e.task_id)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| "(deleted)".to_owned())
    });
    let elapsed_secs = running.map(|e| e.duration_secs(now));

    if json {
        let value = serde_json::json!({
            "running": running.is_some(),
            "task": task,
            "elapsedSecs": elapsed_secs,
            "todaySecs": today_secs,
        });
        match serde_json::to_string_pretty(&value) {
            Ok(text) => println!("{text}"),
            Err(err) => eprintln!("task-time-tracker: {err}"),
        }
    } else {
        match (&task, elapsed_secs) {
            (Some(name), Some(secs)) => {
                println!("Running: {name}  ({})", model::format_hms(secs));
            }
            _ => println!("No timer running"),
        }
        println!("Today: {}", model::format_hm(today_secs));
    }
}

fn run_gui() {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Task Time Tracker")
            .with_app_id("task-time-tracker")
            .with_inner_size([760.0, 640.0])
            .with_min_inner_size([520.0, 420.0]),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "Task Time Tracker",
        options,
        Box::new(|cc| Ok(Box::new(TrackerApp::new(cc)))),
    );
}
