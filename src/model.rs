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
}

impl TimeEntry {
    pub fn is_running(&self) -> bool {
        self.end.is_none()
    }

    pub fn duration_secs(&self, now: i64) -> i64 {
        let end = self.end.unwrap_or(now);
        (end - self.start).max(0)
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
    }

    #[test]
    fn entry_duration_uses_end_or_now() {
        let running = TimeEntry {
            id: 1,
            task_id: 1,
            start: 100,
            end: None,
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
