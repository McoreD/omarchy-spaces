# The sidebar and the bar

The spaces have their own column down the left of the screen. The active space's tabs sit beside it on Omarchy's bar, in place of its workspaces. Both take the bar's look, which double-clicking the bar cycles between opaque, glassy and clear.

## The rail

Collapsed, the column is a rail of badges, one per space: two letters for its name, in a colour from the theme that stays with the name. The space you're in is outlined. A dot on a badge is an [agent's status](agent-status.md). Point at a badge, and the space's name shows beside it.

A key bound to `spaces.toggle_rail()` hides the rail, so your windows reach the screen's edge, and shows it again. The logo stays on the bar, and expanding the sidebar still shows all of it. It stays hidden across restarts.

## The sidebar

Click the logo above the rail, or press a key bound to `spaces.toggle_sidebar()`, to expand it and see each space's name. Your windows and the bar's tabs slide aside to reveal it, and the keyboard stays with your windows. A key bound to `spaces.find_space()` searches it, expanding it first if it's collapsed. See [Keys](keys.md) and [Searching](#searching).

## Searching

A key bound to `spaces.find_space()` finds a space: type to filter them by name, best match first. Up and Down (or `Ctrl+N` and `Ctrl+P`) move through the list, Enter, or a click, goes to that space, where you left it, and Escape stops.

