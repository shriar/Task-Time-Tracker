//! Pomodoro targets: a chosen countdown that alerts once when it runs out
//! while the project keeps being tracked as a normal timer.

/// Length limits and defaults for a pomodoro target, in minutes.
pub const DEFAULT_MINS: u32 = 25;
pub const MIN_MINS: u32 = 1;
pub const MAX_MINS: u32 = 180;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pomodoro {
    pub task_id: u64,
    /// Unix timestamp when the countdown ends while it runs.
    pub ends_at: i64,
    /// Seconds left when paused; `None` while counting down.
    pub paused_left: Option<i64>,
    /// Full length of the countdown, for progress bars.
    pub total_secs: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PomodoroEvent {
    /// The target countdown reached zero. Tracking carries on unchanged.
    Completed { task_id: u64 },
}

impl Pomodoro {
    /// A fresh target countdown of `focus_secs` seconds starting at `now`.
    pub fn start(task_id: u64, now: i64, focus_secs: i64) -> Self {
        Self {
            task_id,
            ends_at: now + focus_secs,
            paused_left: None,
            total_secs: focus_secs,
        }
    }

    pub fn is_paused(self) -> bool {
        self.paused_left.is_some()
    }

    /// Seconds left on the target (frozen while paused, zero once reached).
    pub fn remaining(self, now: i64) -> i64 {
        self.paused_left.unwrap_or(self.ends_at - now).max(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_down_and_pauses() {
        let focus = i64::from(DEFAULT_MINS) * 60;
        let mut p = Pomodoro::start(7, 1_000, focus);
        assert_eq!(p.total_secs, focus);
        assert_eq!(p.remaining(1_000), focus);
        assert_eq!(p.remaining(1_100), focus - 100);
        assert_eq!(p.remaining(1_000 + focus + 50), 0);
        p.paused_left = Some(42);
        assert!(p.is_paused());
        assert_eq!(p.remaining(9_999_999), 42);
        // Custom lengths are honoured.
        let short = Pomodoro::start(8, 500, 10 * 60);
        assert_eq!(short.remaining(500), 600);
        assert_eq!(short.total_secs, 600);
    }
}
