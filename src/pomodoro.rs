//! Pomodoro focus sessions: a fixed-length focus block that records time for
//! one project, followed by a short untracked break.

/// Length limits and defaults for a pomodoro focus block, in minutes.
pub const DEFAULT_MINS: u32 = 25;
pub const MIN_MINS: u32 = 1;
pub const MAX_MINS: u32 = 180;

/// The break after a focus block is fixed at five minutes.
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
    /// A fresh focus block of `focus_secs` seconds starting at `now`.
    pub fn focus(task_id: u64, now: i64, focus_secs: i64) -> Self {
        Self {
            task_id,
            phase: PomodoroPhase::Focus,
            ends_at: now + focus_secs,
            paused_left: None,
            total_secs: focus_secs,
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
        let focus = i64::from(DEFAULT_MINS) * 60;
        let mut p = Pomodoro::focus(7, 1_000, focus);
        assert_eq!(p.phase, PomodoroPhase::Focus);
        assert_eq!(p.total_secs, focus);
        assert_eq!(p.remaining(1_000), focus);
        assert_eq!(p.remaining(1_100), focus - 100);
        assert_eq!(p.remaining(1_000 + focus + 50), 0);
        p.paused_left = Some(42);
        assert!(p.is_paused());
        assert_eq!(p.remaining(9_999_999), 42);
        // Custom lengths are honoured.
        let short = Pomodoro::focus(8, 500, 10 * 60);
        assert_eq!(short.remaining(500), 600);
        assert_eq!(short.total_secs, 600);
    }
}
