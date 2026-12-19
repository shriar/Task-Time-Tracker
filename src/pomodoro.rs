//! Pomodoro focus sessions: a fixed-length focus block that records time for
//! one project, followed by a short untracked break.

/// Classic pomodoro lengths.
pub const FOCUS_SECS: i64 = 25 * 60;
pub const BREAK_SECS: i64 = 5 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PomodoroPhase {
    Focus,
    Break,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pomodoro {
    pub task_id: u64,
    pub phase: PomodoroPhase,
    /// Unix timestamp when this phase ends while the countdown runs.
    pub ends_at: i64,
    /// Seconds left when paused; `None` while counting down.
    pub paused_left: Option<i64>,
    /// Full length of this phase, for progress bars.
    pub total_secs: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PomodoroEvent {
    /// Focus finished and the project's time entry was closed.
    FocusFinished { task_id: u64 },
    /// Break finished; no pomodoro is active any more.
    BreakFinished { task_id: u64 },
}

impl Pomodoro {
    /// A fresh focus block starting at `now` for `task_id`.
    pub fn focus(task_id: u64, now: i64) -> Self {
        Self {
            task_id,
            phase: PomodoroPhase::Focus,
            ends_at: now + FOCUS_SECS,
            paused_left: None,
            total_secs: FOCUS_SECS,
        }
    }

    pub fn is_paused(self) -> bool {
        self.paused_left.is_some()
    }

    /// Seconds left in this phase (frozen while paused, zero once over).
    pub fn remaining(self, now: i64) -> i64 {
        self.paused_left.unwrap_or(self.ends_at - now).max(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_down_and_pauses() {
        let mut p = Pomodoro::focus(7, 1_000);
        assert_eq!(p.phase, PomodoroPhase::Focus);
        assert_eq!(p.total_secs, FOCUS_SECS);
        assert_eq!(p.remaining(1_000), FOCUS_SECS);
        assert_eq!(p.remaining(1_100), FOCUS_SECS - 100);
        assert_eq!(p.remaining(1_000 + FOCUS_SECS + 50), 0);
        p.paused_left = Some(42);
        assert!(p.is_paused());
        assert_eq!(p.remaining(9_999_999), 42);
    }
}
