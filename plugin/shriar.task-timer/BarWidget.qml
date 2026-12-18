import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

BarWidget {
  id: root
  moduleName: "shriar.task-timer"

  // Published by the Rust app in state.json whenever a timer starts, pauses,
  // resumes, stops, or the active task is renamed.
  property bool timerRunning: false
  property bool timerPaused: false
  property string taskName: ""
  property double startedAt: 0
  property int baseElapsed: 0
  property int nowSecs: Math.floor(Date.now() / 1000)
  property bool popupOpen: false

  readonly property string displayTask: root.taskName.length > 0
    ? root.taskName
    : strings.t("untitled")
  readonly property string elapsed: root.formatElapsed(
    root.timerPaused
      ? root.baseElapsed
      : root.baseElapsed + Math.max(0, root.nowSecs - root.startedAt)
  )
  readonly property string icon: root.timerPaused ? "󱫞" : "󱎫"
  readonly property color popupText: Commons.Color.popups.text

  readonly property string runtimeDir: Quickshell.env("TASK_TIME_TRACKER_RUNTIME_DIR")
    || ((Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/task-time-tracker")
  readonly property string statePath: root.runtimeDir + "/state.json"

  // Always visible: shows the timer (or paused icon) with elapsed time while a
  // timer is active, and just the icon when idle.
  visible: true
  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  Translations {
    id: strings
    directory: Qt.resolvedUrl("i18n")
  }

  function close() {
    root.popupOpen = false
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
    if (parsed && parsed.running === true) {
      root.taskName = typeof parsed.task === "string" ? parsed.task : ""
      root.timerPaused = parsed.paused === true
      root.baseElapsed = typeof parsed.elapsedSecs === "number" ? parsed.elapsedSecs : 0
      root.startedAt = typeof parsed.startedAt === "number" ? parsed.startedAt : 0
      root.timerRunning = true
      root.nowSecs = Math.floor(Date.now() / 1000)
    } else {
      var wasActive = root.timerRunning
      root.timerRunning = false
      root.timerPaused = false
      root.taskName = ""
      root.baseElapsed = 0
      root.startedAt = 0
      if (wasActive) root.popupOpen = false
    }
  }

  function clearState() {
    root.timerRunning = false
    root.timerPaused = false
    root.taskName = ""
    root.baseElapsed = 0
    root.startedAt = 0
    root.popupOpen = false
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

  // Runs only while a timer is actively counting; paused timers stay frozen
  // at baseElapsed and request no periodic file reads.
  Timer {
    interval: 1000
    repeat: true
    running: root.timerRunning && !root.timerPaused
    triggeredOnStart: true
    onTriggered: root.nowSecs = Math.floor(Date.now() / 1000)
  }

  // The app creates state.json on its first timer event, which can be long
  // after the shell started. FileView cannot watch a missing file into
  // existence, so retry while idle; once a timer is active the file watcher
  // handles pause/resume/stop updates.
  Timer {
    interval: 2000
    repeat: true
    running: !root.timerRunning
    triggeredOnStart: true
    onTriggered: stateFile.reload()
  }

  WidgetButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    text: root.timerRunning
      ? root.icon + " " + root.elapsed
      : root.icon
    dimmed: root.timerPaused
    tooltipText: root.timerRunning
      ? strings.t(root.timerPaused ? "tooltip.paused" : "tooltip.running")
          .arg(root.displayTask).arg(root.elapsed)
      : strings.t("tooltip.idle")
    onPressed: function(mouseButton) {
      if (!root.bar) return
      if (mouseButton === Qt.RightButton) {
        if (root.timerRunning) root.bar.run("task-time-tracker stop")
        return
      }
      if (root.timerRunning) root.popupOpen = !root.popupOpen
      else root.bar.run("task-time-tracker open")
    }
  }

  PopupCard {
    id: popup
    anchorItem: root
    bar: root.bar
    owner: root
    open: root.popupOpen
    contentWidth: popup.fittedContentWidth(Style.space(280))
    contentHeight: popup.fittedContentHeight(content.implicitHeight)

    Column {
      id: content
      width: parent.width
      spacing: Style.space(8)

      Text {
        textFormat: Text.PlainText
        text: root.timerPaused
          ? strings.t("status.paused")
          : strings.t("status.tracking")
        color: root.popupText
        opacity: 0.7
        font.family: Style.font.family
        font.pixelSize: Style.font.bodySmall
      }

      Text {
        textFormat: Text.PlainText
        text: root.displayTask
        color: root.popupText
        font.family: Style.font.family
        font.pixelSize: Style.font.subtitle
        font.bold: true
        elide: Text.ElideRight
        width: parent.width
      }

      Text {
        textFormat: Text.PlainText
        text: root.elapsed
        color: root.timerPaused ? root.popupText : Commons.Color.accent
        opacity: root.timerPaused ? 0.65 : 1.0
        font.family: Style.font.family
        font.pixelSize: Style.font.display
        font.bold: true
      }

      Row {
        id: actions
        width: parent.width
        spacing: Style.space(8)

        Button {
          width: (parent.width - parent.spacing) / 2
          text: root.timerPaused
            ? strings.t("action.resume")
            : strings.t("action.pause")
          iconText: root.timerPaused ? "󰐊" : "󰏤"
          foreground: root.popupText
          accent: Commons.Color.accent
          bordered: true
          active: !root.timerPaused
          onClicked: if (root.bar) {
            root.bar.run(root.timerPaused
              ? "task-time-tracker resume"
              : "task-time-tracker pause")
          }
        }

        Button {
          width: (parent.width - parent.spacing) / 2
          text: strings.t("action.stop")
          iconText: "󰓛"
          foreground: root.popupText
          accent: Commons.Color.accent
          bordered: true
          onClicked: {
            if (root.bar) root.bar.run("task-time-tracker stop")
            root.close()
          }
        }
      }

      Button {
        width: parent.width
        text: strings.t("action.open")
        foreground: root.popupText
        accent: Commons.Color.accent
        bordered: false
        onClicked: {
          if (root.bar) root.bar.run("task-time-tracker open")
          root.close()
        }
      }
    }
  }
}
