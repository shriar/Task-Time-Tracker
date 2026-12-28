//! Runtime state for the Omarchy bar timer widget, plus shared paths.
//!
//! The bar widget runs inside the Quickshell process, so the app publishes a
//! tiny JSON file in the user's runtime directory. `elapsedSecs` is the time
//! already counted when the state was written and `startedAt` anchors the
//! current live segment, so the widget ticks locally and freezes when paused.
//! The file only changes on start/pause/resume/stop/rename.

use std::env;
use std::fs;
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const SCHEMA: u32 = 7;

/// One project or subtask the bar's record-time reminder can start.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BarProject {
    pub id: u64,
    pub name: String,
    /// True when this is a subtask of the project above it.
    #[serde(default)]
    pub sub: bool,
    /// Accent colour for the row's dot, as `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Active pomodoro target countdown, so the bar can show it and its controls.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BarPomodoro {
    pub task: String,
    pub task_id: u64,
    /// Unix timestamp when the target ends; absent while paused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<i64>,
    /// Seconds left when this state was written (used while paused).
    pub remaining_secs: i64,
    pub total_secs: i64,
    #[serde(default)]
    pub paused: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BarState {
    pub schema: u32,
    /// True whenever a timer is active (running or paused).
    pub running: bool,
    /// True while the active timer is frozen.
    #[serde(default)]
    pub paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<u64>,
    /// Live segment anchor (for running timers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<i64>,
    /// Time already elapsed at `started_at` (or frozen while paused).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elapsed_secs: Option<i64>,
    /// When the current timer-less stretch began; lets the widget pop up a
    /// reminder after five idle minutes. Absent while a timer is active or
    /// when the app isn't running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_since: Option<i64>,
    /// Active projects and subtasks (Track order) for the idle reminder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<BarProject>,
    /// Active projects and subtasks sorted by most recently tracked, for the
    /// quick picker that opens when the bar icon is clicked while idle.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent: Vec<BarProject>,
    /// Running pomodoro target countdown, when one is active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pomodoro: Option<BarPomodoro>,
    /// True after a pomodoro countdown has finished while its project keeps
    /// being tracked, so the bar can show the overrun in red.
    #[serde(default, skip_serializing_if = "is_false")]
    pub pomodoro_overrun: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl BarState {
    pub fn idle() -> Self {
        Self {
            schema: SCHEMA,
            running: false,
            paused: false,
            task: None,
            task_id: None,
            started_at: None,
            elapsed_secs: None,
            idle_since: None,
            projects: Vec::new(),
            recent: Vec::new(),
            pomodoro: None,
            pomodoro_overrun: false,
        }
    }

    pub fn idle_with_projects(idle_since: i64, projects: Vec<BarProject>) -> Self {
        Self {
            schema: SCHEMA,
            running: false,
            paused: false,
            task: None,
            task_id: None,
            started_at: None,
            elapsed_secs: None,
            idle_since: Some(idle_since),
            projects,
            recent: Vec::new(),
            pomodoro: None,
            pomodoro_overrun: false,
        }
    }

    /// Attach the active pomodoro target, if any.
    pub fn with_pomodoro(mut self, pomodoro: Option<BarPomodoro>) -> Self {
        self.pomodoro = pomodoro;
        self
    }

    /// Mark that a finished pomodoro's project is still being tracked.
    pub fn with_pomodoro_overrun(mut self, overrun: bool) -> Self {
        self.pomodoro_overrun = overrun;
        self
    }

    /// Attach the recently-tracked-first project list for the idle picker.
    pub fn with_recent(mut self, recent: Vec<BarProject>) -> Self {
        self.recent = recent;
        self
    }

    pub fn running_with_elapsed(
        task: String,
        task_id: u64,
        started_at: i64,
        elapsed_secs: i64,
    ) -> Self {
        Self {
            schema: SCHEMA,
            running: true,
            paused: false,
            task: Some(task),
            task_id: Some(task_id),
            started_at: Some(started_at),
            elapsed_secs: Some(elapsed_secs.max(0)),
            idle_since: None,
            projects: Vec::new(),
            recent: Vec::new(),
            pomodoro: None,
            pomodoro_overrun: false,
        }
    }

    pub fn paused(task: String, task_id: u64, elapsed_secs: i64) -> Self {
        Self {
            schema: SCHEMA,
            running: true,
            paused: true,
            task: Some(task),
            task_id: Some(task_id),
            started_at: None,
            elapsed_secs: Some(elapsed_secs.max(0)),
            idle_since: None,
            projects: Vec::new(),
            recent: Vec::new(),
            pomodoro: None,
            pomodoro_overrun: false,
        }
    }
}

/// Directory holding the socket and the bar state file.
pub fn runtime_dir() -> PathBuf {
    if let Some(dir) = env::var_os("TASK_TIME_TRACKER_RUNTIME_DIR") {
        let p = PathBuf::from(dir);
        if !p.as_os_str().is_empty() {
            return p;
        }
    }
    if let Some(dir) = env::var_os("XDG_RUNTIME_DIR") {
        let p = PathBuf::from(dir);
        if !p.as_os_str().is_empty() {
            return p.join("task-time-tracker");
        }
    }
    env::temp_dir().join(format!("task-time-tracker-{}", current_uid()))
}

pub fn state_path() -> PathBuf {
    runtime_dir().join("state.json")
}

/// Write a small file atomically: temp file in the same folder, then rename.
/// Readers such as Quickshell's FileView never see a half-written file.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)
}

