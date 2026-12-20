//! Omarchy/Hyprland window parking.
//!
//! Wayland has no protocol for hiding a toplevel and showing it again later:
//! `xdg_toplevel.set_minimized` is ignored by Hyprland for this window, and
//! winit cannot unminimize on Wayland. Instead, Hide moves the window to a
//! private special workspace (invisible to the desktop and dock), and Open
//! moves it back to the currently focused workspace.

use std::process::Command;

use serde_json::Value;

const HIDDEN_WORKSPACE: &str = "special:task-time-tracker";

fn hyprctl(args: &[&str]) -> Option<String> {
    let out = Command::new("hyprctl").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn own_window() -> Option<(String, i64)> {
    let text = hyprctl(&["clients", "-j"])?;
    let clients: Vec<Value> = serde_json::from_str(&text).ok()?;
    let pid = u64::from(std::process::id());
    let window = clients
        .into_iter()
        .find(|c| c.get("pid").and_then(Value::as_u64) == Some(pid))?;
    let address = window.get("address")?.as_str()?.to_owned();
    let workspace = window
        .pointer("/workspace/id")
        .and_then(Value::as_i64)
        .unwrap_or(1);
    Some((address, workspace))
}

fn dispatch(lua: &str) -> bool {
    hyprctl(&["dispatch", lua]).is_some_and(|out| !out.trim().is_empty())
}

/// Current normal workspace on the focused monitor (falls back to the first
/// monitor, then to workspace 1).
fn focused_workspace() -> i64 {
    let Some(text) = hyprctl(&["monitors", "-j"]) else {
        return 1;
    };
    let Ok(monitors) = serde_json::from_str::<Vec<Value>>(&text) else {
        return 1;
    };
    let pick = monitors
        .iter()
        .find(|m| m.get("focused").and_then(Value::as_bool) == Some(true))
        .or_else(|| monitors.first());
    pick.and_then(|m| m.pointer("/activeWorkspace/id").and_then(Value::as_i64))
        .filter(|id| *id > 0)
        .unwrap_or(1)
}

/// Current floating flag and logical client size of our own window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowState {
    pub floating: bool,
    pub width: i64,
    pub height: i64,
}

/// Read whether our window is floating and how big it is right now.
pub fn window_state() -> Option<WindowState> {
    let text = hyprctl(&["clients", "-j"])?;
    let clients: Vec<Value> = serde_json::from_str(&text).ok()?;
    let pid = u64::from(std::process::id());
    let window = clients
        .into_iter()
        .find(|c| c.get("pid").and_then(Value::as_u64) == Some(pid))?;
    Some(WindowState {
        floating: window
            .get("floating")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        width: window.pointer("/size/0")?.as_i64()?,
        height: window.pointer("/size/1")?.as_i64()?,
    })
}

/// Resize our window to the remembered floating size.
pub fn set_floating_size(width: i64, height: i64) -> bool {
    let Some((address, _)) = own_window() else {
        return false;
    };
    dispatch(&format!(
        "hl.dsp.window.resize({{ window = \"address:{address}\", x = {width}, y = {height} }})"
    ))
}

/// Hide the app window on a private special workspace while keeping the
/// process (and any running timer) alive.
pub fn hide_window() -> bool {
    let Some((address, workspace)) = own_window() else {
        return false;
    };
    let target = format!("address:{address}");
    let moved = dispatch(&format!(
        "hl.dsp.window.move({{ workspace = \"{HIDDEN_WORKSPACE}\", follow = false, window = \"{target}\" }})"
    ));
    if moved {
        // Do not leave keyboard focus on a window that is now hidden.
        let _ = dispatch(&format!("hl.dsp.focus({{ workspace = \"{workspace}\" }})"));
    }
    moved
}

/// Bring the hidden app window back to the focused workspace and focus it.
pub fn show_window() -> bool {
    let Some((address, _)) = own_window() else {
        return false;
    };
    let target = format!("address:{address}");
    let workspace = focused_workspace();
    let moved = dispatch(&format!(
        "hl.dsp.window.move({{ workspace = \"{workspace}\", follow = true, window = \"{target}\" }})"
    ));
    if moved {
        let _ = dispatch(&format!("hl.dsp.focus({{ window = \"{target}\" }})"));
        let _ = dispatch(&format!(
            "hl.dsp.window.alter_zorder({{ mode = \"top\", window = \"{target}\" }})"
        ));
    }
    moved
}
