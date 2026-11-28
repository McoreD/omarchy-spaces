# Browser

`space browser [<url>]` opens a browser window for the space you are in, in the browser and profile its windows are in, so each space can keep its own logins, history and extensions:

1. Those of the space's most recently focused browser window.
2. Else those the space last had, when it had one.
3. Else Omarchy's default browser, in its default profile.

The browsers it tells apart are the ones Spaces [restores](restore.md#what-comes-back): Firefox, Chromium, Chrome, Brave and Edge. With another, it opens Omarchy's default browser.

No profile is made for you. To give a space another profile, open a window in it from the browser's own profile menu: the space follows it from then on. When that profile is already running, the browser opens the window there, wherever it was started.

Bind it to a key in `~/.config/hypr/bindings.lua`, here in place of Omarchy's own browser key:

```lua
o.rebind("SUPER + SHIFT + B", "Browser in this space", "space browser")
```

## Links from other apps

A link you click in another app, a chat say, goes to Omarchy's browser, which adds a tab to the window you used last. That may be in another space, and Hyprland takes you there. To have links open in the space you are in, make `space browser` what opens them:

```sh
xdg-mime default space-browser.desktop x-scheme-handler/http x-scheme-handler/https
```

The entry, `space-browser.desktop`, is linked into `~/.local/share/applications` as Spaces is set up (a clone has `just setup` do it), and Spaces never chooses it for you. It isn't Omarchy's default browser, which stays the one `omarchy default browser` says: that is where the browser and profile come from.

A link opens:

- **As a tab**, when the space has a regular window of that browser and profile: the one you used last in the space. Spaces goes to it first (if it's on another tab of the space, you go there), waits a moment for the browser to notice, then has the browser open the page, which it does in the window it last had focus in.
- **In a new window** of the space, when it has none. A window opens where you are, so this is the space you clicked in. Web apps (`--app`) don't count, as they have no tabs.

Which space is yours is that of the app's window, so it holds if the app was started in another space, or outside Spaces. With no window to go by, as when a link comes through the desktop portal, it's the space you are in.

This is the same in `home`: its browser window gets the tab, else a new window opens in the default browser. Only a default browser Spaces doesn't know is left to Omarchy's launcher.

Chromium, Chrome, Brave and Edge do this through their last active window. Firefox opens it with `--new-tab`, in its most recent window.

If Spaces can't tell where you are, as without Hyprland, the link still opens, by `omarchy-launch-browser`. If Omarchy's default browser were `space-browser.desktop` or `omarchy-browser.desktop`, which would only send it back here, it says so and opens nothing: choose a real one with `omarchy default browser`.

To go back to Omarchy's own handler:

```sh
xdg-mime default omarchy-browser.desktop x-scheme-handler/http x-scheme-handler/https
```

## One page to a window

In Firefox, a window can be a single page, which Hyprland tiles and a tab holds. Copy [`examples/firefox/`](../../examples/firefox) into each profile's folder (`about:support` shows it) and restart Firefox:

- `user.js` has links that would open a tab, from pages or other apps, open a window instead.
- `chrome/userChrome.css` hides the tab bar while a window has only one tab. Ctrl+T and "Open Link in New Tab" still make tabs, and then it shows.
