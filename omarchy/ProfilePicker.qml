pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "Spaces.mjs" as Spaces

// Centered keyboard-first picker to open a new window of any browser profile
// right in the current space (`space-open-link --open-profile`).
PanelWindow {
  id: root

  property var controller: null

  readonly property var profiles: controller ? controller.profilePickerList : []
  property string query: ""
  readonly property var shown: Spaces.filterBrowserProfiles(profiles, query)
  property int current: 0

  readonly property color foreground: Commons.Color.popups.text
  readonly property color accent: Commons.Color.accent
  readonly property color selectedBackground: Commons.Color.menu.selectedBackground
  readonly property var borderSpec: Border.localOrSurfaceSpec("popups", "border", Commons.Color.popups.border, Commons.Color.popups.border, Style.normalBorderWidth)
  readonly property int edge: Style.spacing.md
  readonly property int rowHeight: Math.max(Style.spacing.popupRowHeight, Style.font.body + Style.spacing.controlPaddingY * 2)
  readonly property int badgeSize: Math.round(rowHeight * 0.75)

  readonly property string note: {
    if (!controller) return ""
    if (controller.profilePickerLoading) return "Loading profiles…"
    if (controller.profilePickerError) return controller.profilePickerError
    if (root.profiles.length === 0) return "No browser profiles found"
    return root.shown.length === 0 ? "No profile matches “" + root.query.trim() + "”" : ""
  }

  visible: !!controller && controller.profilePickerOpen && !!controller.profilePickerScreen
  screen: controller ? controller.profilePickerScreen : null
  anchors { top: true; bottom: true; left: true; right: true }
  exclusionMode: ExclusionMode.Ignore
  color: "transparent"
  WlrLayershell.namespace: "omarchy-spaces-profile"
  WlrLayershell.layer: WlrLayer.Overlay
  WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

  onVisibleChanged: {
    if (!visible) return
    root.setQuery("")
    Qt.callLater(function() { keys.forceActiveFocus() })
  }

  onProfilesChanged: root.current = 0
  onShownChanged: if (root.current >= root.shown.length) root.current = Math.max(0, root.shown.length - 1)
  onCurrentChanged: list.positionViewAtIndex(root.current, ListView.Contain)

  function setQuery(text) {
    root.query = text
    root.current = 0
  }

  function move(by) {
    var count = root.shown.length
    if (count > 0) root.current = (root.current + by + count) % count
  }

  function pick(index) {
    var row = root.shown[index]
    if (!row || root.note !== "") return
    root.controller.launchBrowserProfile(row.folder)
  }

  function quickSlot(key) {
    if (key >= Qt.Key_1 && key <= Qt.Key_9) return key - Qt.Key_1
    if (key === Qt.Key_0) return 9
    return -1
  }

  MouseArea {
    anchors.fill: parent
    acceptedButtons: Qt.AllButtons
    onPressed: root.controller.closeBrowserProfile()
  }

  Item {
    id: keys
    anchors.fill: parent
    focus: true
    Keys.priority: Keys.BeforeItem
    Keys.onPressed: function(event) {
      var ctrl = event.modifiers & Qt.ControlModifier
      var printable = event.text && event.text.length === 1 && !ctrl
          && event.text.charCodeAt(0) >= 32 && event.text.charCodeAt(0) !== 127
      if (event.key === Qt.Key_Escape) {
        if (root.query) root.setQuery("")
        else root.controller.closeBrowserProfile()
      } else if (event.key === Qt.Key_Up || event.key === Qt.Key_Backtab || (ctrl && event.key === Qt.Key_P)) {
        root.move(-1)
      } else if (event.key === Qt.Key_Down || event.key === Qt.Key_Tab || (ctrl && event.key === Qt.Key_N)) {
        root.move(1)
      } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
        if (!event.isAutoRepeat) root.pick(root.current)
      } else if (root.query === "" && !ctrl && !(event.modifiers & Qt.ShiftModifier) && root.quickSlot(event.key) >= 0 && root.quickSlot(event.key) < root.shown.length) {
        root.pick(root.quickSlot(event.key))
      } else if (Util.editsFilter(event, root.query)) {
        root.setQuery(Util.editedFilter(event, root.query))
      } else if (printable) {
        root.setQuery(root.query + event.text)
      } else {
        return
      }
      event.accepted = true
    }
  }

  BorderSurface {
    id: card
    x: Math.round((root.width - width) / 2)
    y: Math.round(root.height * 0.25)
    width: Math.min(Style.space(320), root.width - root.edge * 2)
    height: content.implicitHeight + contentTopInset + contentBottomInset
    color: Commons.Color.popups.background
    borderSpec: root.borderSpec
    radius: Style.cornerRadius
    padding: Style.spacing.xs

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

      Item {
        width: parent.width
        height: root.rowHeight

        Row {
          anchors.left: parent.left
          anchors.right: parent.right
          anchors.leftMargin: Style.spacing.controlPaddingX
          anchors.rightMargin: Style.spacing.controlPaddingX
          anchors.verticalCenter: parent.verticalCenter
          clip: true

          Text {
            visible: root.query !== ""
            width: Math.min(implicitWidth, parent.width - caret.width)
            textFormat: Text.PlainText
            text: root.query
            color: root.foreground
            font.family: Style.font.family
            font.pixelSize: Style.font.body
            elide: Text.ElideLeft
          }

          Rectangle {
            id: caret
            width: Math.max(1, Style.space(2))
            height: Style.font.body + Style.spacing.xxs
            anchors.verticalCenter: parent.verticalCenter
            color: root.accent

            SequentialAnimation on opacity {
              running: root.visible
              loops: Animation.Infinite
              alwaysRunToEnd: false
              NumberAnimation { to: 1; duration: 0 }
              PauseAnimation { duration: 530 }
              NumberAnimation { to: 0; duration: 0 }
              PauseAnimation { duration: 530 }
            }
          }

          Text {
            visible: root.query === ""
            leftPadding: Style.spacing.xxs
            textFormat: Text.PlainText
            text: "Open browser profile in this space"
            color: root.foreground
            opacity: 0.4
            font.family: Style.font.family
            font.pixelSize: Style.font.body
          }
        }
      }

      Rectangle {
        width: parent.width - Style.spacing.controlPaddingX * 2
        x: Style.spacing.controlPaddingX
        height: Math.max(1, Style.spacing.hairline)
        color: root.foreground
        opacity: 0.15
      }

      ListView {
        id: list
        visible: root.note === ""
        width: parent.width
        height: Math.min(contentHeight, root.height * 0.5)
        model: root.shown
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        currentIndex: -1

        delegate: Rectangle {
          id: item
          required property var modelData
          required property int index
          readonly property bool hot: index === root.current
          readonly property color hue: root.controller
            ? (Spaces.badgeColor(modelData.label, root.controller.palette) || root.foreground)
            : root.foreground
          readonly property string slotHint: root.query === "" && index < 10 ? String((index + 1) % 10) : ""

          width: list.width
          height: root.rowHeight
          radius: Style.cornerRadius
          color: hot ? Style.hoverFillFor(root.foreground, root.accent) : "transparent"

          Rectangle {
            id: badge
            x: Style.spacing.controlPaddingX
            anchors.verticalCenter: parent.verticalCenter
            width: root.badgeSize
            height: root.badgeSize
            radius: Math.round(root.badgeSize / 4)
            color: Qt.rgba(item.hue.r, item.hue.g, item.hue.b, 0.16)

            Text {
              anchors.centerIn: parent
              textFormat: Text.PlainText
              text: Spaces.monogram(item.modelData.label)
              color: item.hue
              font.family: Style.font.family
              font.pixelSize: Math.round(root.badgeSize * 0.42)
              font.bold: true
            }
          }

          Text {
            anchors.left: badge.right
            anchors.leftMargin: Style.spacing.controlGap
            anchors.right: slotHintText.visible ? slotHintText.left : parent.right
            anchors.rightMargin: slotHintText.visible ? Style.spacing.sm : Style.spacing.controlPaddingX
            anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: item.modelData.label
            color: item.hot ? Style.hoverStateColor(root.foreground, root.accent) : root.foreground
            font.family: Style.font.family
            font.pixelSize: Style.font.body
            elide: Text.ElideRight
          }

          Text {
            id: slotHintText
            visible: item.slotHint !== ""
            anchors.right: parent.right
            anchors.rightMargin: Style.spacing.controlPaddingX
            anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: item.slotHint
            color: item.hot ? Style.hoverStateColor(root.foreground, root.accent) : root.foreground
            opacity: item.hot ? 0.7 : 0.4
            font.family: Style.font.family
            font.pixelSize: Style.font.body
          }

          MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onPositionChanged: root.current = item.index
            onClicked: root.pick(item.index)
          }
        }
      }

      Text {
        visible: root.note !== ""
        width: parent.width
        leftPadding: Style.spacing.controlPaddingX
        rightPadding: Style.spacing.controlPaddingX
        topPadding: Style.spacing.controlPaddingY
        bottomPadding: Style.spacing.controlPaddingY
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        text: root.note
        color: root.foreground
        opacity: 0.7
        font.family: Style.font.family
        font.pixelSize: Style.font.body
      }
    }
  }
}
