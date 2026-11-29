# Configuration

Spaces works without a config. To change something, make `~/.config/omarchy-spaces/config.toml`, with only the settings you want. These are all of them, as they are by default:

```toml
[restore]
auto = true       # open your spaces again after you log out or restart; `space restore` always does
agents = true     # with the agents' conversations that were in their terminals
browsers = true   # with your browser's windows; false also stops saving the pages you have open

[new_space]
open = ["terminal"]  # what a new space opens, side by side on its first tab
# open = ["files", "claude"]
# open = []          # nothing: an empty space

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
```

Changes count at once. A setting Spaces doesn't know gets a warning, and the others still count.

You don't have to edit the file: the sidebar's [Settings screen](sidebar.md#settings) and [`space config`](cli.md#settings) change the settings below and leave the rest of the file, comments included, as it is. Every setting here is on the Settings screen except `sounds.done` and `sounds.waiting`, which are paths and are for the config file only.

See [Restoring your spaces](restore.md) and [Agent status](agent-status.md) for what these do.

## What a new space opens

`[new_space] open` lists what `space new` (and the sidebar's `+`) opens in the new space's folder, all on its first tab, tiled side by side in the order you give (one listed twice opens twice):

- `terminal`: Omarchy's terminal, as it is by default.
- `files`: Omarchy's file manager (Folio), at the folder.
- an Omarchy agent's id (`claude`, `codex`, `agy`, `opencode`, …; `omarchy default agent --help` lists them): the agent in a terminal of its own, in the folder. Spaces runs `omarchy-agent --inline --agent <id>` in that terminal, so the agent starts as Omarchy starts it, including the flag that has it skip asking before it acts (`--permission-mode auto` for Claude Code, `--approve-for-me` for Codex, `--dangerously-skip-permissions` for Antigravity). Claude Code, Codex and Antigravity show their [status](agent-status.md). The terminal runs the agent as its program, with no shell under it, so closing the agent closes its tab. [Restore](restore.md) brings the conversation back, but in a terminal of your own shell, with `claude --resume <id>` as you would type it: without the flag Omarchy adds, so it asks before it acts, unless you have set that yourself. An agent started in your home folder starts in `~/Work` instead, if you have one: Omarchy does that, as agents won't remember trusting `$HOME`.
- nothing, `open = []`: an empty space, see [Spaces and tabs](spaces-and-tabs.md#spaces).

The setting is for a space you open yourself: the `+`, a key bound to `spaces.new_space()`. A script's `space new --silent`, or `space new -- <cmd>`, opens just a terminal, as it always has, unless it says `--open`. An agent counts as installed as Omarchy checks it: its command is on the `PATH` (`~/.local/bin`, `~/.bun/bin` and mise's shims are looked in as well), and OpenClaw when its package is. A value Spaces doesn't know gets a warning, and is skipped, as is an agent or Files that isn't installed; if that leaves nothing of a list that had something in it, a terminal opens instead. Only `open = []` opens nothing. Pick what opens from the sidebar's [Settings screen](sidebar.md#settings), or with `space config set new_space.open files,claude`; either changes only that setting and leaves the rest of the file, comments included, as it is. `space new --open` [overrides it for one space](cli.md#spaces).

## Tabs

`[tabs] style` is `browser` (the default) or `omarchy`. A browser's tabs are numbered 1, 2, 3, … again as one ends, and a number past the last goes to a new tab after it. Omarchy's keep their numbers, always show 1–5 on the bar (an empty one faded) and go to exactly the number you ask for. [Spaces and tabs](spaces-and-tabs.md#tabs) has the details. A value that is neither gets a warning, and is read as `browser`. Pick it from the Settings screen, or with `space config set tabs.style omarchy`; the change counts at once, in the bar, the keys and the commands.

## Search

`[search] windows` is off by default: finding a space (`spaces.find_space()`) searches the spaces' names alone. On, it lists the windows whose title or app matches too, each under its space. A space whose name matches comes before a space that is listed only for its windows, so a window never outranks the space you meant. Enter on a window focuses it, as finding a window does, and Enter on a space goes to the space. Finding a window (`spaces.find_window()`) lists windows either way. Pick it on the Settings screen, under General, "Space search finds windows too", or with `space config set search.windows true`; the next search uses it. [Sidebar](sidebar.md#searching) has what the list looks like.

## Browser profile

`[browser] profile` is the profile `space browser` opens links in, for every space that hasn't one of its own. It is the profile's *folder* in the browser's data (`Default`, `Profile 3`), not its name, so renaming a profile in the browser changes nothing here. `auto`, or nothing, is the default: the profile the space's windows are in. Pick it on the Settings screen, under Browser, "Open links in", or with `space config set browser.profile Work`. [Browser](browser.md#choosing-a-profile) has what it does.

A profile that isn't there (it was deleted in the browser) never stops the file loading: that setting alone has a `problem`, and links open the automatic way.

## Terminal

Spaces opens the terminal you chose in Omarchy (`omarchy default terminal`).

Each Ghostty window gets a process of its own: from one process, Hyprland couldn't open it on the tab it's for. Other terminals have to open a process per window too, so use `foot` rather than `footclient`.
