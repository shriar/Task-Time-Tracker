use chrono::{Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub name: String,
    pub parent_id: Option<u64>,
    pub created_at: i64,
    #[serde(default)]
    pub archived: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TimeEntry {
    pub id: u64,
    pub task_id: u64,
    pub start: i64,
    pub end: Option<i64>,
    /// Set while a still-active timer is paused; holds the pause timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_at: Option<i64>,
    /// Total time spent in completed pauses, excluded from the duration.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub paused_secs: i64,
}

fn is_zero(v: &i64) -> bool {
    *v == 0
}

impl TimeEntry {
    /// Started and not stopped yet (either running or paused).
    pub fn is_active(&self) -> bool {
        self.end.is_none()
    }

    /// Actively counting time (started and not paused or stopped).
    pub fn is_running(&self) -> bool {
        self.end.is_none() && self.paused_at.is_none()
    }

    /// Still active but frozen at `paused_at`.
    pub fn is_paused(&self) -> bool {
        self.end.is_none() && self.paused_at.is_some()
    }

    pub fn duration_secs(&self, now: i64) -> i64 {
        let end = self.end.or(self.paused_at).unwrap_or(now);
        (end - self.start - self.paused_secs).max(0)
    }

    /// Freeze an actively running entry at `now`.
    pub fn pause_at(&mut self, now: i64) -> bool {
        if self.is_running() {
            self.paused_at = Some(now);
            true
        } else {
            false
        }
    }

    /// Continue a paused entry at `now`, excluding the paused interval.
    pub fn resume_at(&mut self, now: i64) -> bool {
        if let Some(paused_at) = self.paused_at.take() {
            self.paused_secs += (now - paused_at).max(0);
            true
        } else {
            false
        }
    }

    /// End an active (running or paused) entry at `now` (or its pause time).
    pub fn stop_at(&mut self, now: i64) -> bool {
        if self.is_active() {
            let end = self.paused_at.take().unwrap_or(now);
            self.end = Some(end.max(self.start + self.paused_secs));
            true
        } else {
            false
        }
    }
}

pub fn now_ts() -> i64 {
    Local::now().timestamp()
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// Local calendar day an entry belongs to (by its start time).
pub fn day_of(ts: i64) -> NaiveDate {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|d| d.date_naive())
        .unwrap_or_else(today)
}

/// Parse a local calendar date (`YYYY-MM-DD` or `YYYY/MM/DD`) and 24-hour
/// `HH:MM` time into a local timestamp.
pub fn parse_local_datetime(date: &str, time: &str) -> Option<i64> {
    let date = date.trim();
    let date = NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(date, "%Y/%m/%d"))
        .ok()?;
    let (h, m) = time.trim().split_once(':')?;
    let h: u32 = h.trim().parse().ok()?;
    let m: u32 = m.trim().parse().ok()?;
    let time = NaiveTime::from_hms_opt(h, m, 0)?;
    let naive: NaiveDateTime = date.and_time(time);
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|dt| dt.timestamp())
}

/// Split a local timestamp into `YYYY-MM-DD` and `HH:MM` editor fields.
pub fn local_date_and_time(ts: i64) -> (String, String) {
    match Local.timestamp_opt(ts, 0).single() {
        Some(dt) => (
            dt.format("%Y-%m-%d").to_string(),
            dt.format("%H:%M").to_string(),
        ),
        None => (String::new(), String::new()),
    }
}

/// Clock time `HH:MM` for a local timestamp.
pub fn format_clock(ts: i64) -> String {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_default()
}

/// 95 -> "1h 35m", 20 -> "20m", 0 -> "0m"
pub fn format_hm(secs: i64) -> String {
    let total_min = (secs.max(0)) / 60;
    if total_min < 60 {
        format!("{}m", total_min)
    } else {
        format!("{}h {:02}m", total_min / 60, total_min % 60)
    }
}

