# Fork-only companions

Things this fork keeps outside the Rust core, built on `space`'s public primitives (`space current`, `space ls --json`, `space window ls --json`, `space window go`, `space meta`). They are not meant for upstream.

- `settings/`: `space-settings`, the Settings screen's backend (below). Rust.
- `bin/space-open-link`: links from other apps open in the space you are in, with a browser profile per space (meta `browser.profile`, `browser.profile_browser`) or for all (`[browser] profile` in `config.toml`), plus `--open-profile` and `--new-window-for-address` for opening or intercepting profile switches in the current space. Python 3, standard library only. See [docs/guide/browser.md](../docs/guide/browser.md).
- Profile picker (`omarchy/ProfilePicker.qml`, `spaces.open_browser_profile()`) and Hyprland cross-space Chrome activation interceptor (`hypr/omarchy-spaces.lua` `window.urgent` + `focus_on_activate = false`).

Tests: `python3 -I -m unittest discover -s fork/tests` (a fake `space`, `hyprctl` and browser on PATH, all in a temp folder).

Install: link `fork/bin/space-open-link` into `~/.local/bin`, then run `space-open-link --hook` once.

## Performance

Moving these out of the Rust core must not make them slower or staler than the versions they replaced. Each change here gets a row comparing the old fork version, the new one, and how it was measured. The timings were taken on the owner's desktop on 1 Dec 2026. Rerun them after big changes.

**Sidebar window search** (`find_window`, `search.windows`): it used to get windows in the `space watch` line, and now reads `space window ls --json`.

