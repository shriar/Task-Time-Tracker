# Task Time Tracker

Minimal desktop time tracker in Rust (`eframe`/`egui`) that follows the
desktop theme. One codebase builds for **Omarchy/Linux** and **Windows** with
small platform differences.

![Projects tab on Omarchy](screenshot/track.png)

## Features
- Projects + subtasks on the **Projects** tab — add a project with the minimal **+**
  button, **rename**, **drag-and-drop reorder** by the grip, **complete**,
  **archive**, or delete. **Right-click any project or subtask** for rename,
  archive/complete, and delete options (plus sort subtasks on a project with
  several subtasks). Delete asks first and lists the affected subtasks and
  logged time.
  Archived projects and completed subtasks move to a collapsible **Archived**
  dropdown below the active projects; ongoing projects never appear there.
  Archived items keep their Log & Stats history and can be restored from the
  same right-click menu
- One active timer at a time (starting another auto-stops the current one),
  with **Pause / Resume** and **Stop** from the live row, the top bar, the
  mini timer, and the Omarchy bar timer popup
- Pausing freezes the elapsed time without ending the session; resuming skips
  the paused interval so totals and charts only count tracked time
- **Adjust a live timer**: the **−** and **+** buttons in the top bar timer
  move the tracked time by 5 minutes per click (Shift-click or right-click for
  10 minutes). Adding moves the recorded start earlier so Log and Stats agree;
  subtracting stops at zero. Works while running or paused.
- **Pomodoro** — click the stopwatch button on any project or subtask row to
  pick a countdown length (default 25 minutes, presets 15/25/45/60, any custom
  1–180). The project is tracked while the countdown runs, with Pause /
  Resume and Stop in the top bar. When the countdown reaches 00:00 a quiet
  completion chime plays and a desktop notification **"Pomodoro time is
  completed"** pops up for 10 seconds and vanishes by itself; nothing stops —
  the project simply keeps being tracked as a normal elapsed timer. From the
  CLI: `task-time-tracker pomodoro <id> [minutes]`.
- Live elapsed counter, per-project today + average, progress bars
- **Projects / Log / Stats** tabs, 1-day / 7-day / 30-day charts (Today /
  Last 7 days / Last 30 days), plus a time-by-project pie chart and project
  averages on Stats
- **Choose projects shown in Stats**: the **Projects** button on Stats opens
  a filter panel listing every project; click a project to hide or show it.
  Hidden projects are excluded from the Stats totals, average, best day,
  streak, daily chart, pie, and project averages. **Show all** resets the
  filter, and the choice is remembered across restarts.
- **Log tab**: browse any day, see the per-project breakdown, and **add,
  edit, or remove individual time entries** (project/subtask, start, end)
- **Responsive layout**: rows stay readable down to the minimum window size
  (names never get squeezed out by stats or action buttons)
- Keyboard shortcuts: `1`–`3` tabs, `Ctrl+Q` quit (asks first while a timer
  runs), `Ctrl+H` hide, `?`/`F1` shortcut help, `Esc` close help; right-click
  a Projects row for rename, archive/complete, and delete
- Closing the window hides it (and a running timer keeps counting); quit with
  `Ctrl+Q` or `task-time-tracker quit`
- Quitting or a crash stops a running timer on exit or next start

## Omarchy (Linux)
- **The timer lives in the top bar** (bar widget `shriar.task-timer`):
  a small timer icon with the live `HH:MM:SS` while a timer runs, a paused
  timer glyph with the frozen time while paused, and just the icon when idle.
  Its icon and time are blue normally, green while a Pomodoro countdown is
  still in progress, and red once that Pomodoro time has been crossed while
  tracking continues.
  Clicking it while a timer is active opens a popup with **Pause / Resume**,
  **Stop**, and **Open tracker**; clicking while idle opens a **recent
  projects** popup (most recently tracked first) — pick a project to start
  its normal timer, or press **Open tracker** to open the whole app;
  **right-click** stops the timer. No separate mini-timer window is used on
  Omarchy.