/// 3723 -> "01:02:03" (for the live running timer)
pub fn format_hms(secs: i64) -> String {
    let s = secs.max(0);
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

/// 1497 -> "25:00", 3671 -> "1:01:11" (for pomodoro countdowns)
pub fn format_mmss(secs: i64) -> String {
    let s = secs.max(0);
    let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{sec:02}")
    } else {
        format!("{m:02}:{sec:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, TimeZone};

    #[test]
    fn formats_durations() {
        assert_eq!(format_hm(0), "0m");
        assert_eq!(format_hm(95), "1m");
        assert_eq!(format_hm(3600), "1h 00m");
        assert_eq!(format_hm(5700), "1h 35m");
        assert_eq!(format_hms(3723), "01:02:03");
        assert_eq!(format_hms(0), "00:00:00");
        assert_eq!(format_mmss(1500), "25:00");
        assert_eq!(format_mmss(0), "00:00");
        assert_eq!(format_mmss(3671), "1:01:11");
    }

    #[test]
    fn entry_duration_uses_end_or_now() {
        let running = TimeEntry {
            id: 1,
            task_id: 1,
            start: 100,
            end: None,
            paused_at: None,
            paused_secs: 0,
        };
        assert!(running.is_running());
        assert_eq!(running.duration_secs(130), 30);
        let stopped = TimeEntry {
            end: Some(200),
            ..running.clone()
        };
        assert!(!stopped.is_running());
        assert_eq!(stopped.duration_secs(999), 100);
    }

    #[test]
    fn pause_freezes_and_resume_skips_paused_time() {
        let mut entry = TimeEntry {
            id: 1,
            task_id: 1,
            start: 100,
            end: None,
            paused_at: None,
            paused_secs: 0,
        };
        assert!(entry.pause_at(130));
        assert!(entry.is_active());
        assert!(entry.is_paused());
        assert!(!entry.is_running());
        assert!(!entry.pause_at(140));
        // Frozen while paused.
        assert_eq!(entry.duration_secs(130), 30);
        assert_eq!(entry.duration_secs(500), 30);
        // Resume after 70s paused, then count up from 30s.
        assert!(entry.resume_at(200));
        assert!(entry.is_running());
        assert_eq!(entry.paused_secs, 70);
        assert_eq!(entry.duration_secs(210), 40);
        // Pause again then stop while paused: ends at pause time.
        assert!(entry.pause_at(230));
        assert_eq!(entry.duration_secs(999), 60);
        assert!(entry.stop_at(999));
        assert_eq!(entry.end, Some(230));
        assert_eq!(entry.duration_secs(999), 60);
        assert!(!entry.stop_at(1000));
        // Resume after pausing and stop while running.
        let mut second = TimeEntry {
            id: 2,
            task_id: 1,
            start: 100,
            end: None,
            paused_at: None,
            paused_secs: 0,
        };
        assert!(second.pause_at(110));
        assert!(second.resume_at(160));
        assert!(second.stop_at(180));
        assert_eq!(second.duration_secs(999), 30);
    }

    #[test]
    fn old_entries_without_pause_fields_still_load() {
        let entry: TimeEntry =
            serde_json::from_str(r#"{"id":1,"task_id":2,"start":100,"end":200}"#).unwrap();
        assert!(!entry.is_active());
        assert_eq!(entry.duration_secs(999), 100);
        let old_running: TimeEntry =
            serde_json::from_str(r#"{"id":1,"task_id":2,"start":100,"end":null}"#).unwrap();
        assert!(old_running.is_running());
        assert_eq!(old_running.paused_secs, 0);
    }

    #[test]
    fn parses_editor_date_and_time() {
        let ts = parse_local_datetime("2026-12-10", "09:05").unwrap();
        assert_eq!(
            local_date_and_time(ts),
            ("2026-12-10".into(), "09:05".into())
        );
        assert_eq!(format_clock(ts), "09:05");
        assert!(parse_local_datetime("2026/12/10", "9:05").is_some());
        assert!(parse_local_datetime("2026-12-10", "24:00").is_none());
        assert!(parse_local_datetime("bad-date", "09:00").is_none());
    }

    #[test]
    fn day_of_uses_local_date() {
        let d = Local::now().date_naive();
        let ts = Local
            .from_local_datetime(&d.and_hms_opt(12, 0, 0).unwrap())
            .earliest()
            .unwrap()
            .timestamp();
        assert_eq!(day_of(ts), d);
    }
}
