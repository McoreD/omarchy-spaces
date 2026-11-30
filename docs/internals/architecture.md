# Architecture

Spaces has three parts: a command in Rust, an Omarchy shell plugin in QML, and a piece of Hyprland config in Lua.

## `src/`: the `space` command

It keeps no state about windows: it asks Hyprland over its socket, then dispatches.

- **Terminals**: their folders and foreground programs come from their shells in `/proc`, as Omarchy's `omarchy-cmd-terminal-cwd` does, plus directly launched agent sessions (like `omarchy agent`) and any session-leading TTY process under `space shell` (including `--exec` commands). A shell terminal's program is the leader of the foreground process group on its shell's tty. Processes running inside a terminal can also self-report their `session`, `folder`, `checkout`, `program`, and `restore` argv via `$XDG_RUNTIME_DIR/omarchy-spaces/attached/<pid>.json` (see [Session companions](session-providers.md)).
- **Agents**: terminals opened by `space` run through `space shell` (`src/pty.rs`), a transparent pass-through PTY proxy that answers OSC 7501 capability probes and writes OSC 7501 status updates into `$XDG_RUNTIME_DIR/omarchy-spaces/status/` so OSC 7501 works in Foot, Ghostty, Alacritty, Kitty, and over SSH with zero terminal config. For Kitty 0.50+ terminals opened outside `space` on Omarchy, `src/kitty.rs` also reads `program_status` directly from `$XDG_RUNTIME_DIR/omarchy-kitty-<pid>` sockets. Built-in adapters in `src/agent/` read what Claude Code, Antigravity CLI, Codex and Grok Build keep on disk (including conversations to resume), and scripts can also write ephemeral reports via `space status set|clear`; `space watch` merges them and prunes reports automatically when their PID, window, or space ends.
- **Browsers**: what browser windows hold comes from an adapter in `src/browser/`. Chromium's reads the session files that it and those made from it keep open in their profile, matching them to Hyprland's windows by title, or the order they were opened in. Firefox's reads the session file its profile writes every few seconds, and `watch` keeps a copy of it whenever the session it has saved is what's there (`Saver::update`), so the copy never has a shutdown's closing windows. A Firefox that opens its last windows itself is given back that copy and started on a hidden special workspace, and its windows are told the same way and moved to their tabs.

Nothing else knows of any one agent or browser, so another is a new file there.

Windows of one process (Ghostty's that you open yourself, `foot --server`'s) are told apart by the order they and their shells were opened in, as long as each has one shell. With tabs or splits in them, some show the newest shell's folder.

## `omarchy/`: the shell plugin

The tabs are a bar widget (`TabsWidget.qml`), and `Base.qml` draws the sidebar under the windows. Their logic is in `Controller.qml`, `Sidebar.qml`, `SidebarList.qml` and `Spaces.mjs`.

Both draw what one `space watch` says (`src/view.rs`). The plugin's service runs it (`Watch.qml`) and restarts it when it ends, as it does when Hyprland restarts or `space` is reinstalled. Each line is all of it as of one moment: where you are, each monitor's tabs and the spaces. The plugin binds to the last one, and neither copies it nor asks Hyprland where you are as well, as the two would come apart.

The same watch serves `space events` (`src/events.rs`), on `$XDG_RUNTIME_DIR/omarchy-spaces/events.sock`. It sends each subscriber a snapshot when it joins, then the changes between one moment and the next. It's the only one that follows which agents are done and seen, so the events and the sidebar can't disagree. A subscriber that falls far behind is dropped rather than holding the watch up. The watch that serves holds `.events.lock` beside the socket. Another one, run beside the plugin's or started by the plugin before the last has ended, tries for the lock every two seconds and takes over once it gets it.

### When `space watch` reads again

| What | When |
|---|---|
| Hyprland | At once when you go somewhere, when Hyprland's events say something changed, and every two seconds, as nothing says when a window is resized |
| The active space's terminals' shells | Five times a second, as a shell changing folder or starting a program sends no event |
| The other spaces' shells | Every two seconds |
| All shells | When a window's title changes, as terminals retitle themselves on `cd` and as a command starts |
| Windows' titles, for the window search | With Hyprland's state, so a new title shows within two seconds; the line is printed again only if it differs |