- **Record-time reminder**: after five minutes with no timer running, the bar
  timer opens a small **Record time** popup listing your active projects and
  subtasks. Click one to start its timer, **Log time…** to fill in a manual
  entry, or **×** to close it. The reminder is passive (never takes keyboard
  focus) and stays on screen until a timer starts or you close it.
- **Pomodoro in the bar**: during a pomodoro countdown the timer shows the
  remaining time (click for Pause / Resume, Stop, and Open tracker). When it
  finishes, the bar returns to the normal elapsed timer; tracking never stops.
  The idle reminder stays quiet while any timer is active.

  ![Timer in the Omarchy top bar](screenshot/bar.png)
- **Follows the desktop theme live**: colors come from
  `~/.local/state/omarchy/current/theme/colors.toml` (dark and light themes),
  text size from `shell.toml`'s `base-size` (with the user's own
  `~/.config/omarchy/shell.toml` override), and the app watches for changes.
- **Keeps its floating window size**: resizing the floating window is
  remembered in `window_size.json` next to the data file and restored when the
  app starts, comes back from Hide, or is switched from tiled to floating.
  Tiled sizing is left to the compositor.
- **Stops tracking when you step away**: locking the screen, suspending or
  sleeping the laptop, or shutting down/restarting ends the active timer and
  cancels any running Pomodoro countdown. Time away is never added to the
  project.
- Single instance: launching again (or clicking the bar timer) focuses the
  existing window.

### Install on Omarchy
Requires Rust (`rustup` installs it without sudo: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y`), or `omarchy pkg add rust`.

```bash
./install.sh
```
This builds a release binary and installs:
- `~/.local/bin/task-time-tracker`
- `~/.local/share/applications/task-time-tracker.desktop` (app launcher entry)
- `~/.local/share/icons/hicolor/scalable/apps/task-time-tracker.svg`
- the bar widget in `~/.config/omarchy/plugins/shriar.task-timer/`
- puts the widget on the bar's right section the first time (via
  `omarchy bar put shriar.task-timer --section right`)

### Command line (works with no display)
```bash
task-time-tracker               # open/show the window
task-time-tracker pause         # pause the running timer
task-time-tracker resume        # resume a paused timer
task-time-tracker stop          # stop the active timer (also right-click on the bar timer)
task-time-tracker pomodoro <id> [minutes]
                                # start a pomodoro on a project (default 25 minutes)
task-time-tracker log           # open the Log tab with the Add entry dialog
task-time-tracker start <id>    # start a timer for a project id (used by the bar reminder)
task-time-tracker quit          # quit the app (stops its timer)
task-time-tracker status        # text summary (running / paused / idle)
task-time-tracker status --json # machine-readable summary
task-time-tracker --version
task-time-tracker --help
```

### Data
- `~/.local/share/task-time-tracker/tasks_data.json` (`$XDG_DATA_HOME` honored)
- `stats_hidden.json` beside it remembers which projects are hidden from Stats
- Atomic writes (temp file + fsync + rename)
- Runtime state for the bar widget lives in
  `$XDG_RUNTIME_DIR/task-time-tracker/state.json`
- On Windows the data file still sits next to the executable.

## Windows
The Windows build keeps the original behavior:
- **Floating always-on-top mini timer** (Show/Hide from the Projects tab) with
  **Pause / Resume** and **Stop**
- **System tray icon** — beige when idle, **red** while a timer runs
  (tooltip shows the running task); left-click toggles the window,
  right-click menu has Show + Quit; X minimizes to tray
- Data file `tasks_data.json` next to the `.exe`

Build:
```powershell
cargo build --release  # target\release\task-time-tracker.exe
```

## Build & test
```bash
cargo build --release
cargo test
```
Rust dependencies: `eframe`/`egui`, `chrono`, `serde`/`serde_json`; on Linux
only, `notify` (theme watcher) and the Omarchy bar widget (QML). On Windows
only, `tray-icon`.
