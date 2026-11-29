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
//
// The settings are on pages, a row of tabs along the top (Spaces.schemaPages,
// from the schema's `page` of each section), and only the page shown is drawn;
// the card is as tall as it needs, up to the screen, and a page longer than
// that scrolls with the cursor. Ctrl+Tab and Ctrl+Shift+Tab switch page, as do
// Left and Right with the cursor on the tabs, which Up from the first row
// reaches.
PanelWindow {
  id: root

  property var controller: null
  property var sidebar: null

  readonly property var items: controller ? controller.settingsItems : []
  readonly property var values: controller ? controller.settingsValues : ({})
  readonly property var errors: controller ? controller.settingsErrors : ({})
  // The item the cursor is on, in `items`.
  property int current: -1
  // Whether the cursor is on the row of tabs, not in the page.
  property bool onTabs: false
  readonly property var pages: controller ? controller.settingsPages : []
  readonly property string page: controller ? controller.settingsPage : ""
  readonly property bool tabsShown: pages.length > 1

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
    root.onTabs = false
    list.positionViewAtBeginning()
    Qt.callLater(function() { keys.forceActiveFocus() })
  }

  // Another page starts at its first row, from the top.
  onPageChanged: {
    root.current = Spaces.firstFocus(root.items)
    list.positionViewAtBeginning()
  }

  // The cursor stays where it is when the rows are read again, if it still
  // can; else it goes to the first row. The list is laid out again first, so
  // the cursor is brought into view after.
  onItemsChanged: {
    Qt.callLater(root.reveal)
    if (root.current < 0 || root.current >= root.items.length || !Spaces.canFocus(root.items[root.current])) {
      root.current = Spaces.firstFocus(root.items)
    }
  }

  // Scrolls the list so the cursor shows. Only the keyboard (and a re-read
  // of the rows) does this, never the mouse: hovering must not move the list
  // under the pointer.
  function reveal() {
    if (root.current < 0 || root.onTabs) return
    // The section and the heading come into view with the row.
    list.positionViewAtIndex(Spaces.leadIn(root.items, root.current), ListView.Contain)
    list.positionViewAtIndex(root.current, ListView.Contain)
  }

  // Shows the page `by` (1 or -1) from this one.
  function turnPage(by) {
    if (!root.tabsShown || !root.controller) return
    root.controller.showSettingsPage(Spaces.pageAfter(root.pages, root.page, by))
  }

  // Moves the cursor one step: "up", "down", "left" or "right".
  function step(dir) {
    if (root.onTabs) {
      if (dir === "left") root.turnPage(-1)
      else if (dir === "right") root.turnPage(1)
      else if (dir === "down") {
        root.onTabs = false
        root.reveal()
      }
      return
    }
    if (dir === "left" || dir === "right") return
    if (dir === "up" && root.tabsShown && Spaces.atTop(root.items, root.current)) {
      root.onTabs = true
      list.positionViewAtBeginning()
      return
    }
    root.current = Spaces.moveCursor(root.items, root.current, dir)
    root.reveal()
  }

  function place(index) {
    root.onTabs = false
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
      } else if (ctrl && (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab)) {
        root.turnPage(event.key === Qt.Key_Backtab || (event.modifiers & Qt.ShiftModifier) ? -1 : 1)
      } else if (event.key === Qt.Key_Up || event.key === Qt.Key_Backtab || (ctrl && event.key === Qt.Key_P)) {
        root.step("up")
      } else if (event.key === Qt.Key_Down || event.key === Qt.Key_Tab || (ctrl && event.key === Qt.Key_N)) {
        root.step("down")
      } else if (event.key === Qt.Key_Left) {
        root.step("left")
      } else if (event.key === Qt.Key_Right) {
        root.step("right")
      } else if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
        if (!event.isAutoRepeat && !root.onTabs) root.change(root.current)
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

      // The pages, side by side. The cursor is on the one shown when it is on
      // the tabs.
      Row {
        id: tabRow
        visible: root.tabsShown
        width: parent.width
        height: visible ? root.rowHeight : 0

        Repeater {
          model: root.pages

          delegate: Rectangle {
            id: tab
            required property string modelData
            readonly property bool shown: modelData === root.page

            width: Math.floor(tabRow.width / Math.max(1, root.pages.length))
            height: root.rowHeight
            radius: Style.cornerRadius
            color: tab.shown && root.onTabs ? Style.hoverFillFor(root.foreground, root.accent) : "transparent"

            Text {
              anchors.fill: parent
              anchors.leftMargin: Style.spacing.xxs
              anchors.rightMargin: Style.spacing.xxs
              horizontalAlignment: Text.AlignHCenter
              verticalAlignment: Text.AlignVCenter
              textFormat: Text.PlainText
              text: tab.modelData
              color: tab.shown ? root.accent : root.foreground
              opacity: tab.shown ? 1 : 0.6
              font.family: Style.font.family
              font.pixelSize: Style.font.bodySmall
              font.bold: tab.shown
              elide: Text.ElideRight
            }

            // The line under the page that is shown.
            Rectangle {
              visible: tab.shown
              anchors.bottom: parent.bottom
              anchors.horizontalCenter: parent.horizontalCenter
              width: parent.width - Style.spacing.controlPaddingX * 2
              height: Math.max(2, Style.spacing.hairline * 2)
              radius: height / 2
              color: root.accent
            }

            MouseArea {
              anchors.fill: parent
              cursorShape: Qt.PointingHandCursor
              onClicked: {
                root.onTabs = true
                if (root.controller) root.controller.showSettingsPage(tab.modelData)
              }
            }
          }
        }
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
        height: Math.min(contentHeight, root.height - card.y - root.edge * 2 - root.rowHeight * (root.tabsShown ? 3 : 2))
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
          readonly property bool hot: isOption && !root.onTabs && index === root.current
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
