//! Stop an active timer when the session locks, the machine sleeps, or the
//! system shuts down/restarts.
//!
//! Screen locks are polled from Hyprland's monitors (or logind's LockedHint
//! as a fallback), while login1's D-Bus signals catch suspend and shutdown
//! before the machine goes down. A wall-clock vs monotonic gap after wake is
//! the final fallback if a suspend signal was missed.

use std::env;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::Value;

use crate::model::now_ts;

/// Ask the app to stop its active timer. `at` lets a detected wake-up stop
/// the entry at the last time the machine was known to be awake.
pub struct PowerEvent {
    pub at: Option<i64>,
    pub ack: Option<SyncSender<()>>,
}

/// Start the background power/session watchers for the app.
pub fn watch(ctx: egui::Context, tx: Sender<PowerEvent>) {
    let ctx_lock = ctx.clone();
    let tx_lock = tx.clone();
    thread::spawn(move || watch_session_lock(ctx_lock, tx_lock));
    thread::spawn(move || watch_login1(ctx, tx));
}

/// Time that should end an entry after a possible suspend, given the last
/// poll time and how long the monotonic clock actually ran.
fn sleep_checkpoint(last_wall: i64, wall_now: i64, mono_elapsed: f64) -> Option<i64> {
    let wall = (wall_now - last_wall).max(0) as f64;
    if wall >= 8.0 && wall - mono_elapsed > 5.0 {
        Some(last_wall)
    } else {
        None
    }
}

/// Whether Hyprland currently reports an active session lock.
fn monitors_locked(json: &str) -> Option<bool> {
    let monitors: Vec<Value> = serde_json::from_str(json).ok()?;
    Some(monitors.iter().any(|m| {
        m.get("solitaryBlockedBy")
            .and_then(Value::as_array)
            .is_some_and(|reasons| reasons.iter().any(|r| r.as_str() == Some("LOCK")))
    }))
}

fn session_locked() -> bool {
    if let Ok(out) = Command::new("hyprctl").args(["monitors", "-j"]).output()
        && out.status.success()
        && let Some(locked) = monitors_locked(&String::from_utf8_lossy(&out.stdout))
    {
        return locked;
    }
    logind_locked()
}

fn logind_locked() -> bool {
    let Some(id) = env::var("XDG_SESSION_ID").ok().filter(|s| !s.is_empty()) else {
        return false;
    };
    let Ok(out) = Command::new("loginctl")
        .args(["show-session", &id, "-p", "LockedHint"])
        .output()
    else {
        return false;
    };
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .ends_with("=yes")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoginSignal {
    Sleep,
    Shutdown,
    Lock,
}

fn parse_login1_line(line: &str) -> Option<LoginSignal> {
    if line.contains("org.freedesktop.login1.Manager.PrepareForSleep") {
        if line.contains("(true") {
            return Some(LoginSignal::Sleep);
        }
    } else if line.contains("org.freedesktop.login1.Manager.PrepareForShutdown") {
        if line.contains("(true") {
            return Some(LoginSignal::Shutdown);
        }
    } else if line.contains("org.freedesktop.login1.Session.Lock") {
        return Some(LoginSignal::Lock);
    }
    None
}

fn request_stop_at(ctx: &egui::Context, tx: &Sender<PowerEvent>, at: Option<i64>) {
    if tx.send(PowerEvent { at, ack: None }).is_ok() {
        ctx.request_repaint();
    }
}

/// Stop and wait briefly for the app to persist the stop, giving suspend and
/// shutdown signals their best chance to save before the process freezes.
fn request_stop_sync(ctx: &egui::Context, tx: &Sender<PowerEvent>) {
    let (ack_tx, ack_rx) = mpsc::sync_channel(1);
    if tx
        .send(PowerEvent {
            at: None,
            ack: Some(ack_tx),
        })
        .is_ok()
    {
        ctx.request_repaint();
        let _ = ack_rx.recv_timeout(Duration::from_millis(1500));
    }
}

fn watch_session_lock(ctx: egui::Context, tx: Sender<PowerEvent>) {
    let mut was_locked = session_locked();
    let mut last_wall = now_ts();
    let mut last_mono = Instant::now();
    loop {
        thread::sleep(Duration::from_millis(500));
        let wall_now = now_ts();
        let mono_elapsed = last_mono.elapsed().as_secs_f64();
        // If the wall clock moved further than the monotonic clock, the
        // machine was suspended without us seeing the login1 signal. Stop at
        // the last known-awake poll rather than counting the sleep.
        if let Some(at) = sleep_checkpoint(last_wall, wall_now, mono_elapsed) {
            request_stop_at(&ctx, &tx, Some(at));
        }
        last_wall = wall_now;
        last_mono = Instant::now();

        let locked = session_locked();
        if locked && !was_locked {
            request_stop_at(&ctx, &tx, None);
        }
        was_locked = locked;
    }
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn prctl(option: i32, ...) -> i32;
}

fn watch_login1(ctx: egui::Context, tx: Sender<PowerEvent>) {
    loop {
        let mut cmd = Command::new("gdbus");
        cmd.args(["monitor", "--system", "--dest", "org.freedesktop.login1"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // Make the monitor exit with the app if the app is killed.
        unsafe {
            cmd.pre_exec(|| {
                prctl(1, 15i32);
                Ok(())
            });
        }
        let Ok(mut child) = cmd.spawn() else {
            return;
        };
        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(signal) = parse_login1_line(&line) {
                    match signal {
                        LoginSignal::Sleep | LoginSignal::Shutdown | LoginSignal::Lock => {
                            request_stop_sync(&ctx, &tx)
                        }
                    }
                }
            }
        }
        let _ = child.wait();
        thread::sleep(Duration::from_secs(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_hyprland_lock_blocker() {
        assert_eq!(
            monitors_locked(r#"[{"name":"eDP-1","solitaryBlockedBy":["WINDOWED","LOCK"]}]"#),
            Some(true)
        );
        assert_eq!(
            monitors_locked(r#"[{"name":"eDP-1","solitaryBlockedBy":["WINDOWED"]}]"#),
            Some(false)
        );
        assert_eq!(monitors_locked("not json"), None);
    }

    #[test]
    fn parses_login1_power_and_lock_signals() {
        assert_eq!(
            parse_login1_line(
                "/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForSleep (true,)"
            ),
            Some(LoginSignal::Sleep)
        );
        assert_eq!(
            parse_login1_line(
                "/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForSleep (false,)"
            ),
            None
        );
        assert_eq!(
            parse_login1_line(
                "/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForShutdown (true,)"
            ),
            Some(LoginSignal::Shutdown)
        );
        assert_eq!(
            parse_login1_line(
                "/org/freedesktop/login1/session/_32: org.freedesktop.login1.Session.Lock ()"
            ),
            Some(LoginSignal::Lock)
        );
        assert_eq!(
            parse_login1_line(
                "/org/freedesktop/login1/session/_32: org.freedesktop.login1.Session.Unlock ()"
            ),
            None
        );
    }

    #[test]
    fn detects_suspend_gap_from_clock_difference() {
        // Normal 500 ms tick.
        assert_eq!(sleep_checkpoint(1000, 1001, 0.5), None);
        assert_eq!(sleep_checkpoint(1000, 1005, 5.0), None);
        // Five minutes passed on the wall clock while the monotonic clock
        // barely moved: stop at the last awake poll.
        assert_eq!(sleep_checkpoint(1000, 1300, 0.6), Some(1000));
        assert_eq!(sleep_checkpoint(1000, 1007, 0.5), None);
    }
}