## `hypr/omarchy-spaces.lua`: the Hyprland part

It holds:

- the keybind helpers (tab actions and plugin calls),
- the hook that takes the other monitors along when you go to another space,
- the hook that numbers each space's tabs 1, 2, 3, … again as a workspace comes or goes (`space renumber`); the commands that can end a tab hold `.tabs.lock` while they run, so it waits for them. With `tabs.style = "omarchy"` it only forgets the names of tabs that ended (see below),
- the blur behind a glassy sidebar and bar.

A tab is found by its name, as the bar shows it, never by a `name:` selector made from it. Hyprland (0.57) gives a workspace the name it was made with as its address, which `name:` matches, and a rename (`space renumber`) changes the name only, so after one `name:s1:1` can mean another tab, or none. `src/hypr.rs`'s `selector_for` and the Lua part's `target` look the name up and aim at the workspace that has it. A new tab never takes a number that is a renamed tab's address, for the same reason: `space renumber` numbers it as the next tab.

## Tab styles

`tabs.style` (`browser` or `omarchy`) counts at once, and every part goes by one value, so that none can disagree about it:

- **Rust** (`config::tab_style()`) is the one that decides. It reads `[tabs] style` from `config.toml` as plain TOML, again only when the file's modified time or size changes (the tabs ask many times a second in `space watch`), so another setting that is wrong doesn't matter. A file that can't be read as TOML, as it may be halfway through an edit, leaves the style as it last was (here, else what was last noted, else `browser`). It then notes the style, if it changed, in `~/.local/state/omarchy-spaces/tab-style` (`paths::tab_style_file()`). `space watch` calls it as it starts and when the config changes, and `space config set` and `unset` after they write. After a hand edit with no `space watch` running, the note catches up on the next `space` run (the workspace hook's `space renumber` is one, soon after), and going back to `browser` closes the gaps through that renumber. The style rides on `monitors::Blocks` (`Blocks::style`), which every place that works out a space's tabs already has, so `Strip` knows it: with `omarchy`, `Strip::reach` is exact, as it is in `home`, and `Strip::new_tab` is the lowest free slot.
- **The watch line** says it per monitor, as `tab_style` (an additive field, so no `VERSION` bump), which `omarchy/Spaces.mjs` reads as `monitor.style`: `tabCells` draws 1-5 always with it, and the tenth as `0`. When the style changes, `space watch` reads Hyprland again at once, and, if it went from `omarchy` to `browser`, runs `space renumber` once to close the gaps (`space config set` does so too).
- **Lua** reads that note (`omarchy_style()` in `hypr/omarchy-spaces.lua`), not the config: `go_to_tab` and `move_window_to_tab` are plain Lua so they can't leave you stuck, and a call to `space` couldn't answer in time. Without the note it's `browser`.

With `omarchy`, `renumber_tabs` renames nothing and only forgets the names of tabs that have ended (so a name doesn't come back on the next tab with that number); it runs on every workspace event for that. Nothing else renames a tab either: `send_tab` and `reorder_tab` move the windows to the workspace of the other number (`move_tab`, `reorder_by_moving`, the way `home`'s tabs are moved) instead of renaming the workspace. A renamed workspace keeps the address it was made with, which `name:` still matches, so with tabs keeping their numbers a number would stay unreachable (or land on the tab after it) as long as that tab lived. Tabs that a browser's numbering renamed before the style changed are the one thing left that is addressed by another number, and nothing puts them right: moving the user's windows while Hyprland drops and makes workspaces and the Lua hooks answer was judged riskier than the limitation. They stop blocking when those tabs end, and a restart clears them, as `restore` opens each tab by `name:` on a Hyprland that has no workspaces yet, so a new one is named and addressed alike. Meanwhile `tab reorder` refuses, before it moves anything, in a space that has one (`is_mismatched`), and `reorder_by_moving` otherwise finds each target as the workspaces are now, focuses the tab's own monitor first so that a workspace made meanwhile is made there, and sets `cursor.no_warps` and restores it, with the focused monitor and window. `fresh_key` goes by the same rule for those: the number asked for goes to the tab that has it, and if it can't be made because of one's address, to the next number that is free, not to a tab that is there. The one exception is the tenth: with no free number left in its block, the number asked for is used as it is, which a leftover renamed tab can hold the address of. They stop blocking as those tabs end.

