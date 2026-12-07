import QtQuick

// The overlay entry the shell summons and hides: the sidebar's search.
// The sidebar itself lives in the service, mapped for good, so
// this only forwards. The shell counts it open while you are searching.
Item {
  property string omarchyPath: ""
  property var shell: null
  property var manifest: null
  property var service: null

  readonly property bool opened: !!service && service.searching === true

  // `{"mode":"windows"}` searches the windows, anything else the spaces
  // (`spaces.find_space()`). `spaces.find_window()` calls `findWindow` below,
  // so this takes the payload only for a script that toggles the panel.
  function open(payloadJson) {
    var payload = {}
    try { payload = JSON.parse(payloadJson || "{}") || {} } catch (e) { payload = {} }
    if (service) service.search(payload.mode)
  }

  function close() {
    if (service) service.endSearch()
  }

  // Show or hide the sidebar without taking the keyboard, as the
  // logo on the bar does. Called through `omarchy-shell shell call
  // com.t4t5.spaces toggleSidebar`.
  function toggleSidebar(arg) {
    if (service) service.toggleSidebar()
  }

  // Hide the rail, so the windows reach the screen's edge, or show it again.
  // Called through `omarchy-shell shell call com.t4t5.spaces toggleRail`.
  function toggleRail(arg) {
    if (service) service.toggleRail()
  }

  // Rename the space you are in, typing over its name in the sidebar.
  // Called through `omarchy-shell shell call
  // com.t4t5.spaces renameSpace`.
  function renameSpace(arg) {
    if (service) service.renameSpace()
  }

  // Name the tab you are on, typing on the bar. Called
  // through `omarchy-shell shell call com.t4t5.spaces renameTab`.
  function renameTab(arg) {
    if (service) service.renameTab()
  }

  // Pick a space to send the tab you are on to, and go there with it. Called
  // through `omarchy-shell shell call com.t4t5.spaces sendTab`.
  function sendTab(arg) {
    if (service) service.sendTab()
  }

  // Pick a space to send the focused window to (pass 'silent' to stay put).
  // Called through `omarchy-shell shell call com.t4t5.spaces sendWindow`.
  function sendWindow(arg) {
    if (service) service.sendWindow(arg)
  }

  // Open the Settings screen, or close it. Called
  // through `omarchy-shell shell call com.t4t5.spaces settings`.
  function settings(arg) {
    if (service) service.settings()
  }

  // `spaces.find_window()`. A shell call rather than a toggle of the panel,
  // as the shell would close a search already open before the plugin could
  // see it was the other kind: this turns one of the spaces into one of the
  // windows, and closes one of the windows. Called through `omarchy-shell
  // shell call com.t4t5.spaces findWindow`.
  function findWindow(arg) {
    if (service) service.findWindow()
  }

  // Open or close the centered browser profile picker (`spaces.open_browser_profile()`).
  // Called through `omarchy-shell shell call com.t4t5.spaces openBrowserProfile`.
  function openBrowserProfile(arg) {
    if (service) service.openBrowserProfile()
  }

  // What shows, for `just stress`. Called through `omarchy-shell shell call
  // com.t4t5.spaces shown`.
  function shown(arg) {
    return service ? service.shown() : ""
  }
}
