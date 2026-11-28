// One page to a window, so Hyprland tiles them and Spaces' tabs hold them.
// Copy into a Firefox profile's folder (about:support shows it), with chrome/.

// Read chrome/userChrome.css.
user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);
// Links that would open a tab, from pages or other apps, open a window.
user_pref("browser.link.open_newwindow", 2);
user_pref("browser.link.open_newwindow.restriction", 0);
// Middle-click and Ctrl+click too.
user_pref("browser.tabs.opentabfor.middleclick", false);
// Closing the last page closes its window, as closing a tab would.
user_pref("browser.tabs.closeWindowWithLastTab", true);