## An empty space

A space is the workspaces and windows Hyprland has with its name (`src/live.rs`), so with `tabs.style = "browser"` one with no window exists only while Hyprland keeps a workspace of it: that of a monitor that shows it. `space new` with nothing to open (`src/newspace.rs`) just goes to the new space's first tab, which Hyprland makes as you arrive, and drops the workspace when you leave it empty. Nothing else keeps it or ends it: its folder is in `spaces.json` from the start, which names it, and `space watch` prunes the entry once the workspace is gone, as for any space that ends. `space renumber` only closes gaps between a space's tabs, so it does not touch it while you are on it. `switch` forgets where you left a space that ended so.

### Kept empty spaces

With `tabs.style = "omarchy"` an empty space is kept until it is closed, and the record of it is `spaces.json`, not a Hyprland workspace (workspace rules can't be removed one by one, and a space with no window needs no workspace). `live::rows` lists the spaces Hyprland has and those the store has an entry for; `Store::prune(live, keep)` drops an entry with no workspace only when `keep` is false, and `Live::style` (from the snapshot's `Blocks::style`) says which, so a reading is judged by one style. `Row::kept` says that a space stays when it empties; it is on the watch line and in `space ls --json` and the events as `kept` (additive, no `VERSION` bump).

- Going to one (`switch`, `space go`, `next` and `prev`, the sidebar's click) focuses `<id>:<tab>` by name, which Hyprland makes, as it makes a new space's first tab, and the tab it was left on comes from `last` as for any other. `switch`, `leave_tab`, `send_window` and `send_tab` forget where a space was left only when it can't be kept (`forget_ended`).
- It ends only through `space close`, which, in this style, marks a space Hyprland still has as `closing` before its windows are asked to close (so the watcher doesn't make its entry again while they are on their way out, with its place reset), and removes the entry of one it has no workspace of. A close that an app cancels leaves `closing` set, and the space ends the next time it empties. 
- Its tab names are not kept (a name goes with its tab), everything else in the entry is. Nothing renumbers it: `space renumber` only walks the spaces that have workspaces.
- Its id stays in `spaces.json`, which `fresh_id` skips, so `space new` never reuses it; `space restore` gives a restored space its own id back and, in this style, its old place in the sidebar if it had been kept through the restart.
- Kept spaces go only when the browser style was *chosen*: `style = "browser"` in the config, or `space config set` or `unset` putting it back (which notes `release-kept` in the state folder). A config that is missing, empty or cut short reads as a browser's by default and prunes nothing: the entries wait, unlisted, marked `kept`. Whenever a save drops kept spaces, `spaces.json` is first copied to `spaces.json.bak-<ms>` (the last five stay). To get spaces back: stop `space watch`, copy a backup over `spaces.json`, set `tabs.style` to `omarchy`, start it again.
- A space made with something to open whose window never came is `fresh` and isn't kept until it shows a window. `closing` is a time and lapses after 30 seconds, so a cancelled close doesn't last.
- Going back to `browser` (chosen) prunes every empty entry at the next reading; `space watch` also forgets where they were left (`ended_kept`).
- Known gap: `space status set --space <kept space>` reports are dropped while the space has no workspace (`apply_reports` prunes reports for spaces that aren't live).

What a new space opens is read from the config as it opens (`[new_space]`), and Omarchy's agents from `omarchy-default-agent`'s own list (`src/newspace.rs`). `space config` and the Settings screen work from one list of settings, `SETTINGS` in `src/settings.rs`; `space config set` and `unset` edit the one key with `toml_edit`, so the rest of the file stays as it was.

## Adding a setting

A setting is one entry in `SETTINGS` (`src/settings.rs`) and the field in `Config` (`src/config.rs`) that it controls. The entry is its `key` (`section.name`, as in `config.toml`), `label`, one line of `help`, its `kind`, its `default`, and `get`, how to read it from `Config`:

- `Kind::Bool`: a switch.
- `Kind::Choice(&[Choice { value, label }, ...])`: one of a fixed list.
- `Kind::BrowserProfile`: one of a list that changes with Omarchy's default browser (`browser.profile`: Automatic and the profiles of the default Chromium-family browser, read from its `Local State` through a per-command `ProfileCache` at most once per `schema` or `set`, and never for unrelated `config get` keys). `set` resolves a folder or unique profile name and writes both `[browser] profile` and `[browser] profile_browser` (clearing `profile_browser` on `auto` or `unset`). `get` and `schema` judge it like a choice against the current default browser: a deleted profile, a display name written by hand instead of a folder, a profile saved for a different browser, an unreadable `Local State`, or a non-Chromium default browser is a `problem` of `browser.profile` alone, shown as `auto`, and never stops the file loading (`Config` holds any string, and a non-table `browser = "..."` warns as unknown instead of failing the load).
- `Kind::Multi { options, none, unknown }`: any of a list that a function gives (`newspace::options`), `none` having the empty list its own exclusive word.

A setting of the kind `Multi` can group its options: an `Opt` names its `group`, and the setting's `groups` (`Group { name, grid }`) say how the panel draws it. A group with `grid: true` is a grid of icons with short names under a subheading, the cursor moving through its cells; without, it is rows under the subheading. `new_space.open` groups its agents as a grid. Ungrouped options are rows.

A new section also needs:

- a line in `SECTIONS` (`(id, title, page)`): its title, and the `page` it is on. The panel's tabs are the pages, in the order they first appear, and a page's sections are together (a test checks it). Name an existing page to put the section on it, or a new one for a new tab; a page of one section shows no title for that section, its tab being the name. `schema --json` carries the `page` on each section and on each setting, additively (no `version` bump);
- a field in `Config` (`src/config.rs`) of its own struct, with the settings' defaults, `#[serde(default)]`, and `#[serde(flatten)] unknown` like the others;
- a line in `Config::unknown()`, so a typo in that section warns.

A test checks that every entry's `default` is `Config`'s own, that its section and key are well formed, and that writing a value of each setting to an empty file reads back as that value (so a key that doesn't match its field fails).

That is all: `space config get`, `set`, `unset` and `schema` know it, with its value checked and written by the same `toml_edit` path as the others, and the Settings screen (`omarchy/SettingsPanel.qml`) draws it from `space config schema --json`, with no QML to write: its page (a tab), the section title, then a tick box for a switch, radio rows for a choice, or tick rows (or a grid) for a list, one keyboard cursor through the page shown, each change run as `space config set`. A choice of more than `LONG_CHOICE` (6) options in no group, such as the browser profiles, is laid out in two columns (a `grid` item with `cols: 2`, `moveCursor` and `atTop` taking its width from the item). The pages come from `Spaces.schemaPages`, `Spaces.settingsItems(settings, page)` lists one, and the Controller keeps the page shown (`settingsPage`) while the shell runs. Only a setting of a new kind needs the panel taught (`Spaces.settingsItems`, `Spaces.toggled`, `Spaces.settingArg` and `Spaces.moveCursor` in `omarchy/Spaces.mjs`, and its row in `SettingsPanel.qml`). `get` and the schema judge the file as `Config::load` does (`judge` in `src/settings.rs`): as a whole. A file that isn't TOML, or has a value that isn't valid, isn't used at all, so every setting shows its default, each with a `problem` that names the bad key; `set` replaces the bad value. A `tabs.style` that is neither style is the exception, as `Config` reads it as `browser` and the rest of the file counts: it alone has a `problem`. `set` and `unset` hold `.config.lock` over their read and write. The plugin's QML must stay to syntax the shell's QML engine reads: no object rest or spread (`{ a, ...rest }`), which made the whole plugin go dark.

Paths and free strings aren't kinds yet, so `sounds.done` and `sounds.waiting` stay in the file.

## State

`~/.local/state/omarchy-spaces/spaces.json` holds what Hyprland can't about each live space: the name, icon and metadata you gave it, the terminal it follows and that terminal's last folder. The saved sessions are beside it (see [Restoring your spaces](../guide/restore.md#whats-saved)); `space watch` saves them as they change, and after a restart the plugin runs `space restore`.

All of these say their `version`. One that can't be read, or that a newer `space` made, is put aside as `<name>.broken-<time>` beside it rather than saved over.
