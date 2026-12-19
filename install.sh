#!/usr/bin/env bash
# Build and install Task Time Tracker for the current user on Omarchy.
set -euo pipefail
cd "$(dirname "$0")"

export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release

install -Dm755 target/release/task-time-tracker "$HOME/.local/bin/task-time-tracker"
install -Dm644 share/task-time-tracker.desktop "$HOME/.local/share/applications/task-time-tracker.desktop"
install -Dm644 share/task-time-tracker.svg "$HOME/.local/share/icons/hicolor/scalable/apps/task-time-tracker.svg"

# Install the bar widget (always visible: timer icon idle, timer while active).
install -d "$HOME/.config/omarchy/plugins"
rm -rf "$HOME/.config/omarchy/plugins/shriar.task-timer"
cp -r plugin/shriar.task-timer "$HOME/.config/omarchy/plugins/shriar.task-timer"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
fi

# Put the widget on the bar the first time; leave an existing placement alone.
# Rescan first so the running shell discovers the freshly copied plugin.
if command -v omarchy >/dev/null 2>&1; then
  omarchy-shell -q shell rescanPlugins 2>/dev/null || true
  if [[ -f "$HOME/.config/omarchy/shell.json" ]] \
    && ! grep -q '"shriar.task-timer"' "$HOME/.config/omarchy/shell.json"; then
    for _ in 1 2 3 4 5 6 7 8 9 10; do
      if omarchy bar put shriar.task-timer --section right; then
        break
      fi
      sleep 0.5
    done
  fi
  # A running shell keeps the widget definition it loaded at login (file
  # changes don't recompile it reliably), so restart the shell to show this
  # widget version right away.
  if omarchy-shell -q shell ping >/dev/null 2>&1; then
    omarchy-restart-shell >/dev/null 2>&1 || true
  fi
fi

echo "Installed task-time-tracker to $HOME/.local/bin/task-time-tracker"
echo "Bar widget: shriar.task-timer (click it for Pause/Resume and Stop)"
