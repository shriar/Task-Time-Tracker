//! Runtime state for the Omarchy bar timer widget, plus shared paths.
//!
//! The bar widget runs inside the Quickshell process, so the app publishes a
//! tiny JSON file in the user's runtime directory. A running timer is fully
//! described by its start time, so the file only changes on start/stop/rename,
//! and the widget ticks locally from `startedAt`.

use std::env;
use std::fs;
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BarState {
    pub schema: u32,
    pub running: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<i64>,
}

impl BarState {
    pub fn idle() -> Self {
        Self {
            schema: 1,
            running: false,
            task: None,
            task_id: None,
            started_at: None,
        }
    }

    pub fn running(task: String, task_id: u64, started_at: i64) -> Self {
        Self {
            schema: 1,
            running: true,
            task: Some(task),
            task_id: Some(task_id),
            started_at: Some(started_at),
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
        let state = BarState::running("Write docs".into(), 7, 1_700_000_000);
        let text = serde_json::to_string(&state).unwrap();
        write_atomic(&path, &text).unwrap();
        let back: BarState = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back, state);
        assert!(text.contains("\"startedAt\":1700000000"));
        // A second write replaces the file and leaves no stale temp files.
        let idle = BarState::idle();
        write_atomic(&path, &serde_json::to_string(&idle).unwrap()).unwrap();
        let back: BarState = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back, idle);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