| | Old (`clients` in `space watch`) | Now (`space window ls`, driven by Hyprland events) |
|---|---|---|
| List ready when a search opens | Instantly | Instantly: kept current in the background |
| Window opens, closes or moves | ≤2 s | ~0.1 s (120 ms debounce after Hyprland's event) |
| A title changes during a search | ≤2 s | ~0.1 s |
| Cost with the sidebar closed | One watch line per change | ~1 read per 30 s idle (measured). Title events are ignored until a search opens |
| One read | — | `space window ls --json`: 16–21 ms |

**Links from other apps** (`space-open-link`): this replaced `space browser --hook`'s Rust path.

| | Old (Rust) | Now (Python script) |
|---|---|---|
| Time before the browser is started | A few ms | ~70–100 ms: Python start 13 ms, `space current` 10 ms, `space window ls` ~20 ms, Chrome's `Local State` read. `--profiles` takes 72–96 ms end to end |
| Next to the browser opening | — | Not noticeable: a Chrome window takes most of a second |

**Settings screen** (`space-settings`): this replaced `space config`.

| | Old (`space config`) | Now (`space-settings`) |
|---|---|---|
| `get` | Same code | 2–7 ms |
| Profile menu: choosing a profile | One command | Two `space meta` commands, ~10 ms each |

**Tab count after a space's name** ("ShareX Rust (3)", added 5 Dec 2026): new, so there is no old version to compare with.

| | Now |
|---|---|
| Where the count comes from | A `tabs` number on each space in the `space watch` line (src/view.rs), from the same `tabs::on_monitor` the bar uses |
| Extra processes or polling | None: it arrives with the watch line the sidebar already reads |
| Cost per watch line | In-memory counting only; for 20 spaces, 2 screens and 100 windows, roughly 20k comparisons (reviewed, not timed) |
| Updates | As soon as a tab opens or closes, with the next watch line |

If a row ever gets worse than "Old", fix it in the fork first, by listening to events rather than polling. When the fix needs something `space` doesn't offer, propose the smallest missing primitive upstream.

## `space-settings`: the Settings screen's backend

`space-settings` reads and changes `~/.config/omarchy-spaces/config.toml` without touching the rest of the file. Upstream keeps its configuration in the file alone (no settings UI, config-writing command or registry in `space`), so this lives here: its own crate, `fork/settings` (a member of the workspace, built with `space`), which uses `omarchy_spaces`'s `Config` to read the file as Spaces does, and `toml_edit` to write one key. `space` never writes the config. The sidebar's Settings screen (`omarchy/SettingsPanel.qml`) runs it, so it has to be on the `PATH` the shell has, as `space` is.

Install: `cargo build --release` builds it with `space`; copy `target/release/space-settings` next to `space` (`~/.local/bin`, through a temporary file and `mv` while the shell runs it), or `cargo install --path fork/settings` (into `~/.cargo/bin`, which must be on the shell's `PATH`). Tests: `cargo test -p space-settings`.

```sh
space-settings get restore.enabled                  # what the config has, else the default: true
space-settings get tabs.style --json             # as JSON: "omarchy"
space-settings get                               # every setting, as key = value lines
space-settings get --json                        # every setting, as a JSON object
space-settings set restore.enabled off              # true, false, on or off
space-settings set tabs.style omarchy            # a choice
space-settings unset restore.enabled                # back to the default: takes the key out of the file
space-settings schema --json                     # every setting, with its options and current value
```

A setting is its key in `config.toml`, `section.name`: `restore.enabled`, `sounds.enabled`, `tabs.style` and `browser.profile`. `sounds.done` and `sounds.waiting` are paths, and the `command` of `[new_space]` and `[new_tab]` is a command, so they are for the config file only. There are two kinds:

- a switch (`restore.enabled`): `true`, `false`, `on` or `off`.
- a choice: one of its options, which `schema` lists. For `browser.profile` they are `auto` and the profiles of Omarchy's default browser, which change with it: `set` takes a profile's folder (`Profile 3`) or its name (any case), and keeps the folder. A name that two profiles have is an error that lists their folders.

`get` says what Spaces is using: the config's value, else the default. A config that Spaces can't load as a whole, because one value in it isn't valid or it isn't TOML, is not used at all, so every setting is its default (and `get` warns of it) until that is fixed. A `tabs.style` that is neither style doesn't spoil the file: it is read as `browser`, with a warning, and the rest counts.

`set` and `unset` change only that key: the rest of `config.toml`, comments included, stays as it is (a setting's old name, as `[restore] auto` for `enabled`, is renamed where it stands, keeping its position and the comments around it, and a file with both is an error naming both), a symlinked file is written through, and its mode is kept. A key that isn't a setting, or a value it can't have, is an error and leaves the file as it was. `set` makes `config.toml` if there isn't one; `unset` of a key that isn't in the file does nothing, and a table that it leaves empty goes too (a comment above it stays), unless it has a comment on its own line.

`schema --json` prints `{ "version": 1, "sections": [...], "settings": [...] }`, each setting being `key`, `section`, `section_title`, `label`, `help`, `type` (`bool`, `choice` or `multi`), `default` and `value` (the current one), and for a choice or a list `options` (each `value`, `label` and an `icon` where it has one: a name in the icon theme) an option's `group` where it has one, and for a list `none` (whether the empty list is one of its values) and `groups` (each group's `name` and whether the panel draws it as a `grid`). `value` is what Spaces is using. When the config can't be loaded as a whole, every setting has the default as its `value` and a `problem` saying that Spaces is using the defaults until the file is fixed, and naming the setting at fault; a `tabs.style` that is neither style has `browser` and a `problem` of its own, and so has a `browser.profile` that isn't a profile of the browser (it has `auto`). `set` replaces a bad value. Only the options that can be used are listed: an agent that isn't installed isn't. It is what the [Settings screen](../docs/guide/sidebar.md#settings) is drawn from, and it runs `set` for each change.

### `space-settings about`: version info

```sh
space-settings about          # a few aligned lines
space-settings about --json   # the same, as JSON
```

It says which versions are in play, so an install where only one binary was updated can show. It compares version numbers only: two builds that report the same version (say, different fork commits of the same release) look alike here:

- `space`: the version of the `space` on `PATH` (`space --version`), `null` if it can't be run.
- `settings`: the root package's version (the `space` crate's) as baked in at build time, not this crate's own.
- `commit`: `{ sha, date }` of the fork commit it was built from, `dirty` whether the tree had uncommitted changes then, `upstream_tag` the nearest `v*` tag reachable from it and `ahead` the fork's own commits (merges left out) since `upstream/main` when that ref exists, else since that tag. The panel says "v0.4.0 + N fork commits".
- `fork` and `upstream`: the two repositories' URLs.
- `mismatch`: `true`, with a `mismatch_reason`, when `space --version`'s version (its second word) differs from the one in the workspace's root `Cargo.toml` at build time. It is `false` when they agree, or when either is unknown (no `space` on `PATH`).

The git facts are baked in at build time by `fork/settings/build.rs`, which runs `git`; with no git, no repository or no tags (a tarball build) they are `"unknown"` (`ahead` and `dirty` are `null`). It runs again when `HEAD`, the ref it points to, the tags, the code or `Cargo.toml` change, so `dirty` is the tree's state at the last such change: commit, then build, for a clean one.

The Settings screen has an **About** tab after the settings' pages (its own page, not a setting: `Spaces.ABOUT_PAGE`, `Spaces.aboutRows`). It runs `space-settings about --json` when it is shown, lists the lines read-only, opens the two repository URLs on a click (only those exact URLs are links), and shows a mismatch as a warning line. Tests: `fork/settings/tests/cli.rs` (`about_*`) and `omarchy/tests/spaces.test.mjs`.

### Adding a setting

A setting is one entry in `SETTINGS` (`fork/settings/src/settings.rs`) and the field in `Config` (`src/config.rs`, in the main crate) that it controls. The entry is its `key` (`section.name`, as in `config.toml`), `label`, one line of `help`, its `kind`, its `default`, and `get`, how to read it from `Config`:

- `Kind::Bool`: a switch.
- `Kind::Choice(&[Choice { value, label }, ...])`: one of a fixed list.
- `Kind::BrowserProfile`: one of a list that changes with Omarchy's default browser (`browser.profile`: Automatic and the profiles of the default Chromium-family browser, read from its `Local State` through a per-command `ProfileCache` at most once per `schema` or `set`, and never for unrelated `get` keys). `set` resolves a folder or unique profile name and writes both `[browser] profile` and `[browser] profile_browser` (clearing `profile_browser` on `auto` or `unset`). `get` and `schema` judge it like a choice against the current default browser: a deleted profile, a display name written by hand instead of a folder, a profile saved for a different browser, an unreadable `Local State`, or a non-Chromium default browser is a `problem` of `browser.profile` alone, shown as `auto`, and never stops the file loading (`Config` holds any string, and a non-table `browser = "..."` warns as unknown instead of failing the load).
- `Kind::Multi { options, none, unknown }`: any of a list that a function gives (a function), `none` having the empty list its own exclusive word.

A setting of the kind `Multi` can group its options: an `Opt` names its `group`, and the setting's `groups` (`Group { name, grid }`) say how the panel draws it. A group with `grid: true` is a grid of icons with short names under a subheading, the cursor moving through its cells; without, it is rows under the subheading. No setting uses it now. Ungrouped options are rows.

A new section also needs:

- a line in `SECTIONS` (`(id, title, page)`): its title, and the `page` it is on. The panel's tabs are the pages, in the order they first appear, and a page's sections are together (a test checks it). Name an existing page to put the section on it, or a new one for a new tab; a page of one section shows no title for that section, its tab being the name. `schema --json` carries the `page` on each section and on each setting, additively (no `version` bump);
- a field in `Config` (`src/config.rs`, in the main crate) of its own struct, with the settings' defaults, `#[serde(default)]`, and `#[serde(flatten)] unknown` like the others;
- a line in `Config::unknown()`, so a typo in that section warns.

A test checks that every entry's `default` is `Config`'s own, that its section and key are well formed, and that writing a value of each setting to an empty file reads back as that value (so a key that doesn't match its field fails).

That is all: `space-settings`'s `get`, `set`, `unset` and `schema` know it, with its value checked and written by the same `toml_edit` path as the others, and the Settings screen (`omarchy/SettingsPanel.qml`) draws it from `space-settings schema --json`, with no QML to write: its page (a tab), the section title, then a tick box for a switch, radio rows for a choice, or tick rows (or a grid) for a list, one keyboard cursor through the page shown, each change run as `space-settings set`. A choice of more than `LONG_CHOICE` (6) options in no group, such as the browser profiles, is laid out in two columns (a `grid` item with `cols: 2`, `moveCursor` and `atTop` taking its width from the item). The pages come from `Spaces.schemaPages`, `Spaces.settingsItems(settings, page)` lists one, and the Controller keeps the page shown (`settingsPage`) while the shell runs. Only a setting of a new kind needs the panel taught (`Spaces.settingsItems`, `Spaces.toggled`, `Spaces.settingArg` and `Spaces.moveCursor` in `omarchy/Spaces.mjs`, and its row in `SettingsPanel.qml`). `get` and the schema judge the file as `Config::load` does (`judge` in `fork/settings/src/settings.rs`): as a whole. A file that isn't TOML, or has a value that isn't valid, isn't used at all, so every setting shows its default, each with a `problem` that names the bad key; `set` replaces the bad value. A `tabs.style` that is neither style is the exception, as `Config` reads it as `browser` and the rest of the file counts: it alone has a `problem`. `set` and `unset` hold `.config.lock` over their read and write. The plugin's QML must stay to syntax the shell's QML engine reads: no object rest or spread (`{ a, ...rest }`), which made the whole plugin go dark.

Paths and free strings aren't kinds yet, so `sounds.done` and `sounds.waiting` stay in the file.
