# Configuration

Spaces works without a config. To change something, make `~/.config/omarchy-spaces/config.toml`, with only the settings you want. These are all of them, as they are by default:

```toml
[terminal]
# wrapper = ["space", "rex", "shell"] # a command your shell runs through in new terminals

[restore]
auto = true       # open your spaces again after you log out or restart; `space restore` always does
agents = true     # with the agents' conversations that were in their terminals
browsers = true   # with your browser's windows; false also stops saving the pages you have open

[tabs]
style = "browser"  # "omarchy": tabs keep their numbers, 1-5 always shown, as Omarchy's workspaces do

[search]
windows = false   # the sidebar's space search lists windows too, by title or app, under their space

[browser]
profile = "auto"  # the browser profile links open in: a folder such as "Profile 3", or "auto" for the one a space's windows are in

[sounds]
enabled = false   # play a sound when an agent starts waiting for you, or finishes while you aren't looking
# done = "~/ding.oga"      # your own sounds, in place of the ones it comes with;
# waiting = "~/dong.oga"   # a relative path is from the config's folder

# [new_space]
# command = "..."   # what a new space opens with, in place of its terminal; see below

# [new_tab]
# command = "..."   # the same for a new tab
```

Changes count at once. A setting Spaces doesn't know gets a warning, and the others still count.

You don't have to edit the file: the sidebar's [Settings screen](sidebar.md#settings) and [`space-settings`](../../fork/README.md#space-settings-the-settings-screens-backend) change the settings below and leave the rest of the file, comments included, as it is. Every setting here is on the Settings screen except `sounds.done` and `sounds.waiting`, which are paths, and the `command` of `[new_space]` and `[new_tab]`, which are for the config file only.

See [Restoring your spaces](restore.md) and [Agent status](agent-status.md) for what these do.

## What a new space or tab opens with

A new space opens with a terminal in its folder, and so does a new tab. To open something else, give the command to run in `[new_space]` and `[new_tab]`:

```toml
[new_space]
command = "space terminal -- claude"
# command = ""                                              # an empty space
# command = "uwsm-app -- folio \"$SPACE_DIR\" & space terminal -- claude"
# command = "~/.config/omarchy-spaces/new-space.sh"         # a layout for each project

[new_tab]
command = "~/.config/omarchy-spaces/new-tab.sh"
```

Spaces goes to the new space or tab first, then runs the command with `sh -c`, on its own, so that the key you pressed isn't held up by it. It runs in the space's folder with these set:

- `SPACE_ID`: the space, as `space ls` shows it
- `SPACE_DIR`: the folder it opens in: the one given to `space new [dir]` or `space tab new --dir`, else the space's folder (`SPACES_DIR`, which Spaces sets for every terminal it opens, is the same folder here)
- `SPACE_TAB`: the new tab's id, such as `s1:2`

Hyprland runs the command, and places the windows that it starts itself on the new space or tab, even if you have gone elsewhere by the time they open. One that is started by another program, as `uwsm-app` and systemd do, opens wherever you are then. The command can be made of the other `space` commands, such as `space terminal`, `space tab new` and `space meta set`. `""` runs nothing and leaves the space or tab empty: it stays for as long as you are on it, and goes when you leave without opening a window in it. With `tabs.style = "omarchy"`, an empty space made by `command = ""` is kept until you close it; one whose command is still to open a window isn't kept until its window is there.

A setting you leave out keeps the terminal. A command of your own, as in `space new -- htop`, wins over the setting, and so does `--silent`: a space or tab with no window in it can't be opened in the background. Home's tabs stay as they are, empty.

## Tabs

`[tabs] style` is `browser` (the default) or `omarchy`. A browser's tabs are numbered 1, 2, 3, … again as one ends, and a number past the last goes to a new tab after it. Omarchy's keep their numbers, always show 1–5 on the bar (an empty one faded) and go to exactly the number you ask for. [Spaces and tabs](spaces-and-tabs.md#tabs) has the details. A value that is neither gets a warning, and is read as `browser`. Pick it from the Settings screen, or with `space-settings set tabs.style omarchy`; the change counts at once, in the bar, the keys and the commands.

## Search

`[search] windows` is off by default: finding a space (`spaces.find_space()`) searches the spaces' names alone. On, it lists the windows whose title or app matches too, each under its space. A space whose name matches comes before a space that is listed only for its windows, so a window never outranks the space you meant. Enter on a window focuses it, as finding a window does, and Enter on a space goes to the space. Finding a window (`spaces.find_window()`) lists windows either way. Pick it on the Settings screen, under General, "Space search finds windows too", or with `space-settings set search.windows true`; the next search uses it. [Sidebar](sidebar.md#searching) has what the list looks like.

## Browser profile

`[browser] profile` is the profile the fork's `space-open-link` opens links in ([Browser](browser.md#links-and-choosing-a-profile-fork)), for every space that hasn't one of its own. It is the profile's *folder* in the browser's data (`Default`, `Profile 3`), not its name, so renaming a profile in the browser changes nothing here. `auto`, or nothing, is the default: the profile the space's windows are in. Pick it on the Settings screen, under Browser, "Open links in", or with `space-settings set browser.profile Work`. 

A profile that isn't there (it was deleted in the browser) never stops the file loading: that setting alone has a `problem`, and links open the automatic way.

## Terminal

Spaces opens the terminal you chose in Omarchy (`omarchy default terminal`).

Each Ghostty window gets a process of its own: from one process, Hyprland couldn't open it on the tab it's for. Other terminals have to open a process per window too, so use `foot` rather than `footclient`.

`wrapper` is a command your shell runs through in the terminals Spaces opens, not ones from Walker or Omarchy's launchers, such as a session companion or `["ssh", "-t", "hal-1"]`. For a plain terminal it gets no arguments and starts your shell its own way; to run a command in that shell, such as an agent coming back after a restart, Spaces adds `-- <command...>`. Your shell itself is still `$SHELL`. If the program isn't there, new terminals warn and open your shell. For [Rex](https://superlogical.com), the companion comes with `space`: see [Turn it on](../../sessions/rex/README.md#turn-it-on).