With the setting `search.windows` on ([Configuration](configuration.md#search)), finding a space lists windows too: the spaces that match by name, best first, then the spaces that match only by one of their windows, each space followed by its matching windows (by title or app), indented, with their app and tab (a window search also names the space). A space whose name matches always comes before a space matched only through a window. Enter on a window focuses it, in its space and its tab, as finding a window does; Enter on a space goes to the space. The rails on other screens keep showing the spaces. Off, which is the default, it finds spaces by name alone.

A key bound to `spaces.find_window()` finds a window instead, by its title or its app. Searching `antigravity` lists the windows with that in their title or that app, best match first, each with its app, its space and its tab. Enter, or a click, goes to that window: its space, its tab and the monitor it's on, and it takes the focus. This is for a window you can't place, such as a terminal or a browser tab that has a word in its title. The windows of `home` are searched too. Those on a special workspace, a scratchpad, aren't, as they belong to no space. With nothing typed, every window is listed, starting on the one that has focus, so Enter at once stays where you are.

The key for finding windows, pressed during a search of the spaces, turns it into a search of the windows, keeping what you typed; pressed during one of the windows, it ends it. The key for finding spaces ends whichever search is open.

Bind either in `bindings.lua`, as [Keys](keys.md) shows:

```lua
o.rebind("SUPER + P", "Find space", spaces.find_space())
o.rebind("SUPER + SHIFT + P", "Find window", spaces.find_window())
```

## Settings

With the sidebar expanded, the gear beside its toggle opens the Settings screen, beside the sidebar. It has a row of tabs along the top, **General** and **Browser**, and shows one page at a time, each setting with its name and a line of help. The card is as tall as its page needs, up to the height of the screen, and a page longer than that scrolls. It opens on the page you last had open while the shell runs.

- **Switching pages**: click a tab, press Ctrl+Tab or Ctrl+Shift+Tab, or press Up from the first row to put the cursor on the tabs and use Left and Right. Down goes back to the rows.

What is on each page:

- **General, Restore**: whether your spaces, the agents' conversations and the browser's windows come back after a restart (see [Restoring your spaces](restore.md)).
- **General, Sounds**: whether to play a sound when an agent needs you or finishes unseen.
- **General, Tabs**: Like a browser, or Like Omarchy: whether the numbers close up as tabs end, or stay, with 1–5 always on the bar (see [Spaces and tabs](spaces-and-tabs.md#tabs)).
- **Browser**: Open links in: Automatic, or one of the profiles of your default browser (a Chromium-family one), as radio rows in two columns, so a long list is about half as tall. The profiles are read from the browser each time the screen opens, so one you add or rename is there. See [Browser](browser.md#links-and-choosing-a-profile-fork).

A switch is a tick box and a choice, where a setting has one, is a list of radio rows. Each change is saved to `~/.config/omarchy-spaces/config.toml` as you make it (`space-settings set`), leaving the rest of the file as it is, and the screen shows what the file says each time it opens. If a change can't be saved, the reason shows under that setting. If the file has a value that isn't valid for a setting, that setting shows its default with a note, and changing it replaces the bad value; the other settings are read as usual. Up and Down move through the rows (the section titles are skipped) and, in a grid or in two columns, by a row, with Left and Right moving along it; Space or Enter changes the one under the cursor, a click does too, and Escape or a click outside closes the screen. The list scrolls with the cursor. `omarchy-shell shell call com.t4t5.spaces settings ''` opens it, or closes it if it's open.

The screen is drawn from `space-settings schema --json`, so a setting that command lists is on it with nothing else to add. `sounds.done` and `sounds.waiting`, which are paths, are for the config file only.

See [Configuration](configuration.md) for what each setting does, and [`space-settings`](../../fork/README.md#space-settings-the-settings-screens-backend) to change them from a script.

## Browser profile

Right-click a space and choose **Browser profile…** to have its links open in one profile of your browser, whatever profile its windows are in. The menu gives way to a list: **Use default** (with what the default is, from Settings, on its right), then the profiles, the space's own ticked. Up and Down, Tab, `j` and `k` move through it as through the menu, Enter picks, and Escape closes. It sets the space's meta keys `browser.profile` and `browser.profile_browser`; `home` has no menu, so set its with `space meta set --space home`. See [Browser](browser.md#links-and-choosing-a-profile-fork).

## Icons

Right-click a space to give its badge an icon in place of its letters: a Nerd Font glyph, an emoji, or a custom image file (`png`, `svg`, `jpg`, `webp`, `ico`). Tab switches between glyphs and emoji, type to search both at once, or click **Choose image from Files…** (or press `Ctrl+O`) to pick a logo from Files. The badge shows the icon under the cursor until you pick one.

## The logo

With the tabs first in the left section of a bar along the top or bottom of the screen, the sidebar's header is on the bar, over the rail:

- The Omarchy logo expands or collapses the sidebar.
- When the sidebar is expanded, its title shows beside the logo, with the settings gear and a toggle at its right edge.
- A right-click on the logo opens the Omarchy menu.

Anywhere else, the sidebar has its header, with the gear and the toggle, at its own top.

## Keeping Omarchy's menu on the bar

Put it before the tabs, and the sidebar draws its own header:

```sh
omarchy plugin enable omarchy.menu --section left --index 0
```

## Customizing the tabs

The tabs sit past the sidebar's edge, and two keys on the `com.t4t5.spaces` entry in `~/.config/omarchy/shell.json` set them: `tabs` for Spaces' own tabs, and `tabsWidget` to show another widget in their place.

### Spaces' own tabs

`tabs` holds their settings. Leave it out for the defaults, or set it to `false` to hide Spaces' own tabs:

```json
{
  "id": "com.t4t5.spaces",
  "tabs": {
    "numerals": ["一", "二", "三", "四", "五", "六", "七", "八", "九", "十"],
    "labels": false,
    "widgets": [{ "id": "tab-icons", "type": "qml" }],
    "newTab": false
  }
}
```

- `numerals`: a list of strings to number tabs 1–10 with, or `false` for no numbers.
- `labels`: `false` shows only the numbers (and any `widgets`), without the tabs' names.
- `widgets`: widgets to show inside each tab, after its numeral and before its name, side by side, in order. Written as in `tabsWidget` below. With `numerals: false` and `labels: false` too, tabs show only their widgets (falling back to the tab number when empty).
- `newTab`: `false` hides the `+`.

### Writing a tab widget

A widget in `tabs.widgets` is a QML item. Spaces sets these properties once it loads, if it has them, and again as they change, so bind to them rather than marking them `required`:

- `tab`: the tab, `{ id, slot, label, named, status, apps, active }`, as in `spaces.tabs` below. `apps` are the apps open in it, each once, last used first, as `{ class, program }` (`program` is what runs in a terminal, `""` otherwise).
- `settings`: the rest of its entry.
- `foreground`, `accent` and `statusColors`: the bar's colours.
- `maxWidth`: the room inside the tab.

Make it as wide as it needs to be with `implicitWidth`. A widget with nothing to show sets `visible: false`, and takes no room. Widgets only show: clicks, right-clicks, double-clicks and drags go to the tab.

[`examples/tab-icons`](../../examples/tab-icons) uses this to show each tab's open apps as icons (from your desktop icon theme, a folder of SVGs, or a Nerd Font glyph map).

### Another widget in place of the tabs

`tabsWidget` takes a bar widget entry, written as in the bar's own layout: any bar widget by its id, or one of your own as a custom QML module. `{ "id": "my-tabs", "type": "qml" }` loads `~/.config/omarchy/bar/modules/my-tabs.qml`, and `{ "source": "~/path/to/MyTabs.qml" }` loads that file. The rest of the entry is the widget's settings.

```json
{
  "id": "com.t4t5.spaces",
  "tabsWidget": { "id": "io.github.someone.kanji-tabs", "compact": true }
}
```

- A plugin's widget is only loaded while its id appears in `shell.json`'s layout or `plugins` list, and Spaces' entry doesn't count. Add it to `plugins` as well: `"plugins": [{ "id": "io.github.someone.kanji-tabs" }]`.
- Until the widget loads, or if it never does, the slot shows Spaces' own (unless `tabs` is `false`).
- Widgets get the bar's API that Spaces has. Omarchy's own widgets that rely on the bar's services may not work in the slot.

### Writing a tabs widget

A widget for `tabsWidget` is an ordinary bar widget: Spaces sets `bar`, `moduleName` and `settings` once the widget loads if it has those properties, as the bar does (so bind to them rather than marking them `required` or reading them in `Component.onCompleted`). It also sets:

- `maxWidth`: the room left before the bar's clock (`Infinity` when there's no limit). The widget should fit itself in it.
- `spaces`: the space and its tabs, and what you can do with them.

`spaces` has:

- `version`: the version of this API, now `1`.
- `space`: the space shown on this screen, `{ id, label, named, icon, folder, meta, status, terminals }`. `icon` is a glyph, emoji, image path, or `""`; `folder` is the space's folder path or `""`; `meta` is its metadata object (`space meta`); `status` is `""`, `"working"`, `"done"` or `"waiting"`; `terminals` is its terminal windows, each `{ address, tab, folder, program, label, title, status, statusChangedAt }`. A terminal's `title` is its window's title, and `statusChangedAt` when its `status` last changed, in milliseconds since 1970 (`0` with no status). Spaces counts that from when it started watching, so it starts over when the shell restarts.
- `spaces`: every space in sidebar order, each `{ id, label, named, icon, folder, meta, status, active, windows, leftAt, terminals }`.
- `tabs`: its tabs, each `{ id, slot, label, named, status, apps, active }`. `slot` is the tab's number; `status` is `""`, `"working"`, `"done"` or `"waiting"`; `apps` are the apps open in it, each once, last used first, as `{ class, program }` (`program` is what runs in a terminal, `""` when there's none).
- `sidebarOpen`: whether the sidebar is expanded on this screen.
- `renaming`, `renameText` and `renameSelected`: the id of the tab being renamed, the name typed so far, and whether all of it is selected (so the next keypress replaces it). Spaces takes the keys: Enter keeps the name, Escape drops it.
- `goToSpace(id)`, `goToTab(target)` and `goToWindow(address)`: a tab by its id or its number, a window by its address.
- `newSpace()` and `newTab()`.
- `renameSpace(id)` and `renameTab(id)`: starts renaming a space or a tab, or with `""` the one you're on.
- `reorderSpace(id, position)` and `reorderTab(id, position)`: moves it to a position, counting from 1. Spaces count from the first below `home`.
- `openSpaceMenu(id, x, y)` and `openTabMenu(id, x, y)`: opens its menu at a point in the widget's window, from `mapToItem(null, x, y)`.
- `toggleSidebar()`.
- `search()`: searches the spaces, expanding the sidebar first if it's collapsed.

Treat the `id`s as opaque: pass them back to `spaces`, but don't read anything into their form. New fields can be added to `spaces` at any time. Spaces is young, so a field may still change or go, but when one does `version` goes up and the change is in the release notes, so a widget can check `spaces.version` before relying on it.

```qml
import QtQuick
import qs.Commons
import qs.Commons as Commons

Item {
  property var bar: null
  property var spaces: null
  property real maxWidth: Infinity

  implicitWidth: row.implicitWidth
  implicitHeight: Style.bar.sizeHorizontal

  Row {
    id: row
    anchors.verticalCenter: parent.verticalCenter
    spacing: Style.spacing.md

    Repeater {
      model: spaces ? spaces.tabs : []

      Text {
        required property var modelData
        textFormat: Text.PlainText
        text: modelData.slot
        color: modelData.active ? Commons.Color.accent : Commons.Color.bar.text
        font.family: Style.font.family
        font.pixelSize: Style.font.body

        MouseArea {
          anchors.fill: parent
          onClicked: spaces.goToTab(modelData.id)
        }
      }
    }
  }
}
```

## Customizing the sidebar

The `sidebar` key on the `com.t4t5.spaces` entry in `~/.config/omarchy/shell.json` sets the sidebar:

```json
{
  "id": "com.t4t5.spaces",
  "sidebar": {
    "width": 240,
    "widgets": ["header", "spaces", { "id": "my-agents", "type": "qml" }, "search"],
    "space": {
      "widgets": [{ "id": "space-git", "type": "qml" }]
    }
  }
}
```

- `width`: how wide the sidebar is when expanded, `200` by default.
- `tooltips`: `false` to stop the rail naming the space under the pointer.
- `widgets`: what the sidebar shows, from the top down. Leave it out for `["header", "spaces", "search"]`.
- `space.widgets`: widgets to show on a line under each space's name, side by side, in order.

Widgets of your own are written as in the bar's own layout, as for `tabsWidget`: a plugin's widget by its id (in `plugins` as well), `{ "id": "my-widget", "type": "qml" }` for `~/.config/omarchy/bar/modules/my-widget.qml`, or `{ "source": "~/path/to/MyWidget.qml" }`. The rest of the entry is the widget's settings.

### What the sidebar shows

`widgets` can hold Spaces' own parts, by name, as well as widgets of yours:

- `"header"`: the title and the toggle. It hides while the header is on the bar (see [The logo](#the-logo)). `title` changes its title from `Spaces`.
- `"spaces"`: the spaces. `"newSpace": false` hides **New space** under them.
- `"search"`: the search. `placeholder` changes its text from `Search`.

Each part is as tall as it needs to be, apart from the spaces, which take the room the others leave. Any entry can change that:

- `height`: how tall it is.
- `weight`: takes a share of the room the others leave, by its weight. The spaces have `1`.
- `minHeight` and `maxHeight`: how short or tall it can be. A number up to `1` is a share of the sidebar's height, so `0.4` is two fifths of it.

### Writing a sidebar widget

A widget in `widgets` is a QML item. Spaces sets these properties once it loads, if it has them, and again as they change, so bind to them rather than marking them `required`:

- `spaces`: the spaces, and what you can do with them, as for [a tabs widget](#writing-a-tabs-widget). `goToWindow(address)` with a terminal from `spaces.spaces` goes to it, say.
- `sidebar`: `opened`, whether it's expanded on this screen; `expansion`, how far, from `0` on the rail to `1`; `slot`, how wide the rail's column of icons is; and `visibleWidth`, how much of the widget shows as the sidebar slides.
- `settings`: the rest of its entry.
- `foreground`, `accent` and `statusColors`: the sidebar's colours.
- `maxHeight`: the most room it can have.

Make it as tall as it needs to be with `implicitHeight`. A widget with nothing to show sets `visible: false`, and takes no room. It shows on the rail too: start it at the left edge, `slot` wide, to draw something in line with the badges there, and draw the rest as the sidebar expands.

### Writing a space widget

A widget is a QML item. Spaces sets these properties once it loads, if it has them, and again as they change, so bind to them rather than marking them `required`:

- `space`: the space, `{ id, label, named, icon, folder, meta, status, active, windows, leftAt, terminals }`, as in `spaces` for a tabs widget.
- `settings`: the rest of its entry.
- `foreground`, `accent` and `statusColors`: the sidebar's colours.
- `maxWidth`: the room on the line.

Spaces makes it as wide as its `implicitWidth`, or its share of the line when the widgets don't all fit, so elide text to its `width`. A widget with nothing to show sets `visible: false`, and takes no room. Widgets only show: a click on one goes to its space, and a drag moves the space, as anywhere else on the row.

A widget's QML runs in the shell, once per space on each screen. Rather than running a command from each one, have a script keep what they show in [the space's metadata](cli.md#data-of-your-own) (`space meta`), and have the widget show `space.meta`. Scripts and agents can then read it too.

[`examples/space-git`](../../examples/space-git) does this for each space's git branch: a script that keeps `meta.git` up to date, and a widget that shows it.
