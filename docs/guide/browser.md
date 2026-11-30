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

## Links, and choosing a profile (fork)

Opening links in the space you are in, and choosing a profile for them, are not in `space` itself: they are the fork's companion `fork/bin/space-open-link` (see [fork/README.md](../../fork/README.md)), built on `space current`, `space ls --json`, `space window ls --json`, `space window go` and `space meta`. `space browser` is what it was above.

```sh
space-open-link --hook      # take the place of omarchy-browser.desktop, so links come here
space-open-link --unhook    # put the entry that was there back
space-open-link [--] [URL]  # a link, or (with none) a browser window, in the space you are in
space-open-link --profiles  # Omarchy's default browser's profiles, as JSON
```

**The profile.** For one space it is the meta keys `browser.profile` (the folder: `Default`, `Profile 3`) and `browser.profile_browser` (the browser it belongs to, `google-chrome`), set from the space's right-click menu, Browser profile…, or by hand:

```sh
space meta set --space s5 browser.profile_browser google-chrome
space meta set --space s5 browser.profile "Profile 3"
space meta rm  --space s5 browser.profile    # and browser.profile_browser: the one for all counts
```

For every space it is `[browser] profile` (and `profile_browser`) in `config.toml`, set on the Settings screen under Browser, "Open links in". The space's comes first, then the one for all, then Automatic: the profile the space's windows are in. A profile for another browser than Omarchy's default is ignored. It is for Chrome, Chromium, Brave and Edge. Because it is meta, it comes back with the space after a restart. `space ls --json` shows it in `meta`. Spaces from before it was meta (fields `browser_profile` of `spaces.json` and sessions) are read into meta, once, when first read.

A profile that is gone (deleted in the browser), written by its name instead of its folder, or whose `Local State` can't be read, is told of once in a notification, and the link opens the automatic way.

**Where a link goes.** The space is that of the app's window: the nearest ancestor of `space-open-link` that has a window (if it has several, or none is found, as through the desktop portal, `space current`). A link opens:

- **As a tab**, in the space's most recently used regular window that is sure to be of the profile. Its profile is told from its title: the page's whole title (the browser's name taken off) must be that of a window in exactly one profile's session file, with no more windows of the process having it than the file notes. A tab of the wrong window is worse than a window, so a title of two profiles ("New Tab"), a page the files don't have yet, or a longer title that only starts with a noted one tells nothing. Web apps, floating windows, developer tools and special workspaces never take a tab. The window is focused first (`space window go`), and the browser given a moment to notice.
- **In a new window** of the space, with `--profile-directory=<folder>`, when a profile is chosen and no window is sure to be of it.
- **By `space browser`** when no profile is chosen and none is sure (Firefox, or a window it can't tell): it opens a window in the browser and profile the space last had, else Omarchy's default browser. Firefox therefore always gets a new window from the script.

A link is never dropped: if that can't be done, `omarchy-launch-browser` opens it, unless the default browser is `omarchy-browser.desktop` or an entry that runs `space` or `space-open-link` (which would only send it back), and then a notification says so.

`--hook` writes `~/.local/share/applications/omarchy-browser.desktop` running `space-open-link -- %u` (one process for each link), keeping what was there in `~/.local/state/omarchy-spaces/omarchy-browser.desktop.orig` (or `.none`) for `--unhook`. Omarchy never counts that entry as your default browser, so Super+B, web apps and `mimeapps.list` are as they were. The app launcher's "Browser" item is this entry too. An Omarchy update may write its own entry again: run `space-open-link --hook` again. Removing the plugin runs `--unhook`.

The key "Browser in this space" is `space-open-link` with no link, to use the chosen profile; `space browser` ignores it.

## One page to a window

In Firefox, a window can be a single page, which Hyprland tiles and a tab holds. Copy [`examples/firefox/`](../../examples/firefox) into each profile's folder (`about:support` shows it) and restart Firefox:

- `user.js` has links that would open a tab, from pages or other apps, open a window instead.
- `chrome/userChrome.css` hides the tab bar while a window has only one tab. Ctrl+T and "Open Link in New Tab" still make tabs, and then it shows.
