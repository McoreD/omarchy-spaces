pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Wayland
import qs.Commons
import "Spaces.mjs" as Spaces

// Shared interaction and theme state for the plugin: context menus
// (SpaceMenu.qml), the tab move picker (MovePicker.qml), the icon picker
// (IconPicker.qml), inline renaming for spaces and tabs, the theme's badge and
// status colours, and the top-layer panel that holds the keyboard while typing
// (renaming or searching the sidebar).
Item {
  id: root

  // What `space watch` says (Watch.qml), and the sidebar (Sidebar.qml).
  property var watch: null
  property var sidebar: null
  readonly property var now: root.watch ? root.watch.now : Spaces.EMPTY
  readonly property var here: Spaces.focusedMonitor(root.now)
  readonly property var rows: root.sidebar ? root.sidebar.rows : root.now.spaces

  // What is being renamed: a space's id, as `space rename` takes it, or a
  // tab's, as `space tab rename` does. The name typed so far, and whether all
  // of it is selected, as it starts, for typing to replace. The name it had,
  // and whether you had given it that name.
  property string renaming: ""
  property string nameText: ""
  property bool nameSelected: false
  property string nameFrom: ""
  property bool nameWasSet: false
  property double renamedAt: 0
  // Whether the sidebar was expanded only for the rename, to collapse once it
  // ends.
  property bool renameOnly: false
  readonly property bool naming: renaming !== ""
  // Whatever holds the keyboard: a name being typed or the sidebar's search.
  readonly property bool typing: root.naming || (!!root.sidebar && root.sidebar.searching)

  // The id of the space whose menu is open, its row, and where on the screen
  // it opens; or, opened on a tab, its id and the tab, which is only there
  // while you are in its space.
  property string menuFor: ""
  readonly property var menuRow: menuFor ? rows.find(function(row) { return row.id === menuFor }) || null : null
  // The space ended while its menu or profile submenu was open.
  onMenuRowChanged: if (!root.menuRow && root.menuFor) root.closeMenu()
  property string menuTabFor: ""
  readonly property var menuTabAt: root.menuTabFor ? Spaces.findTab(root.now, root.menuTabFor) : null
  readonly property var menuTab: root.menuTabAt ? root.menuTabAt.tab : null
  // Gone to another space, or the tab ended: the menu doesn't come back.
  onMenuTabChanged: if (!root.menuTab && root.menuTabFor) root.closeMenu()
  // Whether a space's menu has given way to its browser profiles, and what
  // `space-settings schema` said of them (Spaces.browserProfileChoices): null
  // while it is read.
  property bool profileMenu: false
  property var profileChoices: null
  property bool profilesEnded: true
  property bool profilesStreamDone: true
  property int profilesExitCode: 0
  property string profilesStdout: ""
  // Or, opened on a group's header in the sidebar, its id and the group its
  // provider reports, whose menu items it gives (Spaces.groupActions).
  property string menuGroupFor: ""
  readonly property var menuGroup: root.menuGroupFor
    ? (root.now.groups || []).find(function(g) { return g.id === root.menuGroupFor }) || null
    : null
  // Its provider stopped reporting it: the menu goes.
  onMenuGroupChanged: if (!root.menuGroup && root.menuGroupFor) root.closeMenu()
  readonly property var menuActions: root.menuTabFor
    ? Spaces.tabActions(root.menuTab, root.menuTabAt ? root.menuTabAt.monitor : root.here, root.moveTargets.length > 0)
    : root.menuGroupFor ? Spaces.groupActions(root.menuGroup)
    : !root.menuRow
      ? []
      : root.profileMenu
        ? Spaces.profileActions(root.profileChoices, root.menuRow.browserProfile, root.menuRow.browserProfileBrowser)
        : Spaces.rowActions(root.menuRow)
  // Whether the tab's menu has given way to asking whether to close it, and
  // what it asks.
  property bool confirmingClose: false
  readonly property string closeWarning: Spaces.closeTabWarning(root.menuTab)
  // Whether it has given way to picking a space to move a tab or window to
  // (MovePicker.qml), or a key opened that by itself, in the middle of the
  // screen; and the spaces to pick from.
  property bool movingTab: false
  property bool movingWindow: false
  property bool moveWindowSilent: false
  // The window the picker was opened on, by address: focus can move while it
  // is open, to the window under the pointer when it closes.
  property string moveWindowAddress: ""
  property bool moveCentered: false
  readonly property var moveTargets: root.rows.filter(function(row) { return row.id !== root.here.space })
  property real menuX: 0
  property real menuY: 0
  property var menuScreen: null

  // The id of the space whose icon is being picked, where the picker opens
  // (the menu's place), and the icon its badge shows meanwhile: the one under
  // the picker's cursor, or "" for the one it has.
  property string iconFor: ""
  readonly property var iconRow: iconFor ? rows.find(function(row) { return row.id === iconFor }) || null : null
  property string iconPreview: ""
  property string pickingFileFor: ""
  readonly property string pickIconScript: String(Qt.resolvedUrl("pick-icon.py")).replace(/^file:\/\//, "")

  // The Settings screen (SettingsPanel.qml): whether it is open, where, the
  // settings `space-settings schema` lists (Spaces.parseSchema), the rows they
  // make (Spaces.settingsItems), and their values now by key. The file is the
  // settings': it is read as the panel opens, and what you change is written
  // with `space-settings set`, shown at once meanwhile.
  property bool settingsOpen: false
  property var settingsScreen: null
  property var settingsList: []
  // The pages (tabs) the settings are on, the one shown, which is kept while
  // the shell runs, and the rows of that page.
  property var settingsPages: []
  property string settingsPage: ""
  // The tabs: those pages, then About, the panel's own page (Spaces.ABOUT_PAGE),
  // which shows what `space-settings about --json` said (Spaces.aboutRows):
  // read as About is shown, null until then.
  readonly property var settingsTabs: Spaces.panelTabs(root.settingsPages)
  property var aboutInfo: null
  property string aboutError: ""
  property var settingsItems: []
  property var settingsValues: ({})
  // The writes still to do, the argument of each by key, and the key being
  // written.
  property var pendingWrites: ({})
  property string writingKey: ""
  // How many changes there have been, and how many there were when the read
  // that is running started: one begun before a change is stale
  // (Spaces.readCounts). Another read once it ends, if one was wanted meanwhile.
  property int ticks: 0
  property int readAt: 0
  property bool readAgain: false
  // Why the last write of each setting failed, by key, and why the settings
  // couldn't be read, for the panel.
  property var settingsErrors: ({})
  property string settingsReadError: ""
  // Whether the read that ran last said how it ended: if `space-settings` can't start,
  // Quickshell says it stopped running but never that it exited.
  property bool schemaEnded: true

  // Whether the space search lists windows too (`search.windows`): read as
  // the shell starts, as each search starts, and as the Settings screen
  // changes it, so a change applies at once.
  property bool searchWindows: false

  readonly property string home: Quickshell.env("HOME") || ""
  // The colours spaces' badges take, from the theme's colors.toml.
  property var palette: Spaces.DEFAULT_PALETTE
  // The colours of agents' statuses, from it too (StatusDot.qml).
  property var statusColors: null

  // Runs a `space` command that changes the spaces, beside any still running:
  // `space new` takes until its terminal is up. `space watch` sees what it
  // changes, and prints the list again.
  function run(args) {
    Quickshell.execDetached(args)
  }

  function focusedScreen() {
    var monitor = Hyprland.focusedMonitor
    var name = monitor ? String(monitor.name || "") : ""
    for (var i = 0; i < Quickshell.screens.length; i++) {
      if (Quickshell.screens[i].name === name) return Quickshell.screens[i]
    }
    return Quickshell.screens.length > 0 ? Quickshell.screens[0] : null
  }

  function focusKeys() {
    Qt.callLater(function() { keyCatcher.forceActiveFocus() })
  }

  // Opens a space's menu at a point on `screen`. The menu takes the keyboard,
  // so a search ends, leaving the sidebar open.
  function openMenu(id, x, y, screen) {
    root.placeMenu(x, y, screen)
    root.menuFor = id
  }

  // Opens the menu of a tab of the space you are in, as it does a space's.
  function openTabMenu(id, x, y, screen) {
    root.placeMenu(x, y, screen)
    root.menuTabFor = id
  }

  // Opens a sidebar group's menu, as it does a space's.
  function openGroupMenu(id, x, y, screen) {
    root.placeMenu(x, y, screen)
    root.menuGroupFor = id
  }

  function placeMenu(x, y, screen) {
    root.closeSettings()
    root.closeBrowserProfile()
    root.closeMenu()
    root.endNaming(false)
    root.closeIconPicker()
    if (root.sidebar) root.sidebar.cancelSearch()
    root.menuX = x
    root.menuY = y
    root.menuScreen = screen || (root.sidebar ? root.sidebar.screen : null) || root.focusedScreen()
  }

  // Opens the Settings screen on `screen`, beside the sidebar.
  function openSettings(screen) {
    root.closeBrowserProfile()
    root.closeMenu()
    root.endNaming(false)
    root.closeIconPicker()
    if (root.sidebar) root.sidebar.cancelSearch()
    root.settingsScreen = screen || (root.sidebar ? root.sidebar.screen : null) || root.focusedScreen()
    root.settingsErrors = ({})
    root.settingsOpen = true
    root.readSettings()
    if (root.settingsPage === Spaces.ABOUT_PAGE) root.readAbout()
  }

  function closeSettings() {
    root.settingsOpen = false
  }

  function readSettings() {
    if (schemaProc.running) {
      root.readAgain = true
    } else {
      root.readAt = root.ticks
      root.schemaEnded = false
      schemaProc.running = true
    }
  }

  // Shows another page of the settings. The rows are set before the page, so
  // the panel that watches the page finds them.
  function showSettingsPage(page) {
    if (page === root.settingsPage) return
    root.settingsItems = Spaces.settingsItems(root.settingsList, page)
    root.settingsPage = page
    if (page === Spaces.ABOUT_PAGE) root.readAbout()
  }

  // Whether the last read of the versions ended (it can't be started if
  // `space-settings` is missing: Quickshell then never says it exited).
  property bool aboutEnded: true

  function readAbout() {
    root.aboutError = ""
    root.aboutEnded = false
    aboutProc.running = false
    aboutProc.running = true
  }

  function settingNamed(key) {
    for (var i = 0; i < root.settingsList.length; i++) {
      if (root.settingsList[i].key === key) return root.settingsList[i]
    }
    return null
  }

  // Changes one setting: `optionValue` is the option that was ticked or
  // picked (a switch has none). Written at once, shown meanwhile.
  function changeSetting(key, optionValue) {
    var setting = root.settingNamed(key)
    if (!setting) return
    var value = Spaces.toggled(setting, root.settingsValues[key], optionValue)
    if (key === "search.windows") root.searchWindows = value === true
    var values = {}
    Object.keys(root.settingsValues).forEach(function(other) { values[other] = root.settingsValues[other] })
    values[key] = value
    root.settingsValues = values
    root.ticks++
    var errors = {}
    Object.keys(root.settingsErrors).forEach(function(other) { if (other !== key) errors[other] = root.settingsErrors[other] })
    root.settingsErrors = errors
    var pending = {}
    Object.keys(root.pendingWrites).forEach(function(other) { pending[other] = root.pendingWrites[other] })
    pending[key] = Spaces.settingArg(setting, value)
    root.pendingWrites = pending
    if (root.writingKey === "") root.writeNext()
  }

  // Writes the next waiting setting, if any. One at a time, each with the
  // newest of what was asked for it.
  function writeNext() {
    var keys = Object.keys(root.pendingWrites)
    if (keys.length === 0) return false
    var key = keys[0]
    var arg = root.pendingWrites[key]
    var pending = {}
    keys.forEach(function(other) { if (other !== key) pending[other] = root.pendingWrites[other] })
    root.pendingWrites = pending
    root.writingKey = key
    writeProc.command = ["space-settings", "set", key, arg]
    writeProc.running = true
    return true
  }

  function fail(key, why) {
    var errors = {}
    Object.keys(root.settingsErrors).forEach(function(other) { errors[other] = root.settingsErrors[other] })
    errors[key] = why
    root.settingsErrors = errors
  }

  Process {
    id: schemaProc
    command: ["space-settings", "schema", "--json"]
    stdout: StdioCollector {
      // Not over what you changed since it was asked.
      onStreamFinished: {
        if (!Spaces.readCounts(root.readAt, root.ticks, root.writingKey !== "" || Object.keys(root.pendingWrites).length > 0)) return
        var list = Spaces.parseSchema(text)
        var pages = Spaces.schemaPages(list)
        // Nothing read (an error): the page stays, to come back to.
        var page = pages.length > 0 ? Spaces.currentPage(Spaces.panelTabs(pages), root.settingsPage) : root.settingsPage
        var items = Spaces.settingsItems(list, page)
        root.settingsList = list
        if (!Spaces.sameItems(pages, root.settingsPages)) root.settingsPages = pages
        root.settingsValues = Spaces.schemaValues(list)
        if (root.settingsValues["search.windows"] !== undefined) root.searchWindows = root.settingsValues["search.windows"] === true
        // The same rows stay as they are, so the view doesn't move.
        if (!Spaces.sameItems(items, root.settingsItems)) root.settingsItems = items
        if (page !== root.settingsPage) root.settingsPage = page
      }
    }
    stderr: StdioCollector {
      id: schemaErrors
    }
    onRunningChanged: if (!schemaProc.running) Qt.callLater(function() {
      if (root.schemaEnded) return
      root.schemaEnded = true
      root.settingsReadError = "Couldn't run space-settings"
    })
    onExited: function(code) {
      root.schemaEnded = true
      root.settingsReadError = code === 0 ? "" : (String(schemaErrors.text || "").trim() || "Couldn't read the settings")
      if (!root.readAgain) return
      root.readAgain = false
      root.readSettings()
    }
  }

  Process {
    id: aboutProc
    command: ["space-settings", "about", "--json"]
    stdout: StdioCollector {
      onStreamFinished: {
        var info = Spaces.parseAbout(text)
        // Not what it should be: nothing stale stays.
        root.aboutInfo = info
      }
    }
    stderr: StdioCollector {
      id: aboutErrors
    }
    onRunningChanged: if (!aboutProc.running) Qt.callLater(function() {
      if (root.aboutEnded || aboutProc.running) return
      root.aboutEnded = true
      root.aboutInfo = null
      root.aboutError = "Couldn't run space-settings"
    })
    onExited: function(code) {
      root.aboutEnded = true
      if (code === 0) return
      root.aboutInfo = null
      root.aboutError = String(aboutErrors.text || "").trim() || "Couldn't read the versions"
    }
  }

  // A write is over: `code` is how it ended, `why` what it said.
  function finishWrite(code, why) {
    var key = root.writingKey
    if (key === "") return
    root.writingKey = ""
    if (code !== 0) {
      console.warn("omarchy-spaces: space-settings set " + key + " failed: " + why)
      root.fail(key, why || "Couldn't save the setting")
    }
    if (!root.writeNext()) {
      root.readSettings()
      root.readSearchSetting()
    }
  }

  // Reads `search.windows` from the config. A read that is already running
  // may have begun before a write, so another follows it.
  property bool searchReadAgain: false
  function readSearchSetting() {
    if (searchProc.running) {
      root.searchReadAgain = true
      return
    }
    searchProc.running = true
  }

  Component.onCompleted: root.readSearchSetting()

  Process {
    id: searchProc
    command: ["space-settings", "get", "search.windows"]
    stdout: StdioCollector {
      onStreamFinished: root.searchWindows = Spaces.parseFlag(text)
    }
    onExited: {
      if (!root.searchReadAgain) return
      root.searchReadAgain = false
      searchProc.running = true
    }
  }

  Process {
    id: writeProc
    stderr: StdioCollector {
      id: writeErrors
    }
    onExited: function(code) {
      root.finishWrite(code, String(writeErrors.text || "").trim())
    }
    // If `space-settings` can't start, there is no `exited`: this says so, once the
    // exit, if there is one, has been handled.
    onRunningChanged: if (!writeProc.running) Qt.callLater(function() {
      if (root.writingKey !== "" && !writeProc.running) root.finishWrite(-1, "Couldn't run space-settings")
    })
  }

  function closeMenu() {
    root.profileMenu = false
    root.profileChoices = null
    root.menuFor = ""
    root.menuTabFor = ""
    root.menuGroupFor = ""
    root.confirmingClose = false
    root.movingTab = false
    root.movingWindow = false
    root.moveWindowSilent = false
    root.moveWindowAddress = ""
    root.moveCentered = false
  }

  // Acts on whatever the menu is open on. A tab with windows asks first.
  function pickAction(id) {
    if (id === "close-tab" && root.closeWarning !== "") root.confirmingClose = true
    else if (id === "close-tab") root.closeTab()
    else if (id === "move-tab") root.movingTab = true
    else if (id === "browser-profile") root.openProfileMenu()
    else if (id.indexOf("profile:") === 0) root.pickProfile(id.substring(8))
    else if (root.menuGroupFor) root.runGroupAction(id)
    else root.act(id, root.menuTabFor ? root.menuTab : root.menuRow)
  }

  // The menu of a space gives way to the profiles of the browser, which
  // `space-settings schema` lists.
  function openProfileMenu() {
    root.profileChoices = null
    root.profileMenu = true
    if (profilesProc.running) return
    root.profilesEnded = false
    root.profilesStreamDone = false
    root.profilesExitCode = -1
    root.profilesStdout = ""
    profilesProc.running = true
  }

  function finishProfiles() {
    if (!root.profileMenu || !root.profilesEnded) return
    if (root.profilesExitCode !== 0) {
      root.profileChoices = Spaces.profileChoicesError(root.profilesExitCode === -1 ? "Couldn't run space-settings" : "Couldn't read profiles")
      return
    }
    if (!root.profilesStreamDone) return
    root.profileChoices = Spaces.browserProfileChoices(Spaces.parseSchema(root.profilesStdout))
  }

  // Has the space's links open in a profile, by its folder, or ("") in the
  // default one.
  function pickProfile(folder) {
    var id = root.menuFor
    // closeMenu() drops profileChoices, so build the command before it.
    var command = id ? Spaces.pickedProfileCommand(root.profileChoices, id, folder) : null
    root.closeMenu()
    if (command) root.run(command)
  }

  Process {
    id: profilesProc
    command: ["space-settings", "schema", "--json"]
    stdout: StdioCollector {
      onStreamFinished: {
        root.profilesStdout = text
        root.profilesStreamDone = true
        root.finishProfiles()
      }
    }
    // If `space-settings` can't start, there is no `exited`: fall back once running
    // stops so the menu is never stuck on "Loading…".
    onRunningChanged: if (!profilesProc.running) Qt.callLater(function() {
      if (root.profilesEnded) return
      root.profilesEnded = true
      root.profilesStreamDone = true
      root.profilesExitCode = -1
      root.finishProfiles()
    })
    onExited: function(code) {
      root.profilesEnded = true
      root.profilesExitCode = code
      root.finishProfiles()
    }
  }

  // Picks a space to send the tab you are on to, from the keyboard; again,
  // it stops.
  function sendTab() {
    if (root.movingTab) {
      root.closeMenu()
      return
    }
    var here = root.here
    if (!here.tab) return
    root.placeMenu(0, 0, root.focusedScreen())
    // Before the tab, so its menu doesn't flash up first.
    root.moveCentered = true
    root.movingTab = true
    root.menuTabFor = here.tab
  }

  // Sends the tab to a space, and you with it.
  function sendTabTo(id) {
    var target = root.menuTabFor
    root.closeMenu()
    if (target) root.run(["space", "tab", "send", target, id])
  }

  // Picks a space to send the focused window to, from the keyboard; again,
  // it stops. With no window focused there is nothing to send, so it doesn't
  // open.
  function sendWindow(silent) {
    if (root.movingWindow) {
      root.closeMenu()
      return
    }
    // `activeToplevel` keeps the last window that had focus when focus goes
    // to an empty workspace, so it counts only while it is on the focused one.
    var toplevel = Hyprland.activeToplevel
    var focused = Hyprland.focusedWorkspace
    var onFocused = !!toplevel && !!toplevel.workspace && !!focused && toplevel.workspace.id === focused.id
    var address = onFocused ? String(toplevel.address || "").trim() : ""
    if (!address) return
    root.placeMenu(0, 0, root.focusedScreen())
    root.moveWindowAddress = address.indexOf("0x") === 0 ? address : "0x" + address
    root.moveCentered = true
    root.movingWindow = true
    root.moveWindowSilent = silent === true
  }

  // The address of the window that has focus, "0x…", or "" with none. As in
  // `sendWindow`, one the focus has left for an empty workspace doesn't count.
  function focusedWindow() {
    var toplevel = Hyprland.activeToplevel
    var focused = Hyprland.focusedWorkspace
    var onFocused = !!toplevel && !!toplevel.workspace && !!focused && toplevel.workspace.id === focused.id
    var address = onFocused ? String(toplevel.address || "").trim() : ""
    if (!address) return ""
    return address.indexOf("0x") === 0 ? address : "0x" + address
  }

  property bool profilePickerOpen: false
  property var profilePickerScreen: null
  property bool profilePickerLoading: false
  property string profilePickerBrowser: ""
  property var profilePickerList: []
  property string profilePickerError: ""
  property bool profilePickerEnded: true
  property bool profilePickerStreamDone: true
  property int profilePickerExitCode: 0
  property string profilePickerStdout: ""

  function openBrowserProfile() {
    if (root.profilePickerOpen) {
      root.closeBrowserProfile()
      return
    }
    root.closeSettings()
    root.closeMenu()
    root.endNaming(false)
    root.closeIconPicker()
    root.closeAddHost()
    if (root.sidebar) root.sidebar.cancelSearch()
    root.profilePickerScreen = root.focusedScreen()
    root.profilePickerError = ""
    root.profilePickerList = []
    root.profilePickerBrowser = ""
    root.profilePickerLoading = true
    root.profilePickerOpen = true
    if (browserProfilesProc.running) return
    root.profilePickerEnded = false
    root.profilePickerStreamDone = false
    root.profilePickerExitCode = -1
    root.profilePickerStdout = ""
    browserProfilesProc.running = true
  }

  function closeBrowserProfile() {
    root.profilePickerOpen = false
  }

  function finishBrowserProfiles() {
    if (!root.profilePickerOpen || !root.profilePickerEnded) return
    if (root.profilePickerExitCode !== 0) {
      root.profilePickerLoading = false
      root.profilePickerList = []
      root.profilePickerBrowser = ""
      root.profilePickerError = root.profilePickerExitCode === -1
        ? "Couldn't run space-open-link"
        : "Couldn't read browser profiles"
      return
    }
    if (!root.profilePickerStreamDone) return
    var parsed = Spaces.parseBrowserProfiles(root.profilePickerStdout)
    root.profilePickerLoading = false
    root.profilePickerBrowser = parsed.browser
    root.profilePickerList = parsed.profiles
    root.profilePickerError = parsed.error
  }

  function launchBrowserProfile(folder) {
    var browser = root.profilePickerBrowser
    root.closeBrowserProfile()
    if (!folder) return
    var args = ["space-open-link", "--open-profile", folder]
    if (browser) args.push("--browser", browser)
    root.run(args)
  }

  Process {
    id: browserProfilesProc
    command: ["space-open-link", "--profiles"]
    stdout: StdioCollector {
      onStreamFinished: {
        root.profilePickerStdout = text
        root.profilePickerStreamDone = true
        root.finishBrowserProfiles()
      }
    }
    onRunningChanged: if (!browserProfilesProc.running) Qt.callLater(function() {
      if (root.profilePickerEnded) return
      root.profilePickerEnded = true
      root.profilePickerStreamDone = true
      root.profilePickerExitCode = -1
      root.finishBrowserProfiles()
    })
    onExited: function(code) {
      root.profilePickerEnded = true
      root.profilePickerExitCode = code
      root.finishBrowserProfiles()
    }
  }

  // Sends the window the picker opened on to a space, following unless
  // `silent`.
  function sendWindowTo(id, silent) {
    var quiet = silent === true || root.moveWindowSilent
    var address = root.moveWindowAddress
    root.closeMenu()
    if (!id || !address) return
    var args = ["space", "window", "send", id, "--window", address]
    if (quiet) args.push("--silent")
    root.run(args)
  }

  // Closes the tab whose menu is open, and its windows.
  function closeTab() {
    var target = root.menuTabFor
    root.closeMenu()
    if (target) root.run(["space", "tab", "close", target])
  }

  // Runs the command of an item of a group's menu.
  function runGroupAction(id) {
    var action = root.menuActions.find(function(a) { return a.id === id })
    root.closeMenu()
    if (action && action.command && action.command.length > 0) root.run(action.command)
  }

  // An action from a space's menu (Spaces.rowActions), or a tab's
  // (Spaces.tabActions).
  function act(id, row) {
    root.closeMenu()
    if (id === "rename") root.startRename(row)
    else if (id === "rename-tab") root.renameTab(row.id)
    else if (id === "icon") root.openIconPicker(row)
    else if (id === "clear-icon") root.run(["space", "icon", row.id, ""])
    else if (id === "close") root.run(["space", "close", row.id])
  }

  // Opens the icon picker for a space, where its menu was.
  function openIconPicker(row) {
    root.endNaming(false)
    root.iconPreview = ""
    root.iconFor = row.id
  }

  function closeIconPicker() {
    root.iconFor = ""
    root.iconPreview = ""
  }

  // Whether the "Add a host" dialog (AddHost.qml), from the button at the
  // sidebar's foot, is open, and the providers that offer adding hosts,
  // without which there's no dialog.
  property bool addHostOpen: false
  // Off until remote hosts are released: with no providers there's neither
  // the button nor the dialog.
  readonly property bool addHostEnabled: false
  readonly property var hostProviders: root.addHostEnabled ? Spaces.hostProviders(root.now) : []

  function openAddHost() {
    root.closeBrowserProfile()
    root.closeMenu()
    root.closeIconPicker()
    root.endNaming(false)
    if (root.sidebar) root.sidebar.cancelSearch()
    root.addHostOpen = true
  }

  function closeAddHost() {
    root.addHostOpen = false
  }

  // Gives the space the icon picked in the picker.
  function pickIcon(icon) {
    var id = root.iconFor
    root.closeIconPicker()
    if (id && icon) root.run(["space", "icon", id, icon])
  }

  // Opens the native Files dialog (via xdg-desktop-portal) to pick a PNG/SVG
  // logo for the space, closing the overlay first so the dialog takes focus.
  function pickIconFromFile() {
    var id = root.iconFor
    if (!id || filePicker.running) return
    root.closeIconPicker()
    root.pickingFileFor = id
    filePicker.command = ["python3", root.pickIconScript, id]
    filePicker.running = true
  }

  Process {
    id: filePicker
    stdout: StdioCollector {
      onStreamFinished: {
        var id = root.pickingFileFor
        root.pickingFileFor = ""
        var path = String(text || "").trim()
        if (id && path) root.run(["space", "icon", id, path])
      }
    }
    onExited: function(code) {
      if (code !== 0) root.pickingFileFor = ""
    }
  }

  // Takes the keyboard to type a name over the one a space has. A sidebar
  // shown just for a search stays, as you are now using it.
  function startRename(row) {
    root.startNaming(row.id, row.label, row.named)
  }

  function startNaming(target, label, named) {
    root.closeSettings()
    root.closeBrowserProfile()
    root.endNaming(false)
    root.closeIconPicker()
    if (root.sidebar) root.sidebar.cancelSearch()
    root.renamedAt = Date.now()
    root.renameOnly = false
    root.renaming = target
    root.nameText = label
    root.nameFrom = label
    root.nameWasSet = named
    root.nameSelected = true
    root.focusKeys()
  }

  // Names a tab of the space you are in, by its id, or ("") the one you are
  // on: the bar shows the name as you type it. A sidebar shown just for a
  // search goes.
  function renameTab(id) {
    var target = id || root.here.tab
    var found = Spaces.findTab(root.now, target)
    if (!found) return
    var tab = found.tab
    if (root.renaming === target) return
    if (root.sidebar && root.sidebar.searching && root.sidebar.searchOnly) root.sidebar.hide()
    root.closeMenu()
    root.startNaming(target, tab.label, tab.named)
  }

  // Renames the space you are in, from the keyboard. `home` has no name to
  // change. A sidebar collapsed, or expanded just for a search, is expanded
  // just for the rename.
  function renameSpace() {
    var id = root.here.space
    if (!id || id === "home" || root.renaming === id || !root.sidebar) return
    var only = !root.sidebar.opened || (root.sidebar.searching && root.sidebar.searchOnly)
    if (!root.sidebar.opened) root.sidebar.show()
    var row = root.rows.find(function(r) { return r.id === id })
    if (!row) {
      if (only) root.sidebar.hide()
      return
    }
    root.closeMenu()
    root.startRename(row)
    root.renameOnly = only
  }

  // Enter commits the name typed, Escape (`commit` false) drops it. Leaving
  // an unnamed space's folder name as it was changes nothing; an empty name
  // has a named space called after its folder again. A sidebar expanded just
  // for the rename collapses again.
  function endNaming(commit) {
    if (!root.naming) return
    var target = root.renaming
    var to = root.nameText.trim()
    var unchanged = root.nameWasSet ? to === root.nameFrom : (to === root.nameFrom || to === "")
    root.renaming = ""
    root.nameText = ""
    root.nameSelected = false
    if (commit && !unchanged) root.run(Spaces.renameCommand(target, to))
    if (root.renameOnly) {
      root.renameOnly = false
      if (root.sidebar) root.sidebar.hide()
    }
  }

  // A new theme changes current/; the watch on a file inside it fires for the
  // whole directory, as it does for the bar.
  FileView {
    path: (Quickshell.env("XDG_STATE_HOME") || (root.home + "/.local/state")) + "/omarchy/current/theme/colors.toml"
    watchChanges: true
    printErrors: false
    onFileChanged: reload()
    onLoaded: {
      root.palette = Spaces.themePalette(text())
      root.statusColors = Spaces.statusColors(text())
    }
    onLoadFailed: {
      root.palette = Spaces.DEFAULT_PALETTE
      root.statusColors = null
    }
  }

  // A click on a window or a switch of tab during a search or a rename moves
  // the keyboard there, which ends it.
  Connections {
    target: Hyprland
    function onRawEvent(event) {
      var searching = !!root.sidebar && root.sidebar.searching
      if (!searching && !root.naming) return
      if (event.name !== "activewindowv2" && event.name !== "workspacev2") return
      if (root.naming && Date.now() - root.renamedAt >= 300) root.endNaming(false)
      if (searching && Date.now() - root.sidebar.searchedAt >= 300) root.sidebar.endSearch()
    }
  }

  // On the screen the sidebar expands on, holding the keyboard during a search
  // or a rename, which the bottom layer can't do the way the top layers can.
  // It reserves nothing.
  PanelWindow {
    id: keys
    screen: (root.sidebar && root.sidebar.screen) || root.focusedScreen()
    anchors { left: true; top: true; bottom: true }
    implicitWidth: 1
    exclusionMode: ExclusionMode.Ignore
    mask: Region {}
    color: "transparent"
    WlrLayershell.namespace: "omarchy-spaces-sidebar-keys"
    WlrLayershell.layer: WlrLayer.Top
    WlrLayershell.keyboardFocus: root.typing ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    Item {
      id: keyCatcher
      anchors.fill: parent
      focus: true

      Keys.priority: Keys.BeforeItem
      Keys.onPressed: function(event) {
        var ctrl = event.modifiers & Qt.ControlModifier
        var printable = event.text && event.text.length === 1 && !ctrl
            && event.text.charCodeAt(0) >= 32 && event.text.charCodeAt(0) !== 127
        if (root.naming) {
          // With the whole name selected, typing replaces it and deleting
          // clears it; Right or End puts the caret after it, to add to it.
          // Ctrl+A selects it again.
          var selected = root.nameSelected
          var deletes = event.key === Qt.Key_Backspace || event.key === Qt.Key_Delete
              || (ctrl && event.key === Qt.Key_U)
          if (event.key === Qt.Key_Escape) root.endNaming(false)
          else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) root.endNaming(true)
          else if (ctrl && event.key === Qt.Key_A) root.nameSelected = root.nameText !== ""
          else if (selected && deletes) root.nameText = ""
          else if (selected && (event.key === Qt.Key_Right || event.key === Qt.Key_End)) {}
          else if (selected && printable) root.nameText = Spaces.nameInput("", event.text)
          else if (Util.editsFilter(event, root.nameText)) root.nameText = Util.editedFilter(event, root.nameText)
          else if (printable) root.nameText = Spaces.nameInput(root.nameText, event.text)
          else return
          if (!(ctrl && event.key === Qt.Key_A)) root.nameSelected = false
          event.accepted = true
          return
        }
        if (root.sidebar && root.sidebar.searching) {
          root.sidebar.handleSearchKey(event, ctrl, printable)
        }
      }
    }
  }
}
