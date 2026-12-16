import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Ui

BarWidget {
  id: root
  moduleName: "shriar.task-timer"

  // Published by the Rust app in state.json whenever a timer starts, stops,
  // or the running task is renamed.
  property bool timerRunning: false
  property string taskName: ""
  property double startedAt: 0
  property int nowSecs: Math.floor(Date.now() / 1000)

  readonly property string displayTask: root.taskName.length > 0
    ? root.taskName
    : strings.t("untitled")
  readonly property string shortTask: root.displayTask.length > 22
    ? root.displayTask.slice(0, 21) + "…"
    : root.displayTask
  readonly property string elapsed: root.formatElapsed(Math.max(0, root.nowSecs - root.startedAt))

  readonly property string runtimeDir: Quickshell.env("TASK_TIME_TRACKER_RUNTIME_DIR")
    || ((Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/task-time-tracker")
  readonly property string statePath: root.runtimeDir + "/state.json"

  visible: root.timerRunning
  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  Translations {
    id: strings
    directory: Qt.resolvedUrl("i18n")
  }

  function formatElapsed(total) {
    var s = Math.max(0, Math.floor(total))
    var h = Math.floor(s / 3600)
    var m = Math.floor((s % 3600) / 60)
    var sec = s % 60
    var hh = h < 10 ? "0" + h : String(h)
    var mm = m < 10 ? "0" + m : String(m)
    var ss = sec < 10 ? "0" + sec : String(sec)
    return hh + ":" + mm + ":" + ss
  }

  function applyState() {
    var parsed = null
    try {
      parsed = JSON.parse(stateFile.text())
    } catch (e) {
      parsed = null
    }
    if (parsed && parsed.running === true && typeof parsed.startedAt === "number") {
      root.taskName = typeof parsed.task === "string" ? parsed.task : ""
      root.startedAt = parsed.startedAt
      root.timerRunning = true
      root.nowSecs = Math.floor(Date.now() / 1000)
    } else {
      root.timerRunning = false
      root.taskName = ""
      root.startedAt = 0
    }
  }

  function clearState() {
    root.timerRunning = false
    root.taskName = ""
    root.startedAt = 0
  }

  FileView {
    id: stateFile
    path: root.statePath
    watchChanges: true
    atomicWrites: true
    printErrors: false
    onLoaded: root.applyState()
    onLoadFailed: root.clearState()
    onFileChanged: reload()
  }

  // Runs only while a timer is active; the elapsed figure is computed from
  // startedAt, so no file reads happen on each tick.
  Timer {
    interval: 1000
    repeat: true
    running: root.timerRunning
    triggeredOnStart: true
    onTriggered: root.nowSecs = Math.floor(Date.now() / 1000)
  }

  WidgetButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    text: root.timerRunning
      ? "󱎫 " + root.elapsed + (root.shortTask.length > 0 ? "  " + root.shortTask : "")
      : ""
    tooltipText: root.timerRunning
      ? strings.t("tooltip.running").arg(root.displayTask).arg(root.elapsed)
      : strings.t("tooltip.idle")
    onPressed: function(mouseButton) {
      if (!root.bar) return
      if (mouseButton === Qt.RightButton) root.bar.run("task-time-tracker stop")
      else root.bar.run("task-time-tracker open")
    }
  }
}