pub fn write_state(state: &BarState) -> std::io::Result<()> {
    write_state_to(&state_path(), state)
}

pub fn write_state_to(path: &Path, state: &BarState) -> std::io::Result<()> {
    let text = serde_json::to_string(state).map_err(std::io::Error::other)?;
    write_atomic(path, &text)
}

fn current_uid() -> u32 {
    // Avoid a libc dependency: /proc/self is only readable by the owner and
    // its metadata carries the uid.
    fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_round_trips_via_atomic_file() {
        let dir = env::temp_dir().join(format!("ttt-state-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("state.json");
        let state = BarState::running_with_elapsed("Write docs".into(), 7, 1_700_000_000, 12);
        let text = serde_json::to_string(&state).unwrap();
        write_atomic(&path, &text).unwrap();
        let back: BarState = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back, state);
        assert!(text.contains("\"startedAt\":1700000000"));
        let paused = BarState::paused("Write docs".into(), 7, 42);
        let text = serde_json::to_string(&paused).unwrap();
        let back: BarState = serde_json::from_str(&text).unwrap();
        assert_eq!(back, paused);
        assert!(text.contains("\"paused\":true"));
        assert!(text.contains("\"elapsedSecs\":42"));
        assert!(text.contains("\"idleSince\":null") || !text.contains("idleSince"));
        // The idle reminder carries the projects to start, with colours.
        let reminder = BarState::idle_with_projects(
            1_700_000_100,
            vec![BarProject {
                id: 7,
                name: "Write docs".into(),
                sub: false,
                color: Some("#7aa2f7".into()),
            }],
        );
        let text = serde_json::to_string(&reminder).unwrap();
        assert!(text.contains("\"idleSince\":1700000100"));
        assert!(text.contains("\"projects\":[{"));
        assert!(text.contains("\"color\":\"#7aa2f7\""));
        let back: BarState = serde_json::from_str(&text).unwrap();
        assert_eq!(back, reminder);
        // The idle state also lists projects most-recently-tracked first.
        let picker =
            BarState::idle_with_projects(1_700_000_100, vec![]).with_recent(vec![BarProject {
                id: 9,
                name: "Recent".into(),
                sub: true,
                color: None,
            }]);
        let text = serde_json::to_string(&picker).unwrap();
        assert!(text.contains("\"recent\":[{"));
        assert_eq!(serde_json::from_str::<BarState>(&text).unwrap(), picker);
        // A pomodoro countdown rides along with the running or paused timer.
        let focus = BarState::running_with_elapsed("Write docs".into(), 7, 1_700_000_000, 12)
            .with_pomodoro(Some(BarPomodoro {
                task: "Write docs".into(),
                task_id: 7,
                ends_at: Some(1_700_001_500),
                remaining_secs: 1_500,
                total_secs: 1_500,
                paused: false,
            }));
        let text = serde_json::to_string(&focus).unwrap();
        assert!(text.contains("\"pomodoro\":{"));
        assert!(text.contains("\"endsAt\":1700001500"));
        assert!(text.contains("\"totalSecs\":1500"));
        let back: BarState = serde_json::from_str(&text).unwrap();
        assert_eq!(back, focus);
        // A finished pomodoro whose project keeps tracking carries the overrun flag.
        let overrun = BarState::running_with_elapsed("Write docs".into(), 7, 1_700_001_500, 1_500)
            .with_pomodoro_overrun(true);
        let text = serde_json::to_string(&overrun).unwrap();
        assert!(text.contains("\"pomodoroOverrun\":true"));
        assert_eq!(serde_json::from_str::<BarState>(&text).unwrap(), overrun);
        // Schema 2 files (before the reminder and pomodoro) still parse.
        let old: BarState = serde_json::from_str(
            r#"{"schema":2,"running":false,"paused":false,"task":"A","elapsedSecs":5}"#,
        )
        .unwrap();
        assert!(old.idle_since.is_none());
        assert!(old.projects.is_empty());
        assert!(old.pomodoro.is_none());
        assert!(!old.pomodoro_overrun);
        // A second write replaces the file and leaves no stale temp files.
        let idle = BarState::idle();
        write_atomic(&path, &serde_json::to_string(&idle).unwrap()).unwrap();
        let back: BarState = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back, idle);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
