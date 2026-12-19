import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

BarWidget {
  id: root
  moduleName: "shriar.task-timer"

  // Published by the Rust app in state.json whenever a timer starts, pauses,
  // resumes, stops, or the active task is renamed. While idle it also carries
  // `idleSince` and the active projects to offer in the reminder popup.
  property bool timerRunning: false
  property bool timerPaused: false
  property string taskName: ""
  property double startedAt: 0
  property int baseElapsed: 0
  property int nowSecs: Math.floor(Date.now() / 1000)
  property bool popupOpen: false

  // Active pomodoro (a 25 minute focus block or its break) published by the
  // app alongside the timer state.
  property bool pomodoroActive: false
  property string pomodoroPhase: "focus"
  property string pomodoroTask: ""
  property double pomodoroEndsAt: 0
  property int pomodoroRemaining: 0
  property int pomodoroTotal: 0
  property bool pomodoroPaused: false

  // Record-time reminder: after `reminderDelaySecs` with no timer running, a
  // small popup opens from the bar listing active projects to start (or to
  // log time). It opens once per idle stretch and never takes keyboard focus.
  readonly property int reminderDelaySecs: 300
  property double idleSince: -1
  property var projects: []
  // The idleSince value this widget already handled (prompted or skipped).
  property double promptedFor: -1
  // True while the reminder is active: it stays on screen (reclaiming the bar
  // popout after another widget's popup closes) until a timer starts or the
  // user closes it.
  property bool reminderOpen: false
  // True while the reminder is hidden only because another popout took over.
  property bool reminderSwitched: false
  property bool loadedOnce: false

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
  readonly property bool pomodoroFocus: root.pomodoroActive && root.pomodoroPhase === "focus"
  readonly property bool pomodoroBreak: root.pomodoroActive && root.pomodoroPhase === "break"
  // Whole seconds left in the pomodoro phase (frozen while paused).
  readonly property int pomodoroLeft: root.pomodoroPaused
    ? root.pomodoroRemaining
    : Math.max(0, Math.floor(root.pomodoroEndsAt - root.nowSecs))
  readonly property string pomodoroClock: root.formatCountdown(root.pomodoroLeft)
  readonly property real pomodoroFraction: root.pomodoroTotal > 0
    ? Math.max(0, Math.min(1, (root.pomodoroTotal - root.pomodoroLeft) / root.pomodoroTotal))
    : 0
  readonly property string displayPomodoroTask: root.pomodoroTask.length > 0
    ? root.pomodoroTask
    : strings.t("untitled")
  // "running" while a timer counts, "break" during a pomodoro break, otherwise
  // the idle reminder card.
  readonly property string popupMode: root.timerRunning
    ? "running"
    : (root.pomodoroBreak ? "break" : "reminder")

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
    root.reminderOpen = false
    root.reminderSwitched = false
    root.popupOpen = false
  }

  // The bar asks the current popout to step aside when another widget opens
  // its popup. The reminder isn't dismissed by that: it only hides and comes
  // back once the bar has no other popout open.
  function closeForPopoutSwitch() {
    if (root.reminderOpen && root.timerRunning === false) {
      root.popupOpen = false
      root.reminderSwitched = true
    } else {
      root.close()
    }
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

  function formatCountdown(total) {
    var s = Math.max(0, Math.floor(total))
    var h = Math.floor(s / 3600)
    var m = Math.floor((s % 3600) / 60)
    var sec = s % 60
    var mm = m < 10 ? "0" + m : String(m)
    var ss = sec < 10 ? "0" + sec : String(sec)
    return h > 0 ? h + ":" + mm + ":" + ss : mm + ":" + ss
  }

  function applyPomodoro(parsed) {
    var pm = parsed && typeof parsed.pomodoro === "object" && parsed.pomodoro !== null
      ? parsed.pomodoro
      : null
    if (!pm) {
      root.pomodoroActive = false
      root.pomodoroPhase = "focus"
      root.pomodoroTask = ""
      root.pomodoroEndsAt = 0
      root.pomodoroRemaining = 0
      root.pomodoroTotal = 0
      root.pomodoroPaused = false
      return
    }
    root.pomodoroActive = true
    root.pomodoroPhase = pm.phase === "break" ? "break" : "focus"
    root.pomodoroTask = typeof pm.task === "string" ? pm.task : ""
    root.pomodoroEndsAt = typeof pm.endsAt === "number" ? pm.endsAt : 0
    root.pomodoroRemaining = typeof pm.remainingSecs === "number" ? pm.remainingSecs : 0
    root.pomodoroTotal = typeof pm.totalSecs === "number" ? pm.totalSecs : 0
    root.pomodoroPaused = pm.paused === true
  }

  function applyState() {
    var parsed = null
    try {
      parsed = JSON.parse(stateFile.text())
    } catch (e) {
      parsed = null
    }
    root.applyPomodoro(parsed)
    if (parsed && parsed.running === true) {
      root.taskName = typeof parsed.task === "string" ? parsed.task : ""
      root.timerPaused = parsed.paused === true
      root.baseElapsed = typeof parsed.elapsedSecs === "number" ? parsed.elapsedSecs : 0
      root.startedAt = typeof parsed.startedAt === "number" ? parsed.startedAt : 0
      root.timerRunning = true
      root.nowSecs = Math.floor(Date.now() / 1000)
      // A timer is now active: the idle stretch is over, so a reminder closes
      // and the next idle stretch gets its own reminder.
      root.idleSince = -1
      root.projects = []
      root.promptedFor = -1
      if (root.reminderOpen) root.close()
    } else {
      var wasActive = root.timerRunning
      root.timerRunning = false
      root.timerPaused = false
      root.taskName = ""
      root.baseElapsed = 0
      root.startedAt = 0
      if (wasActive) root.close()
      var since = parsed && typeof parsed.idleSince === "number" ? parsed.idleSince : -1
      var list = parsed && Array.isArray(parsed.projects) ? parsed.projects : []
      if (since !== root.idleSince) root.promptedFor = -1
      root.idleSince = since
      root.projects = list
      if (since <= 0 || list.length === 0) {
        if (root.reminderOpen) root.close()
      } else if (!root.loadedOnce
          && Math.floor(Date.now() / 1000) - since >= root.reminderDelaySecs) {
        // The shell reloaded while already idle: don't pop up for a stretch
        // that began before this widget instance existed.
        root.promptedFor = since
      }
      root.maybeOpenReminder()
    }
    root.loadedOnce = true
  }

  function maybeOpenReminder() {
    if (root.timerRunning || root.pomodoroActive || root.popupOpen) return
    if (root.reminderOpen && root.reminderSwitched) {
      // Hidden only because another popout was open; take the popout back
      // once the bar is free again.
      if (root.bar && root.bar.activePopout) return
      root.reminderSwitched = false
      root.popupOpen = true
      return
    }
    if (root.idleSince <= 0 || root.projects.length === 0) return
    if (root.promptedFor === root.idleSince) return
    if (Math.floor(Date.now() / 1000) - root.idleSince < root.reminderDelaySecs) return
    root.promptedFor = root.idleSince
    root.reminderOpen = true
    root.reminderSwitched = false
    root.popupOpen = true
  }

  function clearState() {
    root.timerRunning = false
    root.timerPaused = false
    root.taskName = ""
    root.baseElapsed = 0
    root.startedAt = 0
    root.idleSince = -1
    root.projects = []
    root.promptedFor = -1
    root.applyPomodoro(null)
    root.close()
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

  // Runs while a timer counts or a pomodoro countdown ticks; paused timers
  // and paused pomodoros stay frozen and request no periodic file reads.
  Timer {
    interval: 1000
    repeat: true
    running: (root.timerRunning && !root.timerPaused)
      || (root.pomodoroActive && root.pomodoroEndsAt > 0)
    triggeredOnStart: true
    onTriggered: root.nowSecs = Math.floor(Date.now() / 1000)
  }

  // The app creates state.json on its first timer event, which can be long
  // after the shell started. FileView cannot watch a missing file into
  // existence, so retry while idle; once a timer is active the file watcher
  // handles pause/resume/stop updates. The same tick opens the idle reminder
  // once five minutes have passed.
  Timer {
    interval: 2000
    repeat: true
    running: !root.timerRunning && !root.pomodoroActive
    triggeredOnStart: true
    onTriggered: {
      stateFile.reload()
      root.maybeOpenReminder()
    }
  }

  WidgetButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    text: root.pomodoroActive
      ? (root.pomodoroBreak ? "󰅶 " : (root.pomodoroPaused ? "󱫞 " : "󱎫 ")) + root.pomodoroClock
      : (root.timerRunning ? root.icon + " " + root.elapsed : root.icon)
    dimmed: root.pomodoroActive
      ? (root.pomodoroFocus && root.pomodoroPaused)
      : root.timerPaused
    tooltipText: root.pomodoroActive
      ? (root.pomodoroBreak
          ? strings.t("tooltip.break").arg(root.pomodoroClock)
          : (root.pomodoroPaused
              ? strings.t("tooltip.pomodoro_paused")
                  .arg(root.displayPomodoroTask).arg(root.pomodoroClock)
              : strings.t("tooltip.pomodoro")
                  .arg(root.displayPomodoroTask).arg(root.pomodoroClock)))
      : (root.timerRunning
          ? strings.t(root.timerPaused ? "tooltip.paused" : "tooltip.running")
              .arg(root.displayTask).arg(root.elapsed)
          : strings.t("tooltip.idle"))
    onPressed: function(mouseButton) {
      if (!root.bar) return
      if (mouseButton === Qt.RightButton) {
        if (root.timerRunning || root.pomodoroActive) root.bar.run("task-time-tracker stop")
        return
      }
      if (root.timerRunning || root.pomodoroActive) root.popupOpen = !root.popupOpen
      else if (root.reminderOpen || root.popupOpen) root.close()
      else root.bar.run("task-time-tracker open")
    }
  }

  PopupCard {
    id: popup
    anchorItem: root
    bar: root.bar
    owner: root
    open: root.popupOpen
    // The reminder is passive: it must not take keyboard focus from whatever
    // the user is typing in, so only the timer/break popups grab input.
    triggerMode: root.popupMode === "reminder" ? "hover" : "click"
    contentWidth: popup.fittedContentWidth(Style.space(root.popupMode === "reminder" ? 300 : 280))
    contentHeight: popup.fittedContentHeight(
      root.popupMode === "running"
        ? runningContent.implicitHeight
        : (root.popupMode === "break" ? breakContent.implicitHeight : reminderContent.implicitHeight))

    Column {
      id: runningContent
      visible: root.popupMode === "running"
      width: parent.width
      spacing: Style.space(8)

      Text {
        textFormat: Text.PlainText
        text: root.pomodoroFocus
          ? strings.t("status.pomodoro")
          : (root.timerPaused ? strings.t("status.paused") : strings.t("status.tracking"))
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
        text: root.pomodoroFocus ? root.pomodoroClock : root.elapsed
        color: root.timerPaused ? root.popupText : Commons.Color.accent
        opacity: root.timerPaused ? 0.65 : 1.0
        font.family: Style.font.family
        font.pixelSize: Style.font.display
        font.bold: true
      }

      Rectangle {
        visible: root.pomodoroFocus
        width: parent.width
        height: 4
        radius: 2
        color: Qt.rgba(root.popupText.r, root.popupText.g, root.popupText.b, 0.15)

        Rectangle {
          width: parent.width * root.pomodoroFraction
          height: parent.height
          radius: 2
          color: root.timerPaused ? root.popupText : Commons.Color.accent
          opacity: root.timerPaused ? 0.5 : 1.0
        }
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

    Column {
      id: breakContent
      visible: root.popupMode === "break"
      width: parent.width
      spacing: Style.space(8)

      Text {
        textFormat: Text.PlainText
        text: strings.t("status.break")
        color: root.popupText
        opacity: 0.7
        font.family: Style.font.family
        font.pixelSize: Style.font.bodySmall
      }

      Text {
        textFormat: Text.PlainText
        text: root.displayPomodoroTask
        color: root.popupText
        font.family: Style.font.family
        font.pixelSize: Style.font.subtitle
        font.bold: true
        elide: Text.ElideRight
        width: parent.width
      }

      Text {
        textFormat: Text.PlainText
        text: root.pomodoroClock
        color: root.popupText
        opacity: 0.8
        font.family: Style.font.family
        font.pixelSize: Style.font.display
        font.bold: true
      }

      Rectangle {
        width: parent.width
        height: 4
        radius: 2
        color: Qt.rgba(root.popupText.r, root.popupText.g, root.popupText.b, 0.15)

        Rectangle {
          width: parent.width * root.pomodoroFraction
          height: parent.height
          radius: 2
          color: root.popupText
          opacity: 0.55
        }
      }

      Button {
        width: parent.width
        text: strings.t("action.skip_break")
        iconText: "󰓛"
        foreground: root.popupText
        accent: Commons.Color.accent
        bordered: true
        onClicked: {
          if (root.bar) root.bar.run("task-time-tracker stop")
          root.close()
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

    Column {
      id: reminderContent
      visible: root.popupMode === "reminder"
      width: parent.width
      spacing: Style.space(8)

      Item {
        width: parent.width
        height: Style.space(24)

        Text {
          anchors.left: parent.left
          anchors.verticalCenter: parent.verticalCenter
          textFormat: Text.PlainText
          text: strings.t("reminder.title")
          color: root.popupText
          font.family: Style.font.family
          font.pixelSize: Style.font.subtitle
          font.bold: true
        }

        Button {
          anchors.right: parent.right
          anchors.verticalCenter: parent.verticalCenter
          width: Style.space(24)
          height: Style.space(24)
          text: "×"
          tooltipText: strings.t("action.close")
          foreground: root.popupText
          accent: Commons.Color.accent
          horizontalPadding: 0
          verticalPadding: 0
          onClicked: root.close()
        }
      }

      Text {
        textFormat: Text.PlainText
        text: strings.t("reminder.hint").arg(Math.round(root.reminderDelaySecs / 60))
        color: root.popupText
        opacity: 0.7
        wrapMode: Text.WordWrap
        width: parent.width
        font.family: Style.font.family
        font.pixelSize: Style.font.bodySmall
      }

      Flickable {
        id: projectList
        width: parent.width
        height: Math.min(projectColumn.implicitHeight,
          Style.space(32) * 6 + Style.space(4) * 5)
        contentWidth: width
        contentHeight: projectColumn.implicitHeight
        clip: true
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds
        flickableDirection: Flickable.VerticalFlick

        ScrollBar.vertical: ScrollBar {
          id: projectScroll
          policy: ScrollBar.AsNeeded
        }

        WheelScroll {
          flickable: projectList
          stepHeight: Style.space(32) + Style.space(4)
        }

        Column {
          id: projectColumn
          width: projectList.width - (projectList.interactive
            ? projectScroll.width + Style.space(4) : 0)
          spacing: Style.space(4)

          Repeater {
            model: root.projects
            delegate: Item {
              id: projectRow
              width: projectColumn.width
              height: Style.space(32)

              Button {
                anchors.fill: parent
                bordered: true
                leftAlign: true
                text: ""
                foreground: root.popupText
                accent: Commons.Color.accent
                onClicked: {
                  if (root.bar) root.bar.run("task-time-tracker start " + modelData.id)
                  root.close()
                }
              }

              Item {
                id: rowInner
                x: Style.space(10) + (modelData.sub === true ? Style.space(14) : 0)
                anchors.verticalCenter: parent.verticalCenter
                width: projectRow.width - x - Style.space(10)
                height: Style.space(16)

                Rectangle {
                  width: 4
                  height: parent.height
                  radius: 2
                  color: modelData.color ? modelData.color : Commons.Color.accent
                }

                Text {
                  textFormat: Text.PlainText
                  text: (modelData.sub === true ? "└ " : "") + modelData.name
                  color: root.popupText
                  font.family: Style.font.family
                  font.pixelSize: Style.font.bodySmall
                  elide: Text.ElideRight
                  anchors.left: parent.left
                  anchors.leftMargin: 4 + Style.space(8)
                  anchors.right: parent.right
                  anchors.verticalCenter: parent.verticalCenter
                }
              }
            }
          }
        }
      }

      Button {
        width: parent.width
        text: strings.t("action.log")
        iconText: "󰃰"
        foreground: root.popupText
        accent: Commons.Color.accent
        bordered: true
        onClicked: {
          if (root.bar) root.bar.run("task-time-tracker log")
          root.close()
        }
      }
    }
  }
}
