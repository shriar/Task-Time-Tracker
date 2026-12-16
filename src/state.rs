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

pub const SCHEMA: u32 = 2;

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
        }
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
        // A second write replaces the file and leaves no stale temp files.
        let idle = BarState::idle();
        write_atomic(&path, &serde_json::to_string(&idle).unwrap()).unwrap();
        let back: BarState = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back, idle);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
