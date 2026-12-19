//! Single-instance window control over a Unix socket.
//!
//! `task-time-tracker open` (and clicking the bar widget) asks the running
//! window to show itself; `pause`, `resume`, `stop`, `start <id>`, `log` and
//! `quit` reach it from the bar and CLI too.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use eframe::egui;

use crate::state;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Show,
    Pause,
    Resume,
    Stop,
    /// Start a timer for this task id (from the bar's record-time reminder).
    Start(u64),
    /// Start a pomodoro focus block for this task id lasting this many minutes.
    Pomodoro(u64, u32),
    /// Show the window on the Log tab with the add-entry dialog open.
    Log,
    Quit,
}

pub fn socket_path() -> PathBuf {
    state::runtime_dir().join("app.sock")
}

/// Send one command to the running window and wait for its acknowledgement.
pub fn send(command: &str) -> std::io::Result<String> {
    let mut stream = UnixStream::connect(socket_path())?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(command.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    Ok(line.trim().to_owned())
}

/// Bind the control socket and forward commands to the UI thread.
/// Returns `None` if another instance already owns the socket.
pub fn serve(ctx: egui::Context) -> Option<Receiver<Command>> {
    let path = socket_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).ok()?;
    }
    // A live listener means another instance won the race; leave it alone.
    if UnixStream::connect(&path).is_ok() {
        return None;
    }
    let _ = fs::remove_file(&path);
    let listener = UnixListener::bind(&path).ok()?;
    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));

    let (tx, rx) = mpsc::channel();
    thread::spawn(move || accept_loop(listener, tx, ctx));
    Some(rx)
}

pub fn cleanup() {
    let _ = fs::remove_file(socket_path());
}

fn accept_loop(listener: UnixListener, tx: Sender<Command>, ctx: egui::Context) {
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            continue;
        };
        let Ok(read_half) = stream.try_clone() else {
            continue;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let mut line = String::new();
        if BufReader::new(read_half).read_line(&mut line).is_err() {
            continue;
        }
        let reply = dispatch(line.trim(), &tx);
        let _ = stream.write_all(reply.as_bytes());
        let _ = stream.write_all(b"\n");
        let _ = stream.flush();
        ctx.request_repaint();
    }
}

fn dispatch(command: &str, tx: &Sender<Command>) -> &'static str {
    if let Some(rest) = command.strip_prefix("start ") {
        let Ok(id) = rest.trim().parse::<u64>() else {
            return "bad";
        };
        return if tx.send(Command::Start(id)).is_ok() {
            "ok"
        } else {
            "gone"
        };
    }
    if let Some(rest) = command.strip_prefix("pomodoro ") {
        let mut parts = rest.split_whitespace();
        let (Some(id), rest) = (parts.next(), parts.next()) else {
            return "bad";
        };
        let Ok(id) = id.parse::<u64>() else {
            return "bad";
        };
        let mins = match rest {
            Some(m) => match m.parse::<u32>() {
                Ok(m) if (crate::pomodoro::MIN_MINS..=crate::pomodoro::MAX_MINS).contains(&m) => m,
                _ => return "bad",
            },
            None => crate::pomodoro::DEFAULT_MINS,
        };
        if parts.next().is_some() {
            return "bad";
        }
        return if tx.send(Command::Pomodoro(id, mins)).is_ok() {
            "ok"
        } else {
            "gone"
        };
    }
    let parsed = match command {
        "show" | "open" => Command::Show,
        "pause" => Command::Pause,
        "resume" => Command::Resume,
        "stop" => Command::Stop,
        "log" => Command::Log,
        "quit" => Command::Quit,
        "start" | "pomodoro" => return "bad",
        _ => return "unknown",
    };
    if tx.send(parsed).is_ok() {
        "ok"
    } else {
        "gone"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatches_known_commands() {
        let (tx, rx) = mpsc::channel();
        assert_eq!(dispatch("show", &tx), "ok");
        assert_eq!(dispatch("pause", &tx), "ok");
        assert_eq!(dispatch("resume", &tx), "ok");
        assert_eq!(dispatch("stop", &tx), "ok");
        assert_eq!(dispatch("start 7", &tx), "ok");
        assert_eq!(dispatch("pomodoro 7", &tx), "ok");
        assert_eq!(dispatch("pomodoro 7 45", &tx), "ok");
        assert_eq!(dispatch("log", &tx), "ok");
        assert_eq!(dispatch("quit", &tx), "ok");
        assert_eq!(dispatch("start", &tx), "bad");
        assert_eq!(dispatch("start nope", &tx), "bad");
        assert_eq!(dispatch("pomodoro", &tx), "bad");
        assert_eq!(dispatch("pomodoro 7 0", &tx), "bad");
        assert_eq!(dispatch("pomodoro 7 181", &tx), "bad");
        assert_eq!(dispatch("pomodoro nope", &tx), "bad");
        assert_eq!(dispatch("bogus", &tx), "unknown");
        assert_eq!(rx.try_recv().unwrap(), Command::Show);
        assert_eq!(rx.try_recv().unwrap(), Command::Pause);
        assert_eq!(rx.try_recv().unwrap(), Command::Resume);
        assert_eq!(rx.try_recv().unwrap(), Command::Stop);
        assert_eq!(rx.try_recv().unwrap(), Command::Start(7));
        assert_eq!(rx.try_recv().unwrap(), Command::Pomodoro(7, 25));
        assert_eq!(rx.try_recv().unwrap(), Command::Pomodoro(7, 45));
        assert_eq!(rx.try_recv().unwrap(), Command::Log);
        assert_eq!(rx.try_recv().unwrap(), Command::Quit);
        assert!(rx.try_recv().is_err());
    }
}
