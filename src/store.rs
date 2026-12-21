use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{Task, TimeEntry};

/// Whole database. Saved as one JSON file (no C compiler / SQLite needed).
#[derive(Default, Serialize, Deserialize)]
pub struct Db {
    pub tasks: Vec<Task>,
    pub entries: Vec<TimeEntry>,
    pub next_id: u64,
}

impl Db {
    pub fn alloc_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Atomic save: write a temp file in the same folder, sync it, then
    /// rename over the target so a crash never truncates the user's data.
    pub fn save(&self, path: &Path) {
        let Ok(text) = serde_json::to_string_pretty(self) else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
        let write = || -> std::io::Result<()> {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            fs::rename(&tmp, path)
        };
        if write().is_err() {
            let _ = fs::remove_file(&tmp);
        }
    }
}

/// Data file location, with a `TASK_TIME_TRACKER_DATA` override for tests.
///
/// Windows keeps the original portable layout: `tasks_data.json` next to the
/// executable. Omarchy/Linux uses the XDG data folder
/// (`~/.local/share/task-time-tracker/tasks_data.json`), migrating a portable
/// copy if one is sitting next to the binary or in the working directory.
pub fn data_path() -> PathBuf {
    if let Some(p) = std::env::var_os("TASK_TIME_TRACKER_DATA") {
        let p = PathBuf::from(p);
        if !p.as_os_str().is_empty() {
            return p;
        }
    }
    #[cfg(windows)]
    {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                return dir.join("tasks_data.json");
            }
        }
        PathBuf::from("tasks_data.json")
    }
    #[cfg(not(windows))]
    {
        let dir = data_dir();
        let target = dir.join("tasks_data.json");
        if !target.exists() {
            migrate_portable_data(&target);
        }
        target
    }
}

#[cfg(not(windows))]
fn data_dir() -> PathBuf {
    if let Some(x) = std::env::var_os("XDG_DATA_HOME") {
        let p = PathBuf::from(x);
        if !p.as_os_str().is_empty() {
            return p.join("task-time-tracker");
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local/share/task-time-tracker");
    }
    PathBuf::from(".task-time-tracker")
}

/// Copy an older portable `tasks_data.json` (next to the binary or in the
/// current directory) into the XDG location on first run.
#[cfg(not(windows))]
fn migrate_portable_data(target: &Path) {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("tasks_data.json"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("tasks_data.json"));
    }
    for candidate in candidates {
        if candidate == target || !candidate.is_file() {
            continue;
        }
        if let Some(parent) = target.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::copy(&candidate, target).is_ok() {
            return;
        }
    }
}

/// Remembered size of the floating app window (Omarchy/Hyprland).
#[cfg(target_os = "linux")]
pub fn window_size_path() -> PathBuf {
    let data = data_path();
    let dir = data
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(data_dir);
    dir.join("window_size.json")
}

#[cfg(target_os = "linux")]
fn window_size_from_json(text: &str) -> Option<(u32, u32)> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let width = u32::try_from(value.get("width")?.as_u64()?).ok()?;
    let height = u32::try_from(value.get("height")?.as_u64()?).ok()?;
    // Ignore corrupt or absurd values; the viewport's own minimums also apply.
    if (320..=8000).contains(&width) && (240..=8000).contains(&height) {
        Some((width, height))
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
pub fn load_window_size() -> Option<(u32, u32)> {
    window_size_from_json(&fs::read_to_string(window_size_path()).ok()?)
}

#[cfg(target_os = "linux")]
pub fn save_window_size(width: u32, height: u32) {
    let text = serde_json::json!({ "width": width, "height": height }).to_string();
    let _ = crate::state::write_atomic(&window_size_path(), &text);
}

/// Project ids hidden from the Stats tab, stored beside the data file so the
/// choice survives restarts and follows custom data locations.
pub fn stats_hidden_path(data_path: &Path) -> PathBuf {
    data_path.with_file_name("stats_hidden.json")
}

pub fn load_stats_hidden(path: &Path) -> BTreeSet<u64> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<u64>>(&text).ok())
        .unwrap_or_default()
        .into_iter()
        .collect()
}

pub fn save_stats_hidden(path: &Path, hidden: &BTreeSet<u64>) {
    let ids: Vec<u64> = hidden.iter().copied().collect();
    let Ok(text) = serde_json::to_string(&ids) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    if fs::write(&tmp, text.as_bytes()).is_err() || fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::now_ts;

    #[cfg(target_os = "linux")]
    #[test]
    fn parses_window_size_and_rejects_bad_values() {
        assert_eq!(
            window_size_from_json(r#"{"width":520,"height":532}"#),
            Some((520, 532))
        );
        assert_eq!(window_size_from_json(r#"{"width":10,"height":532}"#), None);
        assert_eq!(
            window_size_from_json(r#"{"width":99999,"height":532}"#),
            None
        );
        assert_eq!(window_size_from_json(r#"{"width":"520"}"#), None);
        assert_eq!(window_size_from_json("not json"), None);
    }

    #[test]
    fn stats_hidden_round_trips_and_ignores_garbage() {
        let dir = std::env::temp_dir().join(format!("ttt-stats-hidden-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = stats_hidden_path(&dir.join("tasks_data.json"));
        assert_eq!(path, dir.join("stats_hidden.json"));
        let mut hidden = BTreeSet::new();
        hidden.insert(3);
        hidden.insert(9);
        save_stats_hidden(&path, &hidden);
        assert_eq!(load_stats_hidden(&path), hidden);
        fs::write(&path, "not json").unwrap();
        assert!(load_stats_hidden(&path).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn saves_and_loads_atomically() {
        let dir = std::env::temp_dir().join(format!("ttt-store-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("nested/tasks_data.json");
        let mut db = Db::default();
        let id = db.alloc_id();
        db.tasks.push(Task {
            id,
            name: "Project".into(),
            parent_id: None,
            created_at: now_ts(),
            archived: false,
        });
        db.save(&path);
        let back = Db::load(&path);
        assert_eq!(back.tasks.len(), 1);
        assert_eq!(back.tasks[0].name, "Project");
        assert_eq!(back.next_id, 1);
        // Only the data file is left behind, no temp files.
        let files: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(files, vec![std::ffi::OsString::from("tasks_data.json")]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_missing_file_is_empty() {
        let path = std::env::temp_dir().join("ttt-does-not-exist/tasks_data.json");
        let db = Db::load(&path);
        assert!(db.tasks.is_empty());
        assert!(db.entries.is_empty());
    }
}
