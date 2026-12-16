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
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("tasks_data.json"));
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::now_ts;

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
