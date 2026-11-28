pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "Spaces.mjs" as Spaces

// The Settings screen (Controller.qml's `settingsOpen`): the gear in the
// sidebar's header opens it beside the sidebar, `settings` through the shell
// opens it too. It is drawn from what `space config schema --json` lists
// (Spaces.parseSchema, Spaces.settingsItems), so a setting that command knows
// needs nothing here: a switch is a tick box, a choice a list of radio rows
// (Spaces.toggled). Each change is written to the
// config at once, by `space config set`, and a write that fails says why under
// its setting. Made for the keyboard as the pickers are: Up and Down (or Tab,
// Ctrl+N and Ctrl+P) move through the rows that can be changed, Space or Enter
// changes one, and Escape closes it. Like them it has a surface of its own
// above the windows: a click outside the card closes it.
PanelWindow {
  id: root

  property var controller: null
  property var sidebar: null

  readonly property var items: controller ? controller.settingsItems : []
  readonly property var values: controller ? controller.settingsValues : ({})
  readonly property var errors: controller ? controller.settingsErrors : ({})
  // The item the cursor is on, in `items`.
  property int current: -1

  readonly property color foreground: Commons.Color.popups.text
  readonly property color accent: Commons.Color.accent
  readonly property var borderSpec: Border.localOrSurfaceSpec("popups", "border", Commons.Color.popups.border, Commons.Color.popups.border, Style.normalBorderWidth)
  readonly property int edge: Style.spacing.md
  readonly property int rowHeight: Math.max(Style.spacing.popupRowHeight, Style.font.body + Style.spacing.controlPaddingY * 2)
  readonly property int sectionHeight: Math.round(rowHeight * 0.8)
  readonly property int boxSize: Math.round(rowHeight * 0.5)

  visible: !!controller && controller.settingsOpen && !!controller.settingsScreen
  screen: controller ? controller.settingsScreen : null
  anchors { top: true; bottom: true; left: true; right: true }
  exclusionMode: ExclusionMode.Ignore
  color: "transparent"
  WlrLayershell.namespace: "omarchy-spaces-settings"
  WlrLayershell.layer: WlrLayer.Overlay
  WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

  onVisibleChanged: {
    if (!visible) return
    root.current = Spaces.firstFocus(root.items)
    Qt.callLater(function() { keys.forceActiveFocus() })
  }

  // The cursor stays where it is when the rows are read again, if it still
  // can; else it goes to the first row.
  onItemsChanged: {
    if (root.current < 0 || root.current >= root.items.length || !Spaces.canFocus(root.items[root.current])) {
      root.current = Spaces.firstFocus(root.items)
    }
  }

  onCurrentChanged: {
    if (root.current < 0) return
    // Going up, the section and the heading come into view with the row.
    list.positionViewAtIndex(Spaces.leadIn(root.items, root.current), ListView.Contain)
    list.positionViewAtIndex(root.current, ListView.Contain)
  }

  // Moves the cursor one step: "up" or "down".
  function step(dir) {
    root.current = Spaces.moveCursor(root.items, root.current, dir)
  }

  function place(index) {
    root.current = index
  }

  function change(index) {
    var option = root.items[index]
    if (option && option.kind === "option" && root.controller) root.controller.changeSetting(option.key, option.value)
  }

  // Anywhere outside the card closes it.
  MouseArea {
    anchors.fill: parent
    acceptedButtons: Qt.AllButtons
    onPressed: root.controller.closeSettings()
  }

  Item {
    id: keys
    anchors.fill: parent
    focus: true
    Keys.priority: Keys.BeforeItem
    Keys.onPressed: function(event) {
      var ctrl = event.modifiers & Qt.ControlModifier
      if (event.key === Qt.Key_Escape) {
        root.controller.closeSettings()
      } else if (event.key === Qt.Key_Up || event.key === Qt.Key_Backtab || (ctrl && event.key === Qt.Key_P)) {
        root.step("up")
      } else if (event.key === Qt.Key_Down || event.key === Qt.Key_Tab || (ctrl && event.key === Qt.Key_N)) {
        root.step("down")
      } else if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
        if (!event.isAutoRepeat) root.change(root.current)
      } else {
        return
      }
      event.accepted = true
    }
  }

  BorderSurface {
    id: card
    // Beside the sidebar, as far down as the bar. The sidebar is expanded
    // only on its own screen; on another it is the rail's room, if it shows.
    readonly property bool sidebarHere: !!root.sidebar && root.sidebar.opened && !!root.sidebar.screen && !!root.screen && root.sidebar.screen.name === root.screen.name
    x: (root.sidebar ? (sidebarHere ? root.sidebar.panelWidth : root.sidebar.railRoom) : 0) + root.edge
    y: Style.bar.sizeHorizontal + root.edge
    width: Math.min(Style.space(320), root.width - x - root.edge)
    height: content.implicitHeight + contentTopInset + contentBottomInset
    color: Commons.Color.popups.background
    borderSpec: root.borderSpec
    radius: Style.cornerRadius
    padding: Style.spacing.xs

    // Clicks inside stay in the card.
    MouseArea {
      anchors.fill: parent
      acceptedButtons: Qt.AllButtons
    }

    Column {
      id: content
      x: card.contentLeftInset
      y: card.contentTopInset
      width: card.width - card.contentLeftInset - card.contentRightInset
      spacing: Style.spacing.xxs

      Text {
        width: parent.width
        height: root.rowHeight
        leftPadding: Style.spacing.controlPaddingX
        verticalAlignment: Text.AlignVCenter
        textFormat: Text.PlainText
        text: "Settings"
        color: root.foreground
        opacity: 0.5
        font.family: Style.font.family
        font.pixelSize: Style.font.body
      }

      Rectangle {
        width: parent.width - Style.spacing.controlPaddingX * 2
        x: Style.spacing.controlPaddingX
        height: Math.max(1, Style.spacing.hairline)
        color: root.foreground
        opacity: 0.15
      }

      Text {
        visible: !!root.controller && root.controller.settingsReadError !== ""
        width: parent.width
        leftPadding: Style.spacing.controlPaddingX
        rightPadding: Style.spacing.controlPaddingX
        topPadding: Style.spacing.xxs
        bottomPadding: Style.spacing.xxs
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        text: root.controller ? root.controller.settingsReadError : ""
        color: root.foreground
        opacity: 0.8
        font.family: Style.font.family
        font.pixelSize: Style.font.bodySmall
      }

      ListView {
        id: list
        width: parent.width
        // Scrolls when there are more settings than fit.
        height: Math.min(contentHeight, root.height - card.y - root.edge * 2 - root.rowHeight * 2)
        model: root.items
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        // Every row is made, so the height is the real one.
        cacheBuffer: 100000
        // The cursor places the view.
        currentIndex: -1

        delegate: Item {
          id: item
          required property var modelData
          required property int index
          readonly property string kind: modelData.kind
          readonly property bool isOption: kind === "option"
          readonly property bool hot: isOption && index === root.current
          readonly property bool on: isOption && Spaces.isOn(modelData, root.values)
          readonly property bool radio: isOption && modelData.type === "choice"
          readonly property string error: modelData.key ? (root.errors[modelData.key] || modelData.problem || "") : ""

          width: list.width
          height: kind === "section" ? root.sectionHeight + (index > 0 ? Style.spacing.md : 0)
            : kind === "heading" ? heading.implicitHeight
            : Math.max(root.rowHeight, optionText.implicitHeight + Style.spacing.xxs * 2)

          // A section's title.
          Text {
            id: sectionTitle
            visible: item.kind === "section"
            anchors.bottom: parent.bottom
            width: parent.width
            height: root.sectionHeight
            leftPadding: Style.spacing.controlPaddingX
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: item.kind === "section" ? item.modelData.title : ""
            color: root.accent
            opacity: 0.9
            font.family: Style.font.family
            font.pixelSize: Style.font.bodySmall
            font.bold: true
          }

          // The name of a choice, its help, and why a write of it failed.
          Column {
            id: heading
            visible: item.kind === "heading"
            width: parent.width
            topPadding: Style.spacing.xxs

            Text {
              width: parent.width
              leftPadding: Style.spacing.controlPaddingX
              rightPadding: Style.spacing.controlPaddingX
              wrapMode: Text.Wrap
              textFormat: Text.PlainText
              text: item.kind === "heading" ? item.modelData.name : ""
              color: root.foreground
              opacity: 0.8
              font.family: Style.font.family
              font.pixelSize: Style.font.body
            }

            Text {
              visible: text !== ""
              width: parent.width
              leftPadding: Style.spacing.controlPaddingX
              rightPadding: Style.spacing.controlPaddingX
              wrapMode: Text.Wrap
              textFormat: Text.PlainText
              text: item.kind === "heading" ? item.modelData.help : ""
              color: root.foreground
              opacity: 0.5
              font.family: Style.font.family
              font.pixelSize: Style.font.bodySmall
            }

            Text {
              visible: text !== "" && item.kind === "heading"
              width: parent.width
              leftPadding: Style.spacing.controlPaddingX
              rightPadding: Style.spacing.controlPaddingX
              wrapMode: Text.Wrap
              textFormat: Text.PlainText
              text: item.kind === "heading" ? item.error : ""
              color: root.foreground
              opacity: 0.8
              font.family: Style.font.family
              font.pixelSize: Style.font.bodySmall
            }
          }

          // A row that can be changed.
          Rectangle {
            visible: item.isOption
            anchors.fill: parent
            radius: Style.cornerRadius
            color: item.hot ? Style.hoverFillFor(root.foreground, root.accent) : "transparent"

            // The tick box, or the radio of a choice.
            Rectangle {
              id: box
              x: Style.spacing.controlPaddingX
              anchors.verticalCenter: parent.verticalCenter
              width: root.boxSize
              height: root.boxSize
              radius: item.radio ? Math.round(root.boxSize / 2) : Math.round(root.boxSize / 4)
              color: item.on && !item.radio ? root.accent : "transparent"
              border.width: Math.max(1, Style.spacing.hairline)
              border.color: item.on ? root.accent : Qt.rgba(root.foreground.r, root.foreground.g, root.foreground.b, 0.5)

              Text {
                visible: item.on && !item.radio
                anchors.centerIn: parent
                textFormat: Text.PlainText
                text: "✓"
                color: Commons.Color.popups.background
                font.family: Style.font.family
                font.pixelSize: Math.round(root.boxSize * 0.8)
                font.bold: true
              }

              Rectangle {
                visible: item.on && item.radio
                anchors.centerIn: parent
                width: Math.round(root.boxSize * 0.5)
                height: width
                radius: width / 2
                color: root.accent
              }
            }

            Column {
              id: optionText
              anchors.left: box.right
              anchors.leftMargin: Style.spacing.controlGap
              anchors.right: parent.right
              anchors.rightMargin: Style.spacing.controlPaddingX
              anchors.verticalCenter: parent.verticalCenter

              Text {
                width: parent.width
                textFormat: Text.PlainText
                text: item.isOption ? item.modelData.name : ""
                color: item.hot ? Style.hoverStateColor(root.foreground, root.accent) : root.foreground
                font.family: Style.font.family
                font.pixelSize: Style.font.body
                elide: Text.ElideRight
              }

              // A switch's help, and why a write of it failed.
              Text {
                visible: text !== ""
                width: parent.width
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: item.isOption ? item.modelData.help : ""
                color: root.foreground
                opacity: 0.5
                font.family: Style.font.family
                font.pixelSize: Style.font.bodySmall
              }

              Text {
                visible: text !== ""
                width: parent.width
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: item.isOption && item.modelData.type === "bool" ? item.error : ""
                color: root.foreground
                opacity: 0.8
                font.family: Style.font.family
                font.pixelSize: Style.font.bodySmall
              }
            }

            MouseArea {
              anchors.fill: parent
              hoverEnabled: true
              cursorShape: Qt.PointingHandCursor
              onPositionChanged: root.place(item.index)
              onClicked: root.change(item.index)
            }
          }
        }
      }
    }
  }
}
