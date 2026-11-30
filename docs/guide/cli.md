# Command line

Everything you can do with the `space` command. `space help` lists the commands too.

## Spaces

```sh
space new [dir]              # open a space in the folder you are in or dir, with what [new_space] says to open
space go <space>             # go to a space where you left it
space go --nth <n>           # the space n places down the sidebar, home being 0
space next                   # the space below the active one, wrapping around
space prev                   # the space above it
space rename [space] <name>  # name a space; "" for its folder's name
space icon [space] <icon>    # a glyph, emoji, or image file for a space's badge; "" for its letters
space reorder <space> <n>    # move a space to position n in the sidebar, 1 being the first below home
space close [space]          # close a space's windows
space current                # the space a command run here acts on
```

A space left out is the one the command is run from (see [Where a command acts](#where-a-command-acts)).

`space go` takes `--no-warp` to leave the pointer where it is, rather than move it to the window you land on, as Omarchy has Hyprland do. The sidebar uses it so clicking from space to space doesn't take the pointer away.

`space new` takes `--name <name>` to name the space right away, `--silent` to open it without going there, `--json` to print its id (and its window; with no `--silent`, what `[new_space]` (or `--open`) opens decides it: it may be Files' window, or none if nothing opens), and `-- <cmd...>` to run a command in its terminal (returning to your shell when it exits, or closing the terminal on exit when `--exec` is also set).

The config's [`[new_space] open`](configuration.md#what-a-new-space-opens) is for a space opened without `--silent` and without `-- <cmd...>`, as the sidebar's `+` and a key do. With either, so in a script, only a terminal opens, unless `--open` says otherwise.

`--open <what>` says what to open for this space, in place of that setting: any of `terminal`, `files` and an Omarchy agent's id, comma-separated, as `--open files,claude`, side by side on its first tab. `--open none`, or `--open ""`, opens an empty space, which you go to and which ends if you leave it empty (with `tabs.style` `omarchy`, it is kept until you close it). A mistake in `--open` (a word it doesn't know, an agent that isn't installed) opens nothing and says so. `-- <cmd...>` runs in the terminal, so a terminal opens for it, first, if `--open` has none. An empty space can't be opened with `--silent`, as it only lasts while you're on it, unless `tabs.style` is `omarchy`, which keeps it: then `--silent` makes it without going there.

## Tabs

```sh
space tab new                           # open a tab, with a terminal in its space's folder
space tab go <n>                        # go to tab n of the active space on this monitor, or to a tab by its id
space tab next                          # the active space's next tab, wrapping around
space tab prev                          # its previous tab
space tab rename [tab] <name>           # name a tab; "" for its window's name
space tab reorder <tab> <n>             # move a tab to position n among its space's tabs
space tab close [tab]                   # close a tab's windows, and leave it if you're on it
space tab send [tab] <space|next|prev>  # a tab to another space
```

A tab left out is the one the command is run from.

`space tab new` takes `-s <space>` to open it in another space, `--dir <dir>` to open its terminal there, and `--name`, `--silent`, `--json`, `--exec` and `-- <cmd...>` as `space new` does.

`space tab go` takes `--no-warp` as `space go` does, which the bar uses when clicking tabs.

## Windows

```sh
space window ls [--json]                                             # list windows across spaces, the focused one marked; --json for scripts
space window go <address>                                            # go to a window, in its space and its tab, on its monitor, and focus it
space window send <space|next|prev> [--silent] [--window <address>]  # the window to another space, on the tab you left it on
space window tab <n> [--silent] [--window <address>]                 # the window to tab n of its space on this monitor
```

`ls` lists every window across spaces (`home` included), ordered by space, tab and address; windows on special workspaces aren't listed. `--json` prints `{ version, windows }`, each with its `address`, `space` (the id), `space_label`, `tab` (the id, or `null` on a workspace without a number), `slot` (the tab number shown on its monitor, or `null`), `monitor` (or `null`), `class` (the app), `title`, `focused`, and, for attached companion terminals, `session` (`{ provider, token }`). `go` takes you to the window at the address, on the tab it is on and not the one you last left its space on, whichever monitor that is; going back to the space then lands on that tab. The rest take the focused window. `--window` names another, by the address `hyprctl clients` shows, so a script can say which window it means when focus may move before the command runs. The window's own space and tab are then where it moves from and what "the tab you left it on" means; `next` and `prev` still count from the space you are on. If the window is gone, nothing happens.

Together, `ls --json` and `go` make a window finder: [`examples/space-find-window`](../../examples/space-find-window) lists every window in Omarchy's menu and goes to the one you pick.

## Data of your own

A space can hold data for your scripts and agents: any JSON, by key. It shows in `space ls --json` and `space events`, and comes back after a restart. Spaces itself never reads it.

```sh
space meta get [key]          # all of a space's data, or one key's
space meta set <key> <value>  # set a key to a string, or to JSON with --json
space meta rm <key>           # remove a key
```

Each takes `-s <space>` for a space other than the one it's run from.

## Settings

```sh
space config get restore.auto                  # what the config has, else the default: true
space config get new_space.open --json        # as JSON: ["files","claude"]
space config get                               # every setting, as key = value lines
space config get --json                        # every setting, as a JSON object
space config set restore.auto off              # true, false, on or off
space config set new_space.open files,claude   # a list: comma-separated; or none
space config unset restore.auto                # back to the default: takes the key out of the file
space config schema --json                     # every setting, with its options and current value
space config agents                            # Omarchy's agents, as JSON, with whether each is installed
```

A setting is its key in `config.toml`, `section.name`: `new_space.open`, `restore.auto`, `restore.agents`, `restore.browsers`, `sounds.enabled`, `tabs.style` and `browser.profile`. `sounds.done` and `sounds.waiting` are paths, so they are for the config file only. There are three kinds:

- a switch (`restore.auto`): `true`, `false`, `on` or `off`.
- a choice: one of its options, which `schema` lists. For `browser.profile` they are `auto` and the profiles of Omarchy's default browser, which change with it: `set` takes a profile's folder (`Profile 3`) or its name (any case), and keeps the folder. A name that two profiles have is an error that lists their folders.
- a list (`new_space.open`): any of its options, comma-separated, in the order you give, or `none` for the empty list. For `new_space.open` they are `terminal`, `files` and an Omarchy agent's id.

`get` says what Spaces is using: the config's value, else the default. A config that Spaces can't load as a whole, because one value in it isn't valid or it isn't TOML, is not used at all, so every setting is its default (and `get` warns of it) until that is fixed. A `tabs.style` that is neither style doesn't spoil the file: it is read as `browser`, with a warning, and the rest counts.

`set` and `unset` change only that key: the rest of `config.toml`, comments included, stays as it is, a symlinked file is written through, and its mode is kept. A key that isn't a setting, or a value it can't have, is an error and leaves the file as it was. `set` makes `config.toml` if there isn't one; `unset` of a key that isn't in the file does nothing, and a table that it leaves empty goes too (a comment above it stays), unless it has a comment on its own line.

`schema --json` prints `{ "version": 1, "sections": [...], "settings": [...] }`, each setting being `key`, `section`, `section_title`, `label`, `help`, `type` (`bool`, `choice` or `multi`), `default` and `value` (the current one), and for a choice or a list `options` (each `value`, `label` and an `icon` where it has one: a name in the icon theme) an option's `group` where it has one, and for a list `none` (whether the empty list is one of its values) and `groups` (each group's `name` and whether the panel draws it as a `grid`). `value` is what Spaces is using. When the config can't be loaded as a whole, every setting has the default as its `value` and a `problem` saying that Spaces is using the defaults until the file is fixed, and naming the setting at fault; a `tabs.style` that is neither style has `browser` and a `problem` of its own, and so has a `browser.profile` that isn't a profile of the browser (it has `auto`). `set` replaces a bad value. Only the options that can be used are listed: an agent that isn't installed isn't. It is what the [Settings screen](sidebar.md#settings) is drawn from, and it runs `set` for each change.

## Status

Terminals, scripts, and agents can report their own status into Spaces' status dots, sounds, and `space events` (accepting both Spaces' words and OSC 7501's `blocked`, `error`, and `clear`):

```sh
space status set <state>   # working, waiting (or blocked/error), done, idle, or clear
space status clear         # remove an external status report
```

By default, `space status` acts on the window it is run from (or the space, when `SPACE_ID` is set without a window). Pass `-w <addr>` for a Hyprland window, `-s <space>` for a space directly, or `--pid <pid>` to target a process (or bind cleanup to it). Reports bound to a PID are removed automatically if that process exits or is recycled, and reports are ephemeral (stored in `$XDG_RUNTIME_DIR/omarchy-spaces/status/`, never persisted across restarts).

## The rest

```sh
space browser [<url>]        # a browser window in the space's browser and profile (see browser.md)
space browser --profile <folder|name|default> [--space <space>]  # which profile a space's links open in (see browser.md)
space browser --hook          # open links from other apps in the space you are in; --unhook puts Omarchy's entry back
space ls [--json]            # list spaces with window counts; --json, for scripts, with all there is
space events                 # a line of JSON each time something changes, for scripts
space restore                # open the spaces from before the last restart again
space restore <file>         # or those of an earlier session
space terminal [-s <space> | --beside <window>] [--silent] [--json] [--exec] [-- <cmd...>]  # a terminal in the folder you are in, a space's, or on a window's tab; optionally runs a command
space watch [--sounds]       # what the plugin runs, and for it alone; --sounds also rings for agents
```

## Names and ids

A space can be given by what it's called or by its id (`s1`, as `space ls` shows), which stays with it across restarts and is never another's.

A tab is given by its id, as `space ls --json` shows it. `space tab go 2` goes to the tab that shows as 2 on the monitor you are on. In a space, a number past the last tab goes to a new one after it, as tabs have no gaps, unless `tabs.style` is `omarchy`, when it goes to exactly that tab, new if it's empty (and `space tab new` takes the lowest number with no tab).

## Where a command acts

A command given no space or tab acts on the one it's run from: the window it runs in. So an agent working in another space names or closes its own space, not the one you're looking at. Run from a key binding or the launcher, which aren't in a window, it acts where you are.

A terminal that Spaces opens has `SPACE_ID` set to its space, for when there's no window to go by, as in tmux. That gives the space but not the tab, so there a tab command needs the tab's id.

`space current` prints the space a command would act on. `--json` adds its tab and window, and where you are.

## JSON for scripts

`space ls --json` prints `{ version, monitors, spaces }`:

- `monitors` lists each monitor and the space it shows (`{ name, space }`), or `null` when Hyprland can't be reached.
- A space has its `tabs`, each with its `id`, for commands, and its `slot`, the number it shows on its `monitor` (`null` for none). It has its `meta` too.
- `browser_profile` is the folder of the browser profile its links open in, if you chose one for it (`space browser --profile`), else `null`.
- A terminal's `tab` is its tab's id. Attached companion terminals also include `session` (`{ provider, token }`).
- `status` is `working`, `waiting` or `null`. Only `space watch`, which follows agents, can tell that one is done, so `space events` says so but `space ls` can't.
- `version` goes up only when a change would break a script. New fields can come without.

Pass a tab's id as it is rather than reading or making one up: what it's made of can change, and moving a tab gives it another.

## Events

`space events` prints a line of JSON each time something changes. The first is a `snapshot` of it all: where you are, as `focused`, whether `space restore` is opening a saved session, as `restoring` (so a script can wait for it before opening windows of its own), and the `spaces`, as `space ls --json` prints them. Each line after it is one change, by its `type`:

- `space.created`, `space.removed`
- `space.focused`: you went to another space
- `space.changed`, with what did, as `changed`: its `meta`, its `status`, or its `terminals`, say
- `tab.created`, `tab.removed`, `tab.changed`
- `status.changed`: an agent in a terminal is working, waiting or done, or no longer
- `restore.started`, `restore.finished`: `space restore` began opening a saved session, or is done, after the changes for the windows it opened

`--type status.changed,space.focused` prints only those, and `--no-snapshot` leaves the snapshot out.

The `snapshot` and the `space.*` events carry each space's `clients`, as `space ls --json` has them. A window whose title alone changes raises no `space.*` event, so a script that reads `clients` from the events has them as of the last other change. `space ls --json` is always current.

The events come from `space watch`, which the plugin runs, so they say what the sidebar shows. Without it, `space events` waits for it. When it restarts, as it does after an update, another snapshot comes, as things may have changed in between.

Each line has a `seq`. The changes count up by one from the snapshot's, and a new watch starts again from 0.

A tab that moves, or is numbered again, gets another id, so it shows as one tab removed and another created.

`space watch` prints what the plugin reads, for it alone: it changes with the plugin.
