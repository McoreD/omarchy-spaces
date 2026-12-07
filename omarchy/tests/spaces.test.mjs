import { test } from "node:test"
import assert from "node:assert/strict"

import { FORK_URL, UPSTREAM_URL, ABOUT_PAGE, panelTabs, parseAbout, aboutRows, schemaPages, currentPage, pageAfter, atTop, LONG_CHOICE, readCounts, parseSchema, schemaValues, settingsItems, sameItems, isOn, nextFocus, firstFocus, leadIn, moveCursor, optionAt, cellLabel, gridColumns, toggled, settingArg, NONE, cursorIndex, EMPTY, fileUrl, filterIcons, gridMove, isGlyph, isImageIcon, isVersionError, needsUpdate, parseEmojis, parseGlyphs, parseManifestVersion, badgeColor, parseBarEntry, pluginSettings, sidebarSlot, isBuiltinSidebarBlock, sidebarBlockHeights, widgetWidths, tabsSlot, expandPath, customModuleUrl, headerOnBar, numeralFor, publicSpace, publicSpaceRow, publicTab, publicTerminal, closeTabWarning, fairCap, barLook, DEFAULT_PALETTE, monogram, themePalette, ease, filterRows, windowRows, searchRows, combinesSearch, windowDetail, tabCountLabel, parseFlag, sameRows, gapLeft, parseWindows, changesWindows, sameWindows, windowsOf, findTab, focusedMonitor, initialIndex, monitorNamed, nameInput, ordered, orderSettled, parseState, recessAlpha, renameCommand, rowActions, browserProfileChoices, profileChoicesError, profileActions, profileCommand, pickedProfileCommand, score, stepAction, statusColors, tabActions, windowMotion, startsDrag, dropIndex, dragShift, moveRow, tabDragOffset, tabDropIndex, reorderTabs, sameTabs, tabCells, tabGaps, tabShifts, groupId, groupName, sumWidths, groupActions, spaceGroup, hasGroups, sidebarItems, sidebarSpaces, itemIndexOfSpace, groupDragBounds, dropIndexInBounds, parseCollapsedGroups, formatCollapsedGroups, hostProviders, parseDiscoveredHosts, addedName, addFailure, suggestedCommand, flatItems, listsFlat, parseBrowserProfiles, filterBrowserProfiles } from "../Spaces.mjs"

// A line of `space watch`, with a tab on each of two monitors.
const line = (spaces, more) => JSON.stringify({ version: 2, space: "0.1.0", focused: "eDP-1", monitors: [
  { name: "eDP-1", space: "s1", tab: "s1:2", refresh: 120, tiled: true, tabs: [
    { id: "s1:1", slot: 1, label: "server", named: true, status: "waiting", windows: 2, active: false },
    { id: "s1:2", slot: 2, label: "claude", named: false, status: null, windows: 1, apps: [{ class: "kitty", program: "nvim" }, 7, { class: "firefox" }], active: true },
  ] },
  { name: "DP-1", space: "s1", tab: "s1:11", refresh: 60, tiled: false, tabs: [
    { id: "s1:11", slot: 1, label: "", named: false, status: null, windows: 0, active: true },
  ] },
], spaces, ...more })
const rowsOf = (spaces) => parseState(line(spaces)).spaces

const json = JSON.stringify([
  { id: "home", label: "home", named: false, active: false, windows: 4, left_at: 1000 },
  { id: "s1", label: "ren", named: false, active: true, windows: 3, left_at: 3000 },
  { id: "s2", label: "renspace", named: false, active: false, windows: 0, left_at: 2000 },
  { id: "s3", label: "Tax 2026", named: true, active: false, windows: null, left_at: 0 },
])

test("parses a line of space watch", () => {
  const state = parseState(line(JSON.parse(json)))
  assert.equal(state.space, "0.1.0")
  assert.equal(state.focused, "eDP-1")
  assert.deepEqual(state.monitors[0].tabs[1], { id: "s1:2", slot: 2, label: "claude", named: false, status: "", windows: 1, apps: [{ class: "kitty", program: "nvim" }, { class: "firefox", program: "" }], active: true })
  assert.deepEqual(state.monitors.map((m) => [m.name, m.space, m.tab, m.refresh, m.tiled]), [["eDP-1", "s1", "s1:2", 120, true], ["DP-1", "s1", "s1:11", 60, false]])
  const rows = state.spaces
  assert.equal(rows.length, 4)
  assert.deepEqual(rows[0], { id: "home", label: "home", named: false, icon: "", browserProfile: "", browserProfileBrowser: "", folder: "", meta: {}, active: false, windows: 4, tabs: 0, leftAt: 1000, status: "", terminals: [] })
  assert.equal(rows[3].windows, -1, "no count without Hyprland")
  assert.equal(rows[3].named, true)
  assert.deepEqual(rowsOf([{ label: "x" }]), [], "rows without an id are dropped")
  assert.equal(rowsOf([{ id: "s9" }])[0].label, "s9", "no label: the id")
  assert.deepEqual(rowsOf([{ id: "s1", status: "waiting" }, { id: "s2", status: "asleep" }]).map((r) => r.status), ["waiting", ""], "an unknown status is idle")
})

test("says when space watch isn't one it can read", () => {
  assert.throws(() => parseState("space: error"), (e) => /unexpected/.test(e.message) && !isVersionError(e))
  assert.throws(() => parseState("{}"), (e) => /unexpected/.test(e.message) && !isVersionError(e))
  assert.throws(() => parseState("null"), (e) => /unexpected/.test(e.message) && !isVersionError(e))
  assert.throws(() => parseState(json), (e) => /older than the plugin/.test(e.message) && isVersionError(e))
  assert.throws(() => parseState(line([], { version: 1 })), (e) => /different versions/.test(e.message) && isVersionError(e))
})

test("tells when the plugin and space are on different versions", () => {
  assert.equal(parseManifestVersion('{"version":"0.2.0"}'), "0.2.0")
  assert.equal(parseManifestVersion("nope"), "")
  assert.equal(needsUpdate("0.2.0", "0.1.0"), true)
  assert.equal(needsUpdate("0.2.0", "0.2.0"), false)
  assert.equal(needsUpdate("0.2.0", ""), false)
  assert.equal(needsUpdate("", "0.1.0"), false)
})

test("finds monitors and their tabs", () => {
  const state = parseState(line([]))
  assert.equal(focusedMonitor(state).name, "eDP-1")
  assert.equal(monitorNamed(state, "DP-1").tab, "s1:11")
  assert.deepEqual(monitorNamed(state, "HDMI-1").tabs, [], "unknown yet: no tabs")
  assert.equal(focusedMonitor(EMPTY).space, "")
  assert.equal(findTab(state, "s1:1").tab.label, "server")
  assert.equal(findTab(state, "s1:11").monitor.name, "DP-1", "on whichever monitor it is")
  assert.equal(findTab(state, "s2:1"), null)
})

test("the cursor stays on the space it was moved to, else where it starts", () => {
  const rows = rowsOf(JSON.parse(json))
  assert.equal(cursorIndex(rows, "", ""), 2, "the one left last")
  assert.equal(cursorIndex(rows, "", "s3"), 3)
  assert.equal(cursorIndex(rows.slice().reverse(), "", "s3"), 0, "wherever it goes")
  assert.equal(cursorIndex(rows, "", "gone"), 2)
  assert.equal(cursorIndex(rows, "ren", ""), 0, "searching, on the best")
  assert.equal(cursorIndex([], "", "s1"), 0)
})

test("shows spaces where they were dropped until space watch agrees or can't", () => {
  const rows = rowsOf([{ id: "home" }, { id: "s1" }, { id: "s2" }])
  const ids = (list) => list.map((row) => row.id)
  const order = ["home", "s2", "s1"]
  assert.deepEqual(ids(ordered(rows, order)), order)
  assert.deepEqual(ids(ordered(rows, null)), ["home", "s1", "s2"])
  assert.equal(orderSettled(rows, order), false)
  // What else changed meanwhile shows, as only the order is laid over.
  const busy = rowsOf([{ id: "home" }, { id: "s1", active: true }, { id: "s2" }])
  assert.equal(ordered(busy, order)[2].active, true)
  assert.equal(orderSettled(rowsOf([{ id: "home" }, { id: "s2" }, { id: "s1" }]), order), true)
  // A space came or went: the order is of other spaces.
  const more = rowsOf([{ id: "home" }, { id: "s1" }, { id: "s2" }, { id: "s3" }])
  assert.deepEqual(ids(ordered(more, order)), ["home", "s1", "s2", "s3"])
  assert.equal(orderSettled(more, order), true)
  assert.equal(orderSettled(rowsOf([{ id: "home" }, { id: "s1" }, { id: "s9" }]), order), true)
})

test("scores prefix over word start over substring over letters in order", () => {
  assert.ok(score("ren", "ren") > score("ren", "renspace"))
  assert.ok(score("ren", "renspace") > score("tax", "my-taxes"))
  assert.ok(score("tax", "my-tax") > score("tax", "mytax"))
  assert.ok(score("tax", "mytax") > score("tx", "tax-2026"))
  assert.equal(score("rsp", "renspace") > 0, true)
  assert.equal(score("zz", "renspace"), -1)
  assert.equal(score("REN", "ren") > 0, true, "case-insensitive")
})

test("filters and ranks, keeping the list order with no query", () => {
  const rows = rowsOf(JSON.parse(json))
  const names = (query) => filterRows(rows, query).map((row) => row.label)
  assert.deepEqual(names(""), ["home", "ren", "renspace", "Tax 2026"])
  assert.deepEqual(names("  "), ["home", "ren", "renspace", "Tax 2026"])
  assert.deepEqual(names("ren"), ["ren", "renspace"])
  assert.deepEqual(names("spc"), ["renspace"])
  assert.deepEqual(names("2026"), ["Tax 2026"])
  assert.deepEqual(names("tax"), ["Tax 2026"], "ignoring case")
  assert.deepEqual(names("qq"), [])
})

// A window as `space window ls --json` prints it.
const upstream = (space, label, address, cls, title, tab, slot) => ({
  address, space, space_label: label, tab: tab || null, slot: slot || null, monitor: "eDP-1", class: cls, title, focused: false,
})
const listing = (windows) => JSON.stringify({ version: 2, windows })
const windowsFrom = (windows) => parseWindows(listing(windows))

const withWindows = () => rowsOf(["home", "s1", "s2", "s3"].map((id) => ({ id, label: { home: "home", s1: "ren", s2: "Mail", s3: "antigravity-fork" }[id] })))
const WINDOWS = windowsFrom([
  upstream("home", "home", "0x1", "obsidian", "Notes", "home:2", 2),
  upstream("s1", "ren", "0x2", "foot", "build log", "s1:1", 1),
  upstream("s1", "ren", "0x3", "antigravity", "Antigravity - plan", "s1:2", 2),
  upstream("s2", "Mail", "0x4", "firefox", "antigravity docs"),
  upstream("s3", "antigravity-fork", "0x5", "foot", "zsh", "s3:1", 1),
])

test("maps space window ls --json to the windows the search uses", () => {
  assert.deepEqual(WINDOWS[2], { address: "0x3", space: "s1", spaceLabel: "ren", tab: "s1:2", slot: 2, class: "antigravity", title: "Antigravity - plan" })
  assert.deepEqual(WINDOWS[3], { address: "0x4", space: "s2", spaceLabel: "Mail", tab: "", slot: 0, class: "firefox", title: "antigravity docs" }, "no tab: none, slot 0")
  const odd = parseWindows(listing([{ address: "0x2", space: "s1", tab: "s1:1", slot: 1, class: "foot", title: "x" }, { title: "no address" }, null, { address: "0x3" }, { address: "0x4", space: "s1" }]))
  assert.deepEqual(odd.map((w) => w.address), ["0x2", "0x4"], "what isn't a window is dropped")
  assert.equal(odd[0].spaceLabel, "s1", "no label: the id")
  assert.deepEqual(windowsOf(WINDOWS, "s1").map((w) => w.address), ["0x2", "0x3"])
  assert.deepEqual(windowsOf(null, "s1"), [])
  assert.throws(() => parseWindows("nope"))
  assert.throws(() => parseWindows("[]"))
  assert.throws(() => parseWindows(""))
  assert.deepEqual(parseWindows(listing([])), [])
})

test("a window search lists the windows whose title or app matches, not spaces", () => {
  const rows = withWindows()
  const shown = (query) => windowRows(rows, WINDOWS, query).map((item) => item.title)
  // By title, case-insensitively, and by app.
  assert.deepEqual(shown("build"), ["build log"])
  assert.deepEqual(shown("OBSIDIAN"), ["Notes"])
  assert.deepEqual(shown("foot"), ["build log", "zsh"])
  assert.deepEqual(shown("qq"), [])
  // A space's own name is no match: its windows have to say it.
  assert.deepEqual(shown("ren"), [])
  assert.deepEqual(shown("fork"), [])
  assert.ok(windowRows(rows, WINDOWS, "antigravity").every((item) => item.window === true))
})

test("a window search with nothing typed lists every window, in the spaces' order", () => {
  const rows = withWindows()
  const all = ["Notes", "build log", "Antigravity - plan", "antigravity docs", "zsh"]
  assert.deepEqual(windowRows(rows, WINDOWS, "").map((item) => item.title), all)
  assert.deepEqual(windowRows(rows, WINDOWS, "  ").map((item) => item.title), all)
  assert.deepEqual(windowRows([], [], "x"), [])
})

test("windows are ordered by their own score, then by their space and their place in it", () => {
  const rows = withWindows()
  // An app that starts with the query beats a title that has it later; the
  // two that score the same stay in the spaces' order.
  assert.deepEqual(windowRows(rows, WINDOWS, "antigravity").map((item) => item.address), ["0x3", "0x4"])
  const two = rowsOf([{ id: "s1", label: "x" }, { id: "s2", label: "y" }])
  const twoWindows = windowsFrom([
    upstream("s1", "x", "0xa", "foot", "a build log"),
    upstream("s1", "x", "0xb", "foot", "build"),
    upstream("s1", "x", "0xc", "foot", "my build"),
    upstream("s2", "y", "0xd", "foot", "build"),
  ])
  // A prefix first (the shorter first: the better match), then the earlier
  // substring; of two alike the earlier space's.
  assert.deepEqual(windowRows(two, twoWindows, "build").map((item) => item.address), ["0xb", "0xd", "0xa", "0xc"])
  // The window that matches better beats a window of an earlier space.
  const laterWindows = windowsFrom([upstream("s1", "x", "0x1", "foot", "my build"), upstream("s2", "y", "0x2", "foot", "build")])
  assert.deepEqual(windowRows(two, laterWindows, "build").map((item) => item.address), ["0x2", "0x1"])
})

test("a window is an item by its address, so a new title keeps the cursor on it", () => {
  const rows = withWindows()
  const before = windowRows(rows, WINDOWS, "antigravity")
  const retitled = WINDOWS.map((c) => c.address === "0x3" ? { ...c, title: "Antigravity - review" } : c)
  const after = windowRows(rows, retitled, "antigravity")
  const item = (items) => items.find((i) => i.address === "0x3")
  assert.equal(item(before).id, "window:0x3")
  assert.equal(item(after).id, "window:0x3")
  assert.equal(item(after).title, "Antigravity - review")
  assert.deepEqual(item(after), { ...item(before), title: "Antigravity - review", label: "Antigravity - review" })
  const picked = item(before).id
  assert.equal(cursorIndex(after, "antigravity", picked), after.findIndex((i) => i.address === "0x3"))
  // The picked window goes when it stops matching: the cursor starts over.
  assert.equal(cursorIndex(after.filter((i) => i.id !== picked), "antigravity", picked), 0)
  // With nothing typed it starts on the first window, none having been left.
  assert.equal(cursorIndex(windowRows(rows, WINDOWS, ""), "", ""), 0)
})

test("a window carries what the list shows, and where to focus it", () => {
  const item = windowRows(withWindows(), WINDOWS, "plan")[0]
  assert.deepEqual(item, {
    id: "window:0x3", window: true, space: "s1", spaceLabel: "ren", address: "0x3", tab: "s1:2", slot: 2,
    title: "Antigravity - plan", app: "antigravity", label: "Antigravity - plan", icon: "", active: false, leftAt: 0, status: "",
  })
  // Without a title, its app is what it is called; without a tab, it has none.
  const bare = windowRows(rowsOf([{ id: "home", label: "home" }]), windowsFrom([upstream("home", "home", "0x9", "chat", "")]), "chat")[0]
  assert.equal(bare.label, "chat")
  assert.equal(bare.tab, "")
  assert.equal(bare.slot, 0)
  assert.equal(bare.spaceLabel, "home")
})

test("the list only changes when what it shows does", () => {
  const rows = withWindows()
  const retitled = WINDOWS.map((c) => ({ ...c, title: c.title + "!" }))
  assert.equal(sameRows(filterRows(rows, ""), filterRows(rows, "")), true, "a space search doesn't list windows")
  assert.equal(sameRows(windowRows(rows, WINDOWS, "antigravity"), windowRows(rows, retitled, "antigravity")), false)
  assert.equal(sameRows(filterRows(rows, ""), filterRows(rows.map((r) => ({ ...r, label: r.label + "2" })), "")), false)
})

test("a combined search puts spaces whose name matches above those matched only by a window", () => {
  const rows = withWindows()
  // s3's name matches; s1 and s2 only have windows that do. The window of s1
  // is an app match (a prefix), better than s2's title, but the name wins.
  const shown = searchRows(rows, WINDOWS, "antigravity")
  assert.deepEqual(shown.map((item) => item.id), ["s3", "s1", "window:0x3", "s2", "window:0x4"])
  assert.equal(shown[0].window, undefined, "a space is a row of its own")
  assert.equal(shown[2].window, true)
  assert.equal(shown[2].space, "s1")
  // A weak name match (letters in order) still beats a perfect window match.
  const weak = rowsOf([{ id: "a", label: "x" }, { id: "b", label: "bxuxild" }])
  assert.deepEqual(searchRows(weak, windowsFrom([upstream("a", "x", "0x1", "foot", "build")]), "build").map((item) => item.id), ["b", "a", "window:0x1"])
  // A space whose name matches also lists its matching windows, best first.
  const both = rowsOf([{ id: "s1", label: "build" }])
  const bothWindows = windowsFrom([
    upstream("s1", "build", "0x1", "foot", "my build"),
    upstream("s1", "build", "0x2", "foot", "build log"),
    upstream("s1", "build", "0x3", "foot", "zsh"),
  ])
  assert.deepEqual(searchRows(both, bothWindows, "build").map((item) => item.id), ["s1", "window:0x2", "window:0x1"])
  // Windows carry the same fields as in a window search.
  assert.deepEqual(searchRows(rows, WINDOWS, "plan")[1], windowRows(rows, WINDOWS, "plan")[0])
  // Nothing matches, nothing is listed; no query is the plain rows.
  assert.deepEqual(searchRows(rows, WINDOWS, "zzzz"), [])
  assert.deepEqual(searchRows(rows, WINDOWS, "  ").map((r) => r.id), filterRows(rows, "").map((r) => r.id))
  assert.ok(searchRows(rows, WINDOWS, "").every((r) => r.window === undefined))
  // The cursor starts on the best: the space you named.
  assert.equal(cursorIndex(shown, "antigravity", ""), 0)
})

test("the setting only changes what a space search lists", () => {
  const rows = withWindows()
  // Off, the sidebar lists filterRows: names only, no windows.
  assert.deepEqual(filterRows(rows, "plan").map((r) => r.id), [])
  assert.deepEqual(searchRows(rows, WINDOWS, "plan").map((r) => r.id), ["s1", "window:0x3"])
  // Windows are the same items as the window search's, so Enter focuses them.
  assert.equal(searchRows(rows, WINDOWS, "plan")[1].address, "0x3")
  // Turning it on or off changes the list; a retitled window only matters on.
  assert.equal(sameRows(filterRows(rows, "ren"), searchRows(rows, WINDOWS, "ren")), true, "a name with no window match lists alike")
  assert.equal(sameRows(filterRows(rows, "antigravity"), searchRows(rows, WINDOWS, "antigravity")), false)
  const retitled = WINDOWS.map((c) => ({ ...c, title: c.title + "!" }))
  assert.equal(sameRows(searchRows(rows, WINDOWS, "antigravity"), searchRows(rows, retitled, "antigravity")), false)
  assert.equal(sameRows(filterRows(rows, "antigravity"), filterRows(rows, "antigravity")), true)
})

test("reads a switch from space-settings get", () => {
  assert.equal(parseFlag("true\n"), true)
  assert.equal(parseFlag("false\n"), false)
  assert.equal(parseFlag(""), false)
  assert.equal(parseFlag(undefined), false)
  assert.equal(parseFlag("yes"), false)
})

test("the combined search exists only while a search of the spaces is open", () => {
  assert.equal(combinesSearch(true, false, true), true)
  assert.equal(combinesSearch(false, false, true), false, "no search open: plain rails")
  assert.equal(combinesSearch(true, true, true), false, "a window search is its own")
  assert.equal(combinesSearch(true, false, false), false, "setting off")
  assert.equal(combinesSearch(true, false, undefined), false)
  const item = windowRows(withWindows(), WINDOWS, "plan")[0]
  assert.equal(windowDetail(item, true), "antigravity · ren · tab 2")
  assert.equal(windowDetail(item, false), "antigravity · tab 2", "the space is just above it")
})

test("starts on the space left most recently", () => {
  const rows = rowsOf(JSON.parse(json))
  assert.equal(rows[initialIndex(rows)].label, "renspace", "ren is active, so not it")
  const fresh = rows.map((row) => ({ ...row, leftAt: 0 }))
  assert.equal(fresh[initialIndex(fresh)].label, "ren", "nothing left yet: the active one")
  assert.equal(initialIndex([]), 0)
})

test("reads the statuses' colours from the theme", () => {
  assert.deepEqual(statusColors('red = "#F7768E"\ngreen = "#9ece6a"\nyellow = "#e0af68"\n'), { waiting: "#f7768e", done: "#9ece6a", working: "#e0af68" })
  assert.deepEqual(statusColors(""), { waiting: "", done: "", working: "" })
})

test("reads Hyprland's window motion", () => {
  const curves = [{ name: "easeOutQuint", X0: 0.23, Y0: 1, X1: 0.32, Y1: 1 }]
  const animations = (overrides) => JSON.stringify([
    [
      { name: "global", overridden: true, bezier: "default", enabled: true, speed: 10 },
      { name: "windows", overridden: true, bezier: "easeOutQuint", enabled: true, speed: 3.79 },
      { name: "windowsMove", overridden: false, bezier: "", enabled: true, speed: 0 },
      ...overrides,
    ],
    curves,
  ])
  assert.deepEqual(windowMotion(animations([])), { duration: 379, bezier: [0.23, 1, 0.32, 1] })

  const moveOverride = animations([{ name: "windowsMove", overridden: true, bezier: "default", enabled: true, speed: 2 }])
  // A later entry wins in the Map, as Hyprland lists each leaf once.
  assert.deepEqual(windowMotion(moveOverride), { duration: 200, bezier: [0, 0.75, 0.15, 1] })

  const off = JSON.stringify([[{ name: "global", overridden: true, bezier: "default", enabled: false, speed: 10 }], []])
  assert.equal(windowMotion(off).duration, 0)
  assert.equal(windowMotion("hyprctl: error"), null)
})

test("reads the left of Hyprland's outer gaps", () => {
  assert.equal(gapLeft('{"option": "general:gaps_out", "css": "10 20 30 40", "set": true}'), 40)
  assert.equal(gapLeft('{"option": "general:gaps_out", "css": "0 0 0 0", "set": true}'), 0)
  assert.equal(gapLeft('{"option": "general:gaps_out", "custom": "5 6 7 8"}'), 8)
  assert.equal(gapLeft('{"css": "10 20"}'), 20, "two values: vertical, then horizontal")
  assert.equal(gapLeft('{"css": "12"}'), 12)
  assert.equal(gapLeft('{"int": 7}'), 7)
  assert.equal(gapLeft('{"css": "a b c d"}'), null)
  assert.equal(gapLeft("hyprctl: no such option"), null)
})

test("marks a space with two letters, as T3 Code marks a project", () => {
  assert.equal(monogram("rencal"), "RL")
  assert.equal(monogram("caldir"), "CR")
  assert.equal(monogram("Tax 2026"), "T2")
  assert.equal(monogram("omarchy-caldir-widget"), "OW")
  assert.equal(monogram("v2ray"), "V2")
  assert.equal(monogram("my notes"), "MN")
  assert.equal(monogram("x"), "X")
  assert.equal(monogram("ångström"), "ÅM")
  assert.equal(monogram("~"), "?")
  assert.equal(monogram(""), "?")
})

test("colours a badge by its space's name", () => {
  const palette = ["#111111", "#222222", "#333333"]
  assert.equal(badgeColor("rencal", palette), badgeColor("rencal", palette), "the same each time")
  assert.equal(badgeColor("Rencal", palette), badgeColor("rencal", palette), "whatever its case")
  assert.ok(palette.includes(badgeColor("caldir", palette)))
  assert.equal(badgeColor("caldir", []), "")
})

test("takes badge colours from the theme", () => {
  const toml = [
    'mode = "dark"',
    'accent = "#faa968"',
    'red = "#F85525"',
    'yellow = "#e97b3c"',
    'orange = "#faa968"',
    'green = "#028391"',
    'blue = "#3f8f8a"',
    'magenta = "#3f8f8a"',
    'bright_red = "#ff0000"',
  ].join("\n")
  assert.deepEqual(themePalette(toml), ["#f85525", "#faa968", "#e97b3c", "#028391", "#3f8f8a"])
  assert.deepEqual(themePalette('red = "#ff0000"'), DEFAULT_PALETTE, "too few of its own")
  assert.deepEqual(themePalette(""), DEFAULT_PALETTE)
})

test("shares the bar's room between tabs, short ones whole", () => {
  assert.equal(fairCap([50, 60], 200), Infinity, "they fit")
  assert.equal(fairCap([40, 100, 100], 200), 80, "the short one keeps its width")
  assert.equal(fairCap([100, 100], 100), 50)
  assert.equal(fairCap([], 10), Infinity)
})

test("eases along a cubic Bézier as Hyprland does", () => {
  const linear = [0, 0, 1, 1]
  assert.ok(Math.abs(ease(linear, 0.25) - 0.25) < 1e-9)
  assert.equal(ease(linear, -1), 0)
  assert.equal(ease(linear, 2), 1)
  // easeOutQuint, as Omarchy sets it: most of the way there early on.
  const quint = [0.23, 1, 0.32, 1]
  assert.ok(Math.abs(ease(quint, 0.5) - 0.9660) < 1e-3, String(ease(quint, 0.5)))
  // CSS's ease at its midpoint.
  assert.ok(Math.abs(ease([0.25, 0.1, 0.25, 1], 0.5) - 0.8024) < 1e-3, String(ease([0.25, 0.1, 0.25, 1], 0.5)))
  let last = 0
  for (let x = 0; x <= 1; x += 0.01) {
    const y = ease(quint, x)
    assert.ok(y >= last - 1e-9, "never goes back")
    last = y
  }
})

test("sets the background back more on a dark bar than a light one", () => {
  assert.equal(recessAlpha(0.03, 0.08, 0.15), 0.3)
  assert.equal(recessAlpha(0.95, 0.93, 0.9), 0.07)
})

test("reads the bar's background look", () => {
  assert.equal(barLook({ background: "glassy" }), "glassy")
  assert.equal(barLook({ background: "none" }), "none")
  assert.equal(barLook({ transparent: true }), "none", "the older on/off form")
  assert.equal(barLook({ background: "opaque", transparent: true }), "opaque")
  assert.equal(barLook({ background: "neon" }), "opaque")
  assert.equal(barLook(null), "opaque")
})

test("reads whether the sidebar's header is on the bar", () => {
  const id = "com.t4t5.spaces"
  assert.equal(headerOnBar({ layout: { left: [{ id }] } }, id), true)
  assert.equal(headerOnBar({ layout: { left: [id] } }, id), true)
  assert.equal(headerOnBar({ layout: { left: [{ id }, { id: "omarchy.menu" }] } }, id), true)
  assert.equal(headerOnBar({ position: "bottom", layout: { left: [{ id }] } }, id), true)
  assert.equal(headerOnBar({ layout: { left: [{ id: "omarchy.menu" }, { id }] } }, id), false, "the menu has the corner")
  assert.equal(headerOnBar({ position: "left", layout: { left: [{ id }] } }, id), false, "a vertical bar")
  assert.equal(headerOnBar({ position: "right", layout: { left: [{ id }] } }, id), false, "a vertical bar")
  assert.equal(headerOnBar({ layout: { right: [{ id }] } }, id), false, "only the left section lines up")
  assert.equal(headerOnBar({ layout: { left: [null, { id }] } }, id), false)
  assert.equal(headerOnBar({ layout: { left: [] } }, id), false)
  assert.equal(headerOnBar(null, id), false)
})

test("reads a bar widget entry", () => {
  assert.deepEqual(parseBarEntry("io.github.someone.tabs"), { id: "io.github.someone.tabs", settings: {} })
  assert.deepEqual(parseBarEntry({ id: "io.github.someone.tabs", compact: true }), { id: "io.github.someone.tabs", settings: { compact: true } })
  assert.equal(parseBarEntry(""), null)
  assert.equal(parseBarEntry({}), null)
  assert.deepEqual(parseBarEntry({ source: "~/Tabs.qml" }), { id: "", settings: { source: "~/Tabs.qml" } }, "source alone names a custom module")
  assert.deepEqual(parseBarEntry({ type: "qml" }), { id: "", settings: { type: "qml" } }, "type alone names an incomplete module entry")
  assert.equal(parseBarEntry(["io.github.someone.tabs"]), null)
})

test("reads the tabs slot from its two keys", () => {
  const own = { shown: true, settings: {}, tabWidgets: [], widget: null, misplaced: false }
  assert.deepEqual(tabsSlot(null), own)
  assert.deepEqual(tabsSlot({}), own)
  assert.deepEqual(tabsSlot({ tabs: null }), own, "null is unset")
  assert.deepEqual(tabsSlot({ tabs: false }), { ...own, shown: false })
  assert.deepEqual(tabsSlot({ tabs: false, tabsWidget: "io.github.someone.tabs" }),
    { ...own, shown: false, widget: { id: "io.github.someone.tabs", settings: {} } }, "tabsWidget wins over tabs: false")
  assert.deepEqual(tabsSlot({ tabs: { numerals: ["一"], labels: false } }), { ...own, settings: { numerals: ["一"], labels: false } })
  assert.deepEqual(
    tabsSlot({ tabs: { widgets: [{ id: "tab-icons", type: "qml", max: 3 }, "io.github.someone.badge", { source: "~/Icons.qml" }, "com.t4t5.spaces", { nothing: true }] } }, "com.t4t5.spaces").tabWidgets,
    [
      { id: "tab-icons", settings: { type: "qml", max: 3 } },
      { id: "io.github.someone.badge", settings: {} },
      { id: "", settings: { source: "~/Icons.qml" } },
    ]
  )
  assert.deepEqual(tabsSlot({ tabs: { widgets: "tab-icons" } }).tabWidgets, [], "widgets is a list")
  assert.deepEqual(tabsSlot({ tabsWidget: "io.github.someone.tabs" }), { ...own, widget: { id: "io.github.someone.tabs", settings: {} } })
  assert.deepEqual(tabsSlot({ tabsWidget: { source: "~/Tabs.qml", compact: true } }),
    { ...own, widget: { id: "", settings: { source: "~/Tabs.qml", compact: true } } })
  assert.deepEqual(tabsSlot({ tabs: { numerals: false }, tabsWidget: "x" }),
    { ...own, settings: { numerals: false }, widget: { id: "x", settings: {} } }, "each key keeps to its own")

  assert.equal(tabsSlot({ tabs: "io.github.someone.tabs" }).misplaced, true, "a widget id in tabs")
  assert.equal(tabsSlot({ tabs: { id: "io.github.someone.tabs" } }).misplaced, true)
  assert.equal(tabsSlot({ tabs: { source: "~/Tabs.qml" } }).misplaced, true)
  assert.deepEqual(tabsSlot({ tabs: { id: "x", labels: false } }).widget, null, "never read as a widget")
})

test("finds a custom QML module as the bar does", () => {
  assert.equal(expandPath("~/bar/Tabs.qml", "/home/u"), "/home/u/bar/Tabs.qml")
  assert.equal(expandPath("$HOME/bar/Tabs.qml", "/home/u/"), "/home/u/bar/Tabs.qml")
  assert.equal(expandPath("/abs/Tabs.qml", "/home/u"), "/abs/Tabs.qml")
  const url = (entry) => customModuleUrl(parseBarEntry(entry), "/home/u")
  assert.equal(url({ id: "kanji", source: "~/bar/Kanji.qml" }), "file:///home/u/bar/Kanji.qml")
  assert.equal(url({ source: "~/bar/Kanji.qml" }), "file:///home/u/bar/Kanji.qml")
  assert.equal(url({ id: "kanji", type: "qml" }), "file:///home/u/.config/omarchy/bar/modules/kanji.qml")
  assert.equal(url({ type: "qml" }), "", "qml without id or source")
  assert.equal(url({ id: "../evil", type: "qml" }), "")
  assert.equal(url({ id: "kanji", source: "relative.qml" }), "", "a path from nowhere")
  assert.equal(url({ id: "kanji", type: "command", source: "~/x.qml" }), "")
  assert.equal(url("io.github.someone.tabs"), "", "a registered widget")
})

test("numbers tabs with custom numerals", () => {
  const kanji = ["一", "二", "三", "四", "五"]
  assert.equal(numeralFor(2), "2")
  assert.equal(numeralFor(2, kanji), "二")
  assert.equal(numeralFor(6, kanji), "6", "past the list")
  assert.equal(numeralFor(1, false), "", "no numerals")
  assert.equal(numeralFor(0, kanji), "")
})

test("hands widgets in a slot a space and tabs of their own", () => {
  const rawTerm = { address: "0x1a", tab: "s1:2", folder: "/home/u/tax", program: "claude", label: "claude", title: "✳ Fix tax", status: "waiting", status_changed_at: 5000 }
  const term = { address: "0x1a", tab: "s1:2", folder: "/home/u/tax", program: "claude", label: "claude", title: "✳ Fix tax", status: "waiting", statusChangedAt: 5000 }
  const state = parseState(line([
    { id: "s1", label: "Tax 2026", named: true, icon: "🚀", folder: "/home/u/tax", meta: { git: { branch: "main" } }, status: "waiting", windows: 3, active: true, left_at: 1000, terminals: [rawTerm] },
    { id: "s2", status: "bogus" },
  ]))
  assert.deepEqual(publicSpace(state, "s1"), { id: "s1", label: "Tax 2026", named: true, icon: "🚀", folder: "/home/u/tax", meta: { git: { branch: "main" } }, status: "waiting", terminals: [term] })
  assert.deepEqual(publicSpace(state, "s2"), { id: "s2", label: "s2", named: false, icon: "", folder: "", meta: {}, status: "", terminals: [] })
  assert.deepEqual(publicSpace(EMPTY, "s9"), { id: "s9", label: "s9", named: false, icon: "", folder: "", meta: {}, status: "", terminals: [] }, "before it's in spaces")
  assert.deepEqual(publicSpace(EMPTY, ""), { id: "", label: "", named: false, icon: "", folder: "", meta: {}, status: "", terminals: [] }, "before space watch")
  assert.deepEqual(publicSpaceRow(state.spaces[0]), { id: "s1", label: "Tax 2026", named: true, icon: "🚀", folder: "/home/u/tax", meta: { git: { branch: "main" } }, status: "waiting", active: true, windows: 3, leftAt: 1000, terminals: [term] })
  assert.deepEqual(publicTerminal({ address: "0x1a", status: "bogus" }), { address: "0x1a", tab: "", folder: "", program: "", label: "", title: "", status: "", statusChangedAt: 0 })

  const tab = publicTab({ id: "s1:2", slot: 2, label: "claude", named: false, status: "working", windows: 1, apps: [{ class: "kitty" }], active: true, pid: 99 })
  assert.deepEqual(tab, { id: "s1:2", slot: 2, label: "claude", named: false, status: "working", apps: [{ class: "kitty", program: "" }], active: true })
  assert.deepEqual(publicTab({ id: "s1:1", status: "bogus" }), { id: "s1:1", slot: 0, label: "", named: false, status: "", apps: [], active: false })
  // QML Repeater passes arrays as Qt sequence objects where Array.isArray is false.
  const qtApps = { 0: { class: "kitty", program: "nvim" }, 1: { class: "firefox" }, length: 2 }
  assert.deepEqual(publicTab({ id: "s1:3", apps: qtApps }).apps, [
    { class: "kitty", program: "nvim" },
    { class: "firefox", program: "" },
  ])
  assert.equal(sumWidths([16, 0, 20, 12], 4), 56)
  assert.equal(sumWidths([0, 0], 4), 0)
})

test("reads the sidebar's settings, blocks and space widgets from barConfig", () => {
  const barConfig = {
    layout: {
      left: [{ id: "com.t4t5.spaces", sidebar: { width: 260, widgets: ["spaces", { id: "my-agents", type: "qml", maxHeight: 200 }, "search", "com.t4t5.spaces"], space: { widgets: [
        { id: "space-git", type: "qml" },
        "io.github.someone.pr",
        { source: "~/Widget.qml", compact: true },
        "com.t4t5.spaces",
        { nothing: true },
      ] } } }],
    },
  }
  const settings = pluginSettings(barConfig, "com.t4t5.spaces")
  assert.deepEqual(sidebarSlot(settings, "com.t4t5.spaces"), {
    width: 260,
    blocks: [
      { id: "spaces", settings: {} },
      { id: "my-agents", settings: { type: "qml", maxHeight: 200 } },
      { id: "search", settings: {} },
    ],
    spaceWidgets: [
      { id: "space-git", settings: { type: "qml" } },
      { id: "io.github.someone.pr", settings: {} },
      { id: "", settings: { source: "~/Widget.qml", compact: true } },
    ],
    tooltips: true,
    misplaced: false,
  })
  assert.deepEqual(sidebarSlot(pluginSettings({ layout: { left: ["com.t4t5.spaces"] } }, "com.t4t5.spaces"), "com.t4t5.spaces"),
    { width: 0, blocks: [{ id: "header", settings: {} }, { id: "spaces", settings: {} }, { id: "search", settings: {} }], spaceWidgets: [], tooltips: true, misplaced: false })
  assert.deepEqual(sidebarSlot({ sidebar: { space: { widgets: "space-git" } } }).spaceWidgets, [], "widgets is a list")
  assert.deepEqual(sidebarSlot({ sidebar: { widgets: [] } }).blocks, [], "explicit empty block list")
  assert.equal(sidebarSlot({ sidebar: "io.github.someone.sidebar" }).misplaced, true)
  assert.equal(sidebarSlot({ sidebar: { source: "~/Sidebar.qml" } }).misplaced, true)
  assert.equal(sidebarSlot({ sidebar: { width: -10 } }).width, 0)
  assert.equal(sidebarSlot({ sidebar: { tooltips: false } }).tooltips, false)
  assert.equal(sidebarSlot({ sidebar: { tooltips: "no" } }).tooltips, true, "only false turns them off")

  assert.equal(isBuiltinSidebarBlock({ id: "search", settings: {} }), true)
  assert.equal(isBuiltinSidebarBlock({ id: "search", settings: { type: "qml" } }), false, "a module of yours by the same id")
  assert.equal(isBuiltinSidebarBlock({ id: "search", settings: { source: "~/Search.qml" } }), false)
  assert.equal(isBuiltinSidebarBlock({ id: "my-nav", settings: {} }), false)
})

test("lays out vertical sidebar blocks with fixed, intrinsic, hidden and weighted sizes", () => {
  // The spaces (weight 1), a widget (intrinsic 120) and the search (fixed 36), in 500, 8 apart
  assert.deepEqual(
    sidebarBlockHeights([
      { shown: true, weight: 1, natural: 0, height: 0 },
      { shown: true, weight: 0, natural: 120, height: 0 },
      { shown: true, weight: 0, natural: 0, height: 36 },
    ], 500, 8),
    [328, 120, 36],
  )
  // A hidden widget takes no height and no gap
  assert.deepEqual(
    sidebarBlockHeights([
      { shown: true, weight: 1, natural: 0, height: 0 },
      { shown: false, weight: 0, natural: 120, height: 0 },
      { shown: true, weight: 0, natural: 0, height: 36 },
    ], 500, 8),
    [456, 0, 36],
  )
  // Fractional maxHeight caps a tall intrinsic block
  assert.deepEqual(
    sidebarBlockHeights([
      { shown: true, weight: 1, natural: 0, height: 0 },
      { shown: true, weight: 0, natural: 400, height: 0, maxHeight: 0.4 },
      { shown: true, weight: 0, natural: 0, height: 40 },
    ], 516, 8),
    [260, 200, 40],
  )
  // Two weighted blocks share remaining room proportionally
  assert.deepEqual(
    sidebarBlockHeights([
      { shown: true, weight: 2, natural: 0, height: 0 },
      { shown: true, weight: 1, natural: 0, height: 0 },
    ], 308, 8),
    [200, 100],
  )
})

test("shares a line between a space's widgets", () => {
  assert.deepEqual(widgetWidths([40, 30], 200, 6), [40, 30], "room for both")
  assert.deepEqual(widgetWidths([150, 30], 106, 6), [70, 30], "the wide one gives way")
  assert.deepEqual(widgetWidths([150, 0, 150], 106, 6), [50, 0, 50], "no gap for one that's hidden")
  assert.deepEqual(widgetWidths([], 100, 6), [])
})

test("offers rename, an icon and close, saying why close doesn't apply", () => {
  const rows = rowsOf(JSON.parse(json))
  const actions = (row) => rowActions(row).map((a) => [a.id, a.enabled, a.hint])
  const close = (row) => actions(row).find((a) => a[0] === "close")
  assert.deepEqual(rowActions(rows[0]), [], "home has none")
  assert.deepEqual(actions(rows[1]), [["rename", true, ""], ["icon", true, ""], ["browser-profile", true, ""], ["close", true, "3 windows"]])
  assert.deepEqual(close(rows[2]), ["close", true, "No windows"], "an empty space stays until closed")
  assert.equal(close({ id: "s4", windows: 1 })[2], "1 window")
  assert.equal(close(rows[3])[1], false, "no count without Hyprland")
  assert.deepEqual(rowActions(rows[1]).map((a) => a.separatorBefore), [false, false, false, true])
})

test("renames a space or a tab with its own command", () => {
  assert.deepEqual(renameCommand("s1", "work: 2"), ["space", "rename", "s1", "work: 2"])
  assert.deepEqual(renameCommand("s1:2", ""), ["space", "tab", "rename", "s1:2", ""])
})

test("offers to rename, move or close a tab", () => {
  const tab = (slot, windows, active) => ({ id: "s1:" + slot, slot, label: "", windows, active })
  const closes = (space, tabs) => tabActions(tabs[0], { space, tabs }).map((a) => [a.id, a.enabled]).at(-1)
  const moves = (tab, elsewhere) => tabActions(tab, { space: "s1", tabs: [] }, elsewhere).find((a) => a.id === "move-tab").enabled
  assert.deepEqual(tabActions(tab(2, 1, true), { space: "s1", tabs: [] }).map((a) => a.id), ["rename-tab", "move-tab", "close-tab"])
  assert.equal(moves(tab(1, 1, true), true), true)
  assert.equal(moves(tab(1, 0, true), true), false, "nothing to move")
  assert.equal(moves(tab(1, 1, true), false), false, "nowhere to move it")
  assert.deepEqual(closes("home", [tab(1, 2, true)]), ["close-tab", true], "its windows")
  assert.deepEqual(closes("home", [tab(1, 0, true), tab(2, 1, false)]), ["close-tab", true], "another to go to")
  assert.deepEqual(closes("home", [tab(1, 0, true)]), ["close-tab", false], "nowhere to go")
  assert.deepEqual(closes("s1", [tab(1, 0, true)]), ["close-tab", false], "nor does a space end")
  assert.deepEqual(closes("s1", [tab(1, 0, true), tab(2, 1, false)]), ["close-tab", true], "another to go to")
  assert.deepEqual(closes("s1", [tab(1, 0, false)]), ["close-tab", false], "empty, shown on another monitor")
  assert.deepEqual(tabActions(null, { space: "s1", tabs: [] }), [], "the tab has gone")
})

test("warns before closing a tab with windows", () => {
  assert.equal(closeTabWarning({ slot: 2, label: "server", windows: 3 }), "Close tab 2 (server)? Its 3 windows close too.")
  assert.equal(closeTabWarning({ slot: 1, label: "", windows: 1 }), "Close tab 1? Its window closes too.")
  assert.equal(closeTabWarning({ slot: 1, label: "", windows: 0 }), "")
  assert.equal(closeTabWarning(null), "")
})

test("steps through the enabled actions", () => {
  const actions = [{ enabled: true }, { enabled: true }, { enabled: false }]
  assert.equal(stepAction(actions, -1, 1), 0, "down from nothing: the first")
  assert.equal(stepAction(actions, -1, -1), 1, "up from nothing: the last enabled")
  assert.equal(stepAction(actions, 1, 1), 0, "skips the disabled one and wraps")
  assert.equal(stepAction(actions, 0, -1), 1)
  assert.equal(stepAction([{ enabled: false }], -1, 1), -1)
  assert.equal(stepAction([], -1, 1), -1)
})

test("takes any name up to 64 characters", () => {
  assert.equal(nameInput("Japan", "ese"), "Japanese")
  assert.equal(nameInput("", "Tax 2026"), "Tax 2026")
  assert.equal(nameInput("日本", "語"), "日本語")
  assert.equal(nameInput("x".repeat(64), "y"), "x".repeat(64))
})

test("tells glyphs from emojis and image files", () => {
  assert.equal(isGlyph("\u{f0415}"), true)
  assert.equal(isGlyph("\ue7a8"), true)
  assert.equal(isGlyph("🚀"), false)
  assert.equal(isGlyph("👩‍💻"), false)
  assert.equal(isGlyph("/home/u/logo.png"), false)
  assert.equal(isGlyph(""), false)

  assert.equal(isImageIcon("/home/u/logo.png"), true)
  assert.equal(isImageIcon("🚀"), false)
  assert.equal(isImageIcon(""), false)

  assert.equal(fileUrl("/home/u/My Logo #1.png"), "file:///home/u/My%20Logo%20%231.png")
  assert.equal(fileUrl("relative.png"), "")
  assert.equal(fileUrl(""), "")
})

test("reads glyphs and emojis", () => {
  assert.deepEqual(parseGlyphs('[["\u{f0415}","Plus md"],["",""],"x"]'), [{ icon: "\u{f0415}", keywords: "plus md", glyph: true }])
  assert.deepEqual(parseEmojis('[{"e":"🚀","k":"rocket space"},{"k":"none"}]'), [{ icon: "🚀", keywords: "rocket space", glyph: false }])
  assert.deepEqual(parseGlyphs("nope"), [])
  assert.deepEqual(parseEmojis(""), [])
})

test("filters icons by every word, whole words first", () => {
  const icons = [
    { icon: "a", keywords: "homeassistant md" },
    { icon: "b", keywords: "home md" },
    { icon: "c", keywords: "smart home outline md" },
    { icon: "d", keywords: "folder md" },
  ]
  assert.deepEqual(filterIcons(icons, "").map((i) => i.icon), ["a", "b", "c", "d"])
  assert.deepEqual(filterIcons(icons, "home").map((i) => i.icon), ["b", "c", "a"])
  assert.deepEqual(filterIcons(icons, "md").map((i) => i.icon), ["a", "b", "d", "c"], "fewer keywords first")
  assert.deepEqual(filterIcons(icons, "Home  OUT").map((i) => i.icon), ["c"])
  assert.deepEqual(filterIcons(icons, "older").map((i) => i.icon), ["d"])
  assert.deepEqual(filterIcons(icons, "nothing"), [])
})

test("searches emojis and glyphs together, the closest name first", () => {
  const emojis = [{ icon: "🔥", keywords: "fire burn" }, { icon: "🚒", keywords: "fire_engine fire engine" }]
  const glyphs = [{ icon: "g1", keywords: "fire alert md" }, { icon: "g2", keywords: "fire md" }]
  assert.deepEqual(filterIcons(emojis.concat(glyphs), "fire").map((i) => i.icon), ["🔥", "g2", "🚒", "g1"])
})

test("moves through a grid", () => {
  assert.equal(gridMove(-1, 10, 4, 1, 0), 0)
  assert.equal(gridMove(3, 10, 4, 1, 0), 4, "across wraps to the next row")
  assert.equal(gridMove(9, 10, 4, 1, 0), 0)
  assert.equal(gridMove(0, 10, 4, -1, 0), 9)
  assert.equal(gridMove(1, 10, 4, 0, 1), 5)
  assert.equal(gridMove(7, 10, 4, 0, 1), 9, "down stops at the last")
  assert.equal(gridMove(2, 10, 4, 0, -1), 0)
  assert.equal(gridMove(0, 0, 4, 1, 0), -1)
})

test("offers an icon, and its removal once there is one", () => {
  const ids = (row) => rowActions(row).map((a) => a.id)
  assert.deepEqual(ids({ id: "s1", icon: "", windows: 1 }), ["rename", "icon", "browser-profile", "close"])
  assert.deepEqual(ids({ id: "s1", icon: "🚀", windows: 1 }), ["rename", "icon", "clear-icon", "browser-profile", "close"])
  assert.equal(rowActions({ id: "s1", icon: "🚀" })[1].label, "Change icon")
})

test("drags tabs, which aren't equally wide", () => {
  const widths = [40, 100, 60]
  assert.equal(tabDropIndex(widths, 0, 0, 4), 0)
  assert.equal(tabDropIndex(widths, 0, 54, 4), 0, "up to the next one's middle")
  assert.equal(tabDropIndex(widths, 0, 55, 4), 1)
  assert.equal(tabDropIndex(widths, 0, 139, 4), 2)
  assert.equal(tabDropIndex(widths, 2, -55, 4), 1)
  assert.equal(tabDropIndex(widths, 2, -129, 4), 0)
  assert.equal(tabDropIndex(widths, 1, -25, 4), 0)
  assert.equal(tabDragOffset(widths, 1, -500, 4), -44, "no further than the first")
  assert.equal(tabDragOffset(widths, 1, 500, 4), 64, "nor than the last")
  assert.equal(tabDragOffset(widths, 1, 12, 4), 12)
})

test("shows the empty numbers among home's tabs, faded", () => {
  const tab = (slot) => ({ id: "s1:" + slot, slot })
  const shown = (tabs, withGaps = true) => tabCells(tabs, withGaps).map((cell) => cell.tab ? cell.tab.slot + "@" + cell.index : "(" + cell.gap + (cell.run ? "…" : "") + ")@" + cell.before)
  assert.deepEqual(shown([tab(1), tab(3), tab(4)]), ["1@0", "(2)@1", "3@1", "4@2"])
  assert.deepEqual(shown([tab(3), tab(5)]), ["(1…)@0", "3@0", "(4)@1", "5@1"], "from 1, two or more as one")
  assert.deepEqual(shown([tab(1), tab(2), tab(6)]), ["1@0", "2@1", "(3…)@2", "6@2"])
  assert.deepEqual(shown([tab(1), tab(2)]), ["1@0", "2@1"], "none after the last")
  assert.deepEqual(shown([tab(2), tab(0)]), ["(1)@0", "2@0", "0@1"], "none for a tab without a number")
  assert.deepEqual(shown([]), [])
  assert.deepEqual(shown([tab(1), tab(3)], false), ["1@0", "3@1"], "a space's, numbered again in a moment")
})

test("drags tabs past the empty numbers, which stay in their places", () => {
  // 1 (2) 3 4: tabs 40, 100 and 60 wide, the 2 20 wide.
  const cells = tabCells([1, 3, 4].map((slot) => ({ id: "s1:" + slot, slot })), true)
  const gaps = tabGaps(cells, [40, 20, 100, 60], 4)
  assert.deepEqual(gaps, [0, 24, 0])
  assert.equal(tabDropIndex([40, 100, 60], 0, 78, 4, gaps), 0, "up to the next one's middle, past the 2")
  assert.equal(tabDropIndex([40, 100, 60], 0, 79, 4, gaps), 1)
  assert.equal(tabDropIndex([40, 100, 60], 2, -153, 4, gaps), 0)
  assert.equal(tabDragOffset([40, 100, 60], 2, -500, 4, gaps), -172, "no further than the first")
  assert.equal(tabDragOffset([40, 100, 60], 0, 500, 4, gaps), 192, "nor than the last")
  // The last to the front, 60 wide: 1 0 → 64 and the 2 after it, 44 → 64;
  // the first tab moves past the 2 to the second place, 0 → 88.
  const front = tabShifts([40, 100, 60], 2, 0, 4, gaps)
  assert.deepEqual(front, { tabs: [88, 64, 0], gaps: [0, 20, 0] })
  // The first past the 3: the 3 takes the first place, 68 → 0, before the 2,
  // which moves along by how much wider the 3 is.
  const past = tabShifts([40, 100, 60], 0, 1, 4, gaps)
  assert.deepEqual(past, { tabs: [0, -68, 0], gaps: [0, 60, 0] })
  assert.deepEqual(tabShifts([40, 100, 60], -1, -1, 4, gaps), { tabs: [0, 0, 0], gaps: [0, 0, 0] }, "no drag")
  assert.deepEqual(tabShifts([40, 100, 60], 0, 2, 4), { tabs: [0, -44, -44], gaps: [0, 0, 0] }, "as dragShift with no gaps")
})

test("a moved tab takes its place's number", () => {
  const tab = (slot, label, active) => ({ id: "s1:" + slot, slot, label, named: false, status: "", windows: 1, active })
  const model = { space: "s1", tabs: [tab(1, "a", true), tab(2, "b", false), tab(4, "c", false)] }
  const moved = reorderTabs(model, 2, 0)
  assert.deepEqual(moved, { space: "s1", tabs: [tab(1, "c", false), tab(2, "a", true), tab(4, "b", false)] })
  assert.equal(sameTabs(model, moved), false)
  assert.equal(sameTabs(moved, { space: "s1", tabs: moved.tabs.map((t) => Object.assign({}, t, { status: "done" })) }), true)
  assert.equal(sameTabs(model, { space: "s2", tabs: model.tabs }), false)
})

test("drags spaces, never home, only past the threshold", () => {
  assert.equal(startsDrag({ id: "s1" }, 3, 12), false, "a wobble is a click")
  assert.equal(startsDrag({ id: "s1" }, -12, 12), true)
  assert.equal(startsDrag({ id: "home" }, 40, 12), false)
  assert.equal(dropIndex(1, 0, 30, 4), 1)
  assert.equal(dropIndex(1, 44, 30, 4), 2, "past half a row")
  assert.equal(dropIndex(1, 500, 30, 4), 3, "no further than last")
  assert.equal(dropIndex(3, -500, 30, 4), 1, "never above home")
  assert.deepEqual([0, 1, 2, 3].map((i) => dragShift(i, 1, 3, 30)), [0, 0, -30, -30])
  assert.deepEqual([0, 1, 2, 3].map((i) => dragShift(i, 3, 1, 30)), [0, 30, 30, 0])
  assert.deepEqual([0, 1, 2].map((i) => dragShift(i, -1, 1, 30)), [0, 0, 0], "no drag")
  assert.deepEqual(moveRow(["h", "a", "b", "c"], 1, 3), ["h", "b", "c", "a"])
  assert.deepEqual(moveRow(["h", "a", "b", "c"], 3, 1), ["h", "c", "a", "b"])
})

const SCHEMA = {
  version: 1,
  settings: [
    {
      key: "new_space.open", section: "new_space", section_title: "New spaces", label: "A new space opens", help: "Side by side.",
      type: "multi", none: true, initial: ["terminal"], value: ["files", "claude"],
      options: [
        { value: "terminal", label: "Terminal", icon: "utilities-terminal" },
        { value: "files", label: "Files", icon: "folio" },
        { value: "claude", label: "Claude Code", icon: "omarchy-agent-claude", group: "Agents" },
        { value: "codex", label: "Codex", icon: "omarchy-agent-codex", group: "Agents" },
        { value: "pi", label: "Pi", icon: "", group: "Agents" },
      ],
      groups: [{ name: "Agents", grid: true }],
    },
    { key: "tabs.style", section: "tabs", section_title: "Tabs", page: "General", label: "Tabs", help: "", type: "choice", default: "browser", value: "omarchy",
      options: [{ value: "browser", label: "Like a browser" }, { value: "omarchy", label: "Like Omarchy" }] },
    { key: "restore.enabled", section: "restore", section_title: "Restore", page: "General", label: "Restore on start", help: "Open them again.", type: "bool", default: true, value: true },
  ],
}
const schema = () => parseSchema(JSON.stringify(SCHEMA))
const settingNamed = (key) => schema().find((setting) => setting.key === key)

test("reads the schema, leaving out what isn't well formed", () => {
  const settings = schema()
  assert.deepEqual(settings.map((s) => s.key), ["new_space.open", "tabs.style", "restore.enabled"])
  assert.equal(settings[0].sectionTitle, "New spaces")
  assert.equal(settings[0].none, true)
  assert.equal(settings[1].none, false)
  assert.deepEqual(settings[0].options[2], { value: "claude", label: "Claude Code", icon: "omarchy-agent-claude", group: "Agents" })
  assert.deepEqual(settings[0].groups, { Agents: true })
  assert.deepEqual(settings[1].groups, {})
  assert.equal(settings[1].problem, "")
  assert.equal(settings[1].options[0].icon, "")
  assert.deepEqual(schemaValues(settings), { "new_space.open": ["files", "claude"], "tabs.style": "omarchy", "restore.enabled": true })
  assert.deepEqual(parseSchema("oops"), [])
  assert.deepEqual(parseSchema(""), [])
  assert.deepEqual(parseSchema('{"settings": 3}'), [])
  const odd = parseSchema(JSON.stringify({ settings: [null, { key: "a.b", type: "slider" }, { type: "bool" }, { key: "a.c", type: "bool", value: "yes" }] }))
  assert.deepEqual(odd.map((s) => [s.key, s.value]), [["a.c", false]])
})

test("the panel lists each section, setting and option, and the cursor skips the rest", () => {
  const items = settingsItems(schema())
  assert.deepEqual(items.map((item) => item.kind), [
    "section", "heading", "option", "option", "option", "subheading", "grid",
    "section", "heading", "option", "option",
    "section", "option",
  ])
  assert.equal(items[0].title, "New spaces")
  assert.deepEqual(items.filter((item) => item.kind === "option").map((item) => item.value || item.name),
    ["none", "terminal", "files", "browser", "omarchy", "Restore on start"])
  assert.equal(items.filter((item) => item.kind === "section").length, 3, "one each for the rest")
  assert.equal(items[2].name, "None")
  assert.equal(items[4].icon, "folio")
  assert.equal(items[12].help, "Open them again.", "a switch carries its own help")
  assert.equal(items[1].help, "Side by side.")
  assert.equal(items[5].name, "Agents")
  assert.deepEqual(items[6].cells.map((cell) => cell.value), ["claude", "codex", "pi"])
  assert.deepEqual(items[6].cells.map((cell) => cell.label), ["Claude", "Codex", "Pi"])
  assert.equal(items[6].cells[0].name, "Claude Code", "the full name is kept")
  assert.equal(items[6].cells[0].key, "new_space.open")
  assert.equal(items[6].cells[0].type, "multi")
  assert.deepEqual(settingsItems([]), [])
  assert.equal(sameItems(items, settingsItems(schema())), true)
  assert.equal(sameItems(items, items.slice(1)), false)

  assert.equal(firstFocus(items), 2)
  assert.equal(nextFocus(items, 2, 1), 3)
  assert.equal(nextFocus(items, 4, 1), 6, "the grid is one stop")
  assert.equal(nextFocus(items, 6, 1), 9, "over the section and the heading")
  assert.equal(nextFocus(items, 9, -1), 6)
  assert.equal(nextFocus(items, 12, 1), 2, "round to the top")
  assert.equal(nextFocus(items, 2, -1), 12, "round to the bottom")
  assert.equal(nextFocus([{ kind: "section" }], 0, 1), -1)
  assert.equal(firstFocus([]), -1)
  assert.equal(leadIn(items, 2), 0, "the section and the heading")
  assert.equal(leadIn(items, 3), 3)
  assert.equal(leadIn(items, 6), 5, "the grid's subheading")
  assert.equal(leadIn(items, 9), 7)
  assert.equal(leadIn(items, 12), 11)
  assert.equal(leadIn(items, 13), 13)
})

const parsed = (...list) => parseSchema(JSON.stringify({ settings: list }))
const longChoice = (count) => ({
  key: "browser.profile", section: "browser", section_title: "Browser", page: "Browser", label: "Open links in", help: "", type: "choice", default: "auto", value: "Profile 2",
  options: Array.from({ length: count }, (_, i) => ({ value: i === 0 ? "auto" : "Profile " + i, label: i === 0 ? "Automatic" : "Person " + i })),
})

test("the settings are on pages, a page's sections together", () => {
  const settings = [...schema(), ...parsed(longChoice(12))]
  assert.equal(settings[0].page, "New spaces", "without a page, its section's title")
  assert.equal(settings[1].page, "General")
  assert.deepEqual(schemaPages(settings), ["New spaces", "General", "Browser"])
  assert.deepEqual(schemaPages([]), [])
  assert.equal(currentPage(["A", "B"], "B"), "B")
  assert.equal(currentPage(["A", "B"], "gone"), "A")
  assert.equal(currentPage([], "A"), "")
  assert.equal(pageAfter(["A", "B", "C"], "A", 1), "B")
  assert.equal(pageAfter(["A", "B", "C"], "C", 1), "A", "round to the first")
  assert.equal(pageAfter(["A", "B", "C"], "A", -1), "C", "round to the last")
  assert.equal(pageAfter(["A", "B"], "gone", 1), "A")
  assert.equal(pageAfter([], "A", 1), "")

  const general = settingsItems(settings, "General")
  assert.deepEqual(general.filter((item) => item.kind === "section").map((item) => item.title), ["Tabs", "Restore"], "a page of two sections titles them")
  const newSpaces = settingsItems(settings, "New spaces")
  assert.notEqual(newSpaces[0].kind, "section", "a page of one section has no title for it")
  assert.equal(newSpaces[0].kind, "heading")
  assert.equal(settingsItems(settings, "Gone").length, 0)
  assert.equal(settingsItems(settings).filter((item) => item.kind === "section").length, 4, "no page: all, titled")
  assert.equal(sameItems(settingsItems(settings, "General"), general), true)
})

test("a long choice is two columns of rows, and the cursor moves across them", () => {
  assert.equal(LONG_CHOICE, 6)
  const settings = parsed(longChoice(12))
  const items = settingsItems(settings, "Browser")
  assert.deepEqual(items.map((item) => item.kind), ["heading", "grid"], "no section title on a page of one")
  assert.equal(items[1].cols, 2)
  assert.equal(items[1].cells.length, 12)
  assert.equal(items[1].cells[0].label, "Automatic", "a row keeps its whole name")
  assert.equal(items[1].cells[0].type, "choice")
  assert.equal(isOn(items[1].cells[2], schemaValues(settings)), true, "the profile that is chosen")
  assert.equal(optionAt(items, { index: 1, cell: 3 }).value, "Profile 3")
  // The panel's own column count (here 4) doesn't matter to it.
  const go = (cell, dir) => moveCursor(items, { index: 1, cell }, dir, 4)
  assert.deepEqual(go(0, "right"), { index: 1, cell: 1 })
  assert.deepEqual(go(1, "right"), { index: 1, cell: 2 }, "along, over the row's end")
  assert.deepEqual(go(0, "down"), { index: 1, cell: 2 }, "a row is two cells")
  assert.deepEqual(go(5, "up"), { index: 1, cell: 3 })
  assert.deepEqual(go(10, "down"), { index: 1, cell: 0 }, "past the last row: round to the top, as ever")
  assert.deepEqual(go(11, "down"), { index: 1, cell: 1 }, "keeping its column")
  assert.deepEqual(go(1, "up"), { index: 1, cell: 11 }, "past the first row: round to the last, in its column")
  assert.equal(atTop(items, { index: 1, cell: 1 }, 4), true, "its first row")
  assert.equal(atTop(items, { index: 1, cell: 2 }, 4), false, "its second")
  assert.equal(settingsItems(parsed(longChoice(LONG_CHOICE + 1)), "Browser")[1].kind, "grid")
  assert.equal(settingsItems(parsed(longChoice(LONG_CHOICE)), "Browser")[1].kind, "option", "six or fewer are rows")
  assert.equal(settingsItems(parsed(longChoice(LONG_CHOICE)), "Browser").length, 1 + LONG_CHOICE)
})

test("Up from the first row goes to the tabs", () => {
  const items = settingsItems(schema(), "New spaces")
  const first = firstFocus(items)
  assert.equal(atTop(items, { index: first, cell: 0 }, 2), true)
  assert.equal(atTop(items, { index: first + 1, cell: 0 }, 2), false)
  assert.equal(atTop([], { index: -1, cell: 0 }, 2), false)
  // A page that starts with a grid: its first row only.
  const grid = [{ kind: "grid", cells: [1, 2, 3, 4, 5].map((n) => ({ value: n })) }]
  assert.equal(atTop(grid, { index: 0, cell: 1 }, 2), true)
  assert.equal(atTop(grid, { index: 0, cell: 2 }, 2), false)
})

test("moving between a grid of one width and another keeps the column as near as it can", () => {
  const items = [
    { kind: "grid", cols: 2, cells: [0, 1, 2, 3].map((n) => ({ value: n })) },
    { kind: "grid", cells: [0, 1, 2, 3, 4, 5, 6].map((n) => ({ value: n })) },
  ]
  assert.deepEqual(moveCursor(items, { index: 0, cell: 3 }, "down", 4), { index: 1, cell: 1 }, "into the panel's grid, column 1 of its first row")
  assert.deepEqual(moveCursor(items, { index: 1, cell: 3 }, "up", 4), { index: 0, cell: 3 }, "column 3 isn't in two columns: its last")
})

test("a group that isn't a grid is rows under its name", () => {
  const settings = schema()
  settings[0].groups = { Agents: false }
  const items = settingsItems(settings)
  assert.deepEqual(items.slice(4, 9).map((item) => item.kind + ":" + (item.value || item.name)),
    ["option:files", "subheading:Agents", "option:claude", "option:codex", "option:pi"])
})

test("short names for the cells of a grid", () => {
  assert.equal(cellLabel("Claude Code"), "Claude")
  assert.equal(cellLabel("Cursor CLI"), "Cursor")
  assert.equal(cellLabel("DeepSeek Harness"), "DeepSeek")
  assert.equal(cellLabel("GitHub Copilot"), "Copilot")
  assert.equal(cellLabel("Oh My Pi"), "Oh My Pi")
  assert.equal(cellLabel("Code"), "Code", "never nothing")
  assert.equal(cellLabel("Grok"), "Grok")
  assert.equal(cellLabel("Antigravity"), "Agy")
  assert.equal(gridColumns(300, 50), 6)
  assert.equal(gridColumns(299, 50), 5)
  assert.equal(gridColumns(10, 50), 1)
  assert.equal(gridColumns(100, 0), 100, "no zero divisor")
})

test("the cursor moves through a grid by cell and row, and in and out of it", () => {
  const items = settingsItems(schema())
  // The grid is item 6, with 3 cells; two to a row: [claude codex] [pi].
  const at = (index, cell) => ({ index, cell })
  const go = (cursor, dir, cols) => moveCursor(items, cursor, dir, cols === undefined ? 2 : cols)
  assert.deepEqual(go(at(4, 0), "down"), at(6, 0), "into the grid's first row")
  assert.deepEqual(go(at(4, 0), "right"), at(4, 0), "left and right do nothing on a row")
  assert.deepEqual(go(at(4, 0), "left"), at(4, 0))
  assert.deepEqual(go(at(6, 0), "right"), at(6, 1))
  assert.deepEqual(go(at(6, 1), "right"), at(6, 2), "along the cells, over the row's end")
  assert.deepEqual(go(at(6, 2), "right"), at(6, 2), "the last cell")
  assert.deepEqual(go(at(6, 0), "left"), at(6, 0), "the first cell")
  assert.deepEqual(go(at(6, 1), "left"), at(6, 0))
  assert.deepEqual(go(at(6, 0), "down"), at(6, 2), "a row down")
  assert.deepEqual(go(at(6, 1), "down"), at(6, 2), "as near as the short row has")
  assert.deepEqual(go(at(6, 2), "up"), at(6, 0), "a row up")
  assert.deepEqual(go(at(6, 1), "down", 3), at(9, 0), "one row: out of the grid")
  assert.deepEqual(go(at(6, 2), "down"), at(9, 0), "out the bottom, to the next row")
  assert.deepEqual(go(at(6, 1), "up"), at(4, 0), "out the top, to the row above")
  assert.deepEqual(go(at(9, 0), "up"), at(6, 2), "into the grid from below: its last row, its first column")
  assert.deepEqual(go(at(12, 0), "down"), at(2, 0), "round to the top")
  assert.deepEqual(go(at(2, 0), "up"), at(12, 0), "round to the bottom")
  // The column is kept between a row of cells and the next.
  assert.deepEqual(go(at(6, 1), "up", 3), at(4, 0))
  assert.deepEqual(moveCursor(items, at(9, 0), "up", 3), at(6, 0), "three to a row: the grid's one row")
  assert.deepEqual(moveCursor([{ kind: "section" }], at(0, 0), "down", 2), at(0, 0), "nowhere to go")

  assert.equal(optionAt(items, at(6, 1)).value, "codex")
  assert.equal(optionAt(items, at(3, 0)).value, "terminal")
  assert.equal(optionAt(items, at(0, 0)), null)
  assert.equal(optionAt(items, at(6, 9)), null)
})

test("options show on when the setting says so", () => {
  const items = settingsItems(schema())
  const values = schemaValues(schema())
  const on = (item) => isOn(item, values)
  const cells = items[6].cells
  assert.deepEqual(items.filter((item) => item.kind === "option" && on(item)).map((item) => item.value || item.name),
    ["files", "omarchy", "Restore on start"])
  assert.deepEqual(cells.filter(on).map((cell) => cell.value), ["claude"], "a grid's cells too")
  assert.equal(isOn({ key: "new_space.open", type: "multi", value: NONE }, { "new_space.open": [] }), true, "None when nothing opens")
  assert.equal(isOn({ key: "new_space.open", type: "multi", value: NONE }, { "new_space.open": ["files"] }), false)
  assert.equal(isOn({ key: "new_space.open", type: "multi", value: "files" }, {}), false, "no value yet")
})

test("a switch flips and a choice picks", () => {
  const auto = settingNamed("restore.enabled")
  assert.equal(toggled(auto, true, ""), false)
  assert.equal(toggled(auto, false, ""), true)
  const style = settingNamed("tabs.style")
  assert.equal(toggled(style, "omarchy", "browser"), "browser")
  assert.equal(toggled(style, "browser", "browser"), "browser", "picking the one you have keeps it")
})

test("ticking None clears the rest, ticking anything clears None", () => {
  const open = settingNamed("new_space.open")
  assert.deepEqual(toggled(open, ["terminal", "claude"], NONE), [])
  assert.deepEqual(toggled(open, [], "files"), ["files"], "None is cleared")
  assert.deepEqual(toggled(open, ["terminal"], "files"), ["terminal", "files"])
  assert.deepEqual(toggled(open, ["claude"], "terminal"), ["terminal", "claude"], "in the options' order")
  assert.deepEqual(toggled(open, ["terminal", "files"], "files"), ["terminal"])
  assert.deepEqual(toggled(open, ["terminal"], "terminal"), [], "unticking the last is None")
  assert.deepEqual(toggled(open, ["gone", "terminal"], "files"), ["terminal", "files"], "no option, so not saved")
  assert.deepEqual(toggled(open, ["gone"], "gone"), [])
  assert.deepEqual(toggled(open, ["terminal"], NONE), [])
  assert.deepEqual(toggled(open, [], NONE), [], "None ticked twice is still None")
  assert.deepEqual(toggled(open, undefined, "files"), ["files"])
  assert.deepEqual(toggled(open, ["files"], "codex"), ["files", "codex"], "a grid's cell, in the options' order")
  assert.deepEqual(toggled(open, ["files", "codex"], "claude"), ["files", "claude", "codex"])

  // Without None, the last one can't be unticked.
  const some = Object.assign({}, open, { none: false })
  assert.deepEqual(toggled(some, ["files"], "files"), ["files"])
  assert.deepEqual(toggled(some, ["files", "pi"], "files"), ["pi"])
})

test("a read of the settings counts only if nothing was changed meanwhile", () => {
  assert.equal(readCounts(2, 2, false), true)
  assert.equal(readCounts(1, 2, false), false, "changed since it started")
  assert.equal(readCounts(2, 2, true), false, "being written")
})

test("the value as space-settings set takes it", () => {
  assert.equal(settingArg(settingNamed("new_space.open"), []), "none")
  assert.equal(settingArg(settingNamed("new_space.open"), ["files", "claude"]), "files,claude")
  assert.equal(settingArg(settingNamed("new_space.open"), ["terminal"]), "terminal")
  assert.equal(settingArg(settingNamed("restore.enabled"), true), "true")
  assert.equal(settingArg(settingNamed("restore.enabled"), false), "false")
  assert.equal(settingArg(settingNamed("tabs.style"), "omarchy"), "omarchy")
})

test("shows Omarchy's tabs: 1-5 always, the used ones past, empty ones faded", () => {
  const tab = (slot) => ({ id: "s1:" + slot, slot })
  const shown = (tabs) => tabCells(tabs, false, true).map((cell) => cell.tab ? cell.tab.slot + "@" + cell.index : "(" + cell.gap + (cell.run ? "…" : "") + ")@" + cell.before)
  assert.deepEqual(shown([]), ["(1)@0", "(2)@0", "(3)@0", "(4)@0", "(5)@0"], "an empty space")
  assert.deepEqual(shown([tab(1), tab(2)]), ["1@0", "2@1", "(3)@2", "(4)@2", "(5)@2"])
  assert.deepEqual(shown([tab(2), tab(4)]), ["(1)@0", "2@0", "(3)@1", "4@1", "(5)@2"], "no gap after the fifth, none as `…`")
  assert.deepEqual(shown([tab(1), tab(7)]), ["1@0", "(2)@1", "(3)@1", "(4)@1", "(5)@1", "7@1"], "6 isn't shown while it's empty")
  assert.deepEqual(shown([tab(7), tab(8), tab(10)]), ["(1)@0", "(2)@0", "(3)@0", "(4)@0", "(5)@0", "7@0", "8@1", "10@2"])
  assert.deepEqual(shown([tab(3), tab(0)]), ["(1)@0", "(2)@0", "3@0", "(4)@1", "(5)@1", "0@1"], "one without a number last")
  assert.deepEqual(shown([tab(1), tab(2), tab(3), tab(4), tab(5), tab(6)]), ["1@0", "2@1", "3@2", "4@3", "5@4", "6@5"])
  // Home's too, and the browser style is as it was.
  assert.deepEqual(tabCells([tab(1), tab(3)], true, false).map((cell) => cell.gap || cell.tab.slot), [1, 2, 3])
  assert.deepEqual(tabCells([tab(1)], false).map((cell) => cell.gap || cell.tab.slot), [1])
})

test("reads how a monitor's tabs are numbered, and numbers the tenth 0 as Omarchy does", () => {
  assert.equal(parseState(line([])).monitors[0].style, "browser", "none said: as it was")
  const text = JSON.parse(line([]))
  text.monitors[0].tab_style = "omarchy"
  text.monitors[1].tab_style = "other"
  const monitors = parseState(JSON.stringify(text)).monitors
  assert.deepEqual(monitors.map((m) => m.style), ["omarchy", "browser"])
  assert.equal(monitorNamed(EMPTY, "x").style, "browser")
  assert.equal(numeralFor(10, null, true), "0")
  assert.equal(numeralFor(10, null, false), "10")
  assert.equal(numeralFor(9, null, true), "9")
  assert.equal(numeralFor(10, ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"], true), "j", "your own")
  assert.equal(reorderTabs({ space: "s1", style: "omarchy", tabs: [{ id: "a", slot: 1 }, { id: "b", slot: 2 }] }, 0, 1).style, "omarchy")
})

test("reads a space's browser profile, and none when it has none", () => {
  const rows = rowsOf([
    { id: "s1", meta: { "browser.profile": "Profile 3", "browser.profile_browser": "google-chrome" } },
    { id: "s2" },
    { id: "s3", meta: { "browser.profile": 4, "browser.profile_browser": 9 } },
  ])
  assert.deepEqual(rows.map((row) => [row.browserProfile, row.browserProfileBrowser]), [
    ["Profile 3", "google-chrome"],
    ["", ""],
    ["", ""],
  ])
})

const schemaText = (value, options, browser) => JSON.stringify({ version: 1, sections: [], settings: [
  { key: "browser.profile", section: "browser", label: "Open links in", type: "choice", default: "auto", value,
    browser: browser === undefined ? "google-chrome" : browser,
    options: options || [{ value: "auto", label: "Automatic" }, { value: "Default", label: "Alex" }, { value: "Profile 3", label: "Work" }] },
] })

test("offers the profiles of the browser, the space's own ticked, and the default's name", () => {
  const choices = browserProfileChoices(parseSchema(schemaText("Profile 3")))
  assert.deepEqual(choices.options, [{ value: "Default", label: "Alex" }, { value: "Profile 3", label: "Work" }])
  assert.equal(choices.defaultLabel, "Work")
  assert.equal(choices.browser, "google-chrome")
  assert.equal(browserProfileChoices(parseSchema(schemaText("auto"))).defaultLabel, "Automatic")
  const rows = (current, browser) => profileActions(choices, current, browser).map((a) => [a.id, a.icon !== "", a.label, a.hint, a.enabled])
  assert.deepEqual(rows(""), [["profile:", true, "Use default", "Work", true], ["profile:Default", false, "Alex", "", true], ["profile:Profile 3", false, "Work", "", true]])
  assert.deepEqual(rows("Profile 3").map((r) => r[1]), [false, false, true])
  assert.deepEqual(rows("Profile 3", "google-chrome").map((r) => r[1]), [false, false, true])
  assert.deepEqual(rows("Profile 3", "brave-browser").map((r) => r[1]), [false, false, false], "another browser's profile ticks nothing")
  assert.equal(rows("Profile 3", "brave-browser")[0][2], "Use default")
  assert.deepEqual(rows("Profile 99").map((r) => r[1]), [false, false, false], "a gone profile ticks nothing")
  // Keyboard navigation is the menu's own: it steps through the enabled ones.
  assert.equal(stepAction(profileActions(choices, ""), -1, 1), 0)
  assert.equal(stepAction(profileActions(choices, ""), 0, -1), 2)
})

test("the profile menu waits while it is read and never sticks without profiles", () => {
  assert.deepEqual(profileActions(null, "").map((a) => [a.id, a.enabled]), [["loading", false]])
  const none = browserProfileChoices(parseSchema("not json"))
  assert.deepEqual(none, { options: [], defaultLabel: "Automatic", browser: "" })
  assert.deepEqual(profileActions(none, "").map((a) => [a.id, a.enabled]), [["profile:", true], ["none", false]])
  const failed = profileChoicesError("Couldn't read profiles")
  assert.deepEqual(
    profileActions(failed, "").map((a) => [a.id, a.label, a.enabled]),
    [["profile:", "Use default", true], ["error", "Couldn't read profiles", false]],
  )
  assert.deepEqual(browserProfileChoices(parseSchema(schemaText("auto", [{ value: "auto", label: "Automatic" }]))).options, [])
})

test("sets a space's profile by its folder, or the default with none", () => {
  assert.deepEqual(profileCommand("s1", "Profile 3", "google-chrome").slice(3), ["sh", "s1", "Profile 3", "google-chrome"])
  assert.match(profileCommand("s1", "Profile 3", "google-chrome")[2], /meta set .*browser\.profile_browser .*meta set .*browser\.profile "\$2"/)
  assert.match(profileCommand("s1", "", "x")[2], /meta rm .*browser\.profile; .*meta rm .*browser\.profile_browser/)
  const unknown = profileCommand("s2", "Default", "")
  assert.deepEqual(unknown.slice(3), ["sh", "s2", "Default"], "the folder, not the word, and no browser to record")
  assert.match(unknown[2], /meta rm .*browser\.profile_browser; .*meta set .*browser\.profile "\$2"/)
})

test("structural events call for a read; retitles only while searching", () => {
  for (const name of ["openwindow", "closewindow", "movewindow", "movewindowv2", "renameworkspace", "createworkspace", "destroyworkspacev2"]) {
    assert.equal(changesWindows(name, false), true, name)
    assert.equal(changesWindows(name, true), true, name)
  }
  for (const name of ["windowtitle", "windowtitlev2"]) {
    assert.equal(changesWindows(name, false), false, name)
    assert.equal(changesWindows(name), false, name)
    assert.equal(changesWindows(name, true), true, name)
  }
  for (const name of ["activewindow", "workspace", "focusedmon", "toString", "", undefined, null]) {
    assert.equal(changesWindows(name, true), false, String(name))
  }
})

test("a read that found the same windows is the same list", () => {
  const w = (title) => ({ address: "0x1", space: "s1", spaceLabel: "one", tab: "s1:1", slot: 1, class: "foot", title })
  assert.equal(sameWindows([w("a")], [w("a")]), true)
  assert.equal(sameWindows([w("a")], [w("b")]), false)
  assert.equal(sameWindows([w("a")], []), false)
  assert.equal(sameWindows([], []), true)
})

test("the About tab comes after the settings' pages", () => {
  assert.equal(ABOUT_PAGE, "About")
  assert.deepEqual(panelTabs(["General", "Browser"]), ["General", "Browser", "About"])
  assert.deepEqual(panelTabs([]), ["About"])
  assert.equal(pageAfter(panelTabs(["General"]), "General", 1), "About")
  assert.equal(currentPage(panelTabs(["General"]), "About"), "About")
})

test("parseAbout takes the JSON of space-settings about and nothing else", () => {
  assert.equal(parseAbout(""), null)
  assert.equal(parseAbout("not json"), null)
  assert.equal(parseAbout("[]"), null)
  assert.equal(parseAbout("{\"a\":1}"), null)
  assert.equal(parseAbout("{\"settings\":\"0.3.1\"}").settings, "0.3.1")
})

const ABOUT = {
  space: "0.4.0", settings: "0.3.1", commit: { sha: "d29ab65", date: "2026-12-02" }, dirty: false,
  upstream_tag: "v0.4.0", ahead: 3, fork: "https://github.com/McoreD/omarchy-spaces",
  upstream: "https://github.com/t4t5/omarchy-spaces", mismatch: false,
}

test("aboutRows lists the versions and the two links", () => {
  const rows = aboutRows(ABOUT)
  assert.deepEqual(rows.map(function(r) { return r.label + "=" + r.value }), [
    "space=0.4.0", "settings=0.3.1", "commit=d29ab65 (2026-12-02)", "based on=v0.4.0 + 3 fork commits",
    "fork=https://github.com/McoreD/omarchy-spaces", "upstream=https://github.com/t4t5/omarchy-spaces",
  ])
  assert.deepEqual(rows.map(function(r) { return r.url }).filter(function(u) { return u !== "" }), [ABOUT.fork, ABOUT.upstream])
})

test("aboutRows says modified, one commit, no commits and unknown", () => {
  assert.equal(aboutRows(Object.assign({}, ABOUT, { dirty: true }))[2].value, "d29ab65 (2026-12-02), modified")
  assert.equal(aboutRows(Object.assign({}, ABOUT, { ahead: 1 }))[3].value, "v0.4.0 + 1 fork commit")
  assert.equal(aboutRows(Object.assign({}, ABOUT, { ahead: 0 }))[3].value, "v0.4.0")
  assert.equal(aboutRows(Object.assign({}, ABOUT, { upstream_tag: "unknown", ahead: null }))[3].value, "unknown")
  assert.equal(aboutRows(Object.assign({}, ABOUT, { space: null }))[0].value, "not found")
  assert.equal(aboutRows(Object.assign({}, ABOUT, { commit: { sha: "unknown", date: "unknown" } }))[2].value, "unknown")
  assert.deepEqual(aboutRows(null), [])
})

test("aboutRows ends with a warning on a mismatch", () => {
  const rows = aboutRows(Object.assign({}, ABOUT, { mismatch: true, mismatch_reason: "space is 0.3.9 but space-settings was built for 0.4.0" }))
  assert.equal(rows.length, 7)
  assert.equal(rows[6].warning, "space is 0.3.9 but space-settings was built for 0.4.0")
  assert.equal(aboutRows(ABOUT).filter(function(r) { return r.warning }).length, 0)
})

test("aboutRows makes a link only of the two known URLs", () => {
  const rows = aboutRows(Object.assign({}, ABOUT, { fork: "https://evil.example/x", upstream: UPSTREAM_URL }))
  assert.equal(rows[4].value, "https://evil.example/x")
  assert.equal(rows[4].url, "")
  assert.equal(rows[5].url, UPSTREAM_URL)
  assert.equal(aboutRows(ABOUT)[4].url, FORK_URL)
})

test("a picked profile records the browser its choices were of", () => {
  const choices = { options: [], defaultLabel: "Automatic", browser: "google-chrome" }
  assert.deepEqual(pickedProfileCommand(choices, "s1", "Profile 3"), profileCommand("s1", "Profile 3", "google-chrome"))
  // Without choices (still loading), no browser is recorded.
  assert.deepEqual(pickedProfileCommand(null, "s1", "Profile 3"), profileCommand("s1", "Profile 3", ""))
})

test("parses sidebar groups, collapses sections, flattens search, and bounds drag within a group", () => {
  const state = parseState(line([
    { id: "home", label: "home" },
    { id: "s1", label: "app" },
    { id: "s2", label: "api", meta: { group: "rex.hal-1" } },
    { id: "s3", label: "worker", meta: { group: "rex.hal-1" } },
    { id: "s4", label: "orphan", meta: { group: "rex.old-box" } },
  ], {
    groups: [
      {
        id: "rex.hal-1", label: "HAL-1", icon: "\u{f048b}", online: true, new_command: ["/bin/space-rex", "new", "hal-1"],
        actions: [
          { label: "Remove host", icon: "\u{f01b4}", command: ["/bin/space-rex", "host", "rm", "hal-1"] },
          { label: "No command", command: [] },
          { command: ["true"] },
        ],
      },
      { id: "rex.vps", label: "VPS", online: true, new_command: ["/bin/space-rex", "new", "vps"] },
      { id: "rex.sleepy", label: "Sleepy", online: false, status: "offline", new_command: ["/bin/space-rex", "new", "sleepy"] },
    ],
  }))
  assert.equal(state.groups.length, 3)
  assert.equal(hasGroups(state.spaces, state.groups), true)
  assert.equal(hasGroups([{ id: "home", meta: {} }], []), false)
  assert.equal(spaceGroup({ id: "home", meta: { group: "rex.hal-1" } }), "")
  assert.equal(hasGroups([{ id: "home", meta: { group: "rex.hal-1" } }], []), false)
  assert.equal(spaceGroup(state.spaces[2]), "rex.hal-1")
  // A group's label defaults to the name in its id, without its provider's.
  assert.equal(groupId("rex", "nas.local"), "rex.nas.local")
  assert.equal(groupId("rex", ""), "")
  assert.equal(groupName("rex.nas.local"), "nas.local")
  assert.equal(groupName("work"), "work")
  assert.equal(parseState(line([], { groups: [{ id: "rex.vps" }] })).groups[0].label, "vps")

  // A group's menu: its valid reported items, run by index; none when it
  // reports none, or no provider reports it.
  assert.deepEqual(groupActions(state.groups[0]).map((a) => [a.id, a.label, a.icon, a.command]), [
    ["group:0", "Remove host", "\u{f01b4}", ["/bin/space-rex", "host", "rm", "hal-1"]],
  ])
  assert.deepEqual(groupActions(state.groups[1]), [])
  assert.deepEqual(groupActions(null), [])

  // Ungrouped mode produces plain space items only.
  const flat = sidebarItems([{ id: "home", label: "home", meta: {} }, { id: "s1", label: "app", meta: {} }], [], [], "")
  assert.deepEqual(flat.map((x) => [x.kind, x.row.id]), [["space", "home"], ["space", "s1"]])

  // Grouped mode adds headers, empty "+ New space there" for online empty groups, and fallback header for orphan group.
  const items = sidebarItems(state.spaces, state.groups, [], "")
  assert.deepEqual(items.map((x) => x.key), [
    "group:local",
    "space:home",
    "space:s1",
    "group:rex.hal-1",
    "space:s2",
    "space:s3",
    "group:rex.vps",
    "empty:rex.vps",
    "group:rex.sleepy",
    "group:rex.old-box",
    "space:s4",
  ])
  assert.deepEqual(sidebarSpaces(items).map((r) => r.id), ["home", "s1", "s2", "s3", "s4"])
  assert.equal(items.find((x) => x.key === "group:rex.old-box").label, "old-box")
  assert.equal(itemIndexOfSpace(items, "s2"), 4)

  // Drag bounds stay within each group and never include `home`.
  assert.equal(groupDragBounds(items, 0), null, "header not draggable")
  assert.equal(groupDragBounds(items, 1), null, "home not draggable")
  assert.deepEqual(groupDragBounds(items, 2), { min: 2, max: 2 }, "only one non-home local space")
  assert.deepEqual(groupDragBounds(items, 4), { min: 4, max: 5 }, "hal-1 spaces stay in hal-1")
  assert.equal(dropIndexInBounds(4, -500, 30, 4, 5), 4)
  assert.equal(dropIndexInBounds(4, 500, 30, 4, 5), 5)

  // Collapsing a group hides its spaces; searching finds them anyway.
  const folded = sidebarItems(state.spaces, state.groups, ["rex.hal-1"], "")
  assert.deepEqual(sidebarSpaces(folded).map((r) => r.id), ["home", "s1", "s4"])
  const searched = sidebarItems(state.spaces, state.groups, ["rex.hal-1"], "api")
  assert.deepEqual(searched.map((x) => [x.kind, x.row.id]), [["space", "s2"]])

  // Collapsed groups file round-trip handles local ("") via __local__.
  const encoded = formatCollapsedGroups(["", "rex.hal-1"])
  assert.deepEqual(parseCollapsedGroups(encoded), ["", "rex.hal-1"])
})

test("sidebar groups follow the spaces' order rather than reordering them", () => {
  const row = (id, group, active) => ({ id, label: id, active: !!active, meta: group ? { group } : {} })
  const groups = [
    { id: "rex.vps", label: "VPS", online: true, newCommand: ["space-rex", "new", "vps"] },
    { id: "rex.hal-1", label: "HAL-1", online: true, newCommand: ["space-rex", "new", "hal-1"] },
  ]

  // As Spaces lists them: this computer's, then hal-1's (vps has none yet).
  const rows = [row("home"), row("a"), row("r1", "rex.hal-1"), row("r2", "rex.hal-1", true)]
  const items = sidebarItems(rows, groups, [], "")
  assert.deepEqual(items.map((x) => x.key), [
    "group:local", "space:home", "space:a",
    "group:rex.vps", "empty:rex.vps",
    "group:rex.hal-1", "space:r1", "space:r2",
  ])
  // The spaces shown are exactly the spaces' own order, which keys follow.
  assert.deepEqual(sidebarSpaces(items).map((r) => r.id), rows.map((r) => r.id))

  // Should a list ever not keep a group together, the sidebar still shows it
  // in its order, with a header each time the group changes.
  const split = sidebarItems([row("home"), row("r1", "rex.hal-1"), row("a")], [groups[1]], [], "")
  assert.deepEqual(split.map((x) => x.key), [
    "group:local", "space:home", "group:rex.hal-1", "space:r1", "group:local#1", "space:a",
  ])
  assert.deepEqual(sidebarSpaces(split).map((r) => r.id), ["home", "r1", "a"])

  // A folded group hides all its spaces, even the one you're in.
  const folded = sidebarItems(rows, groups, ["rex.hal-1"], "")
  assert.deepEqual(folded.slice(-1).map((x) => x.key), ["group:rex.hal-1"])
  assert.equal(folded[folded.length - 1].count, 2)
})

test("adds hosts through the providers that offer it", () => {
  const state = parseState(JSON.stringify({ version: 2, space: "0.1.0", monitors: [], spaces: [], providers: [
    { id: "a", label: "", hosts: { add: [] } },
    {
      id: "rex",
      label: "Rex",
      hosts: {
        add: ["/bin/space-rex", "host", "add", "--check"],
        discover: ["/bin/space-rex", "host", "discover"],
        // Unknown fields, such as interface text, are left out.
        placeholder: "user@host",
      },
    },
    { hosts: { add: ["x"] } },
  ] }))
  assert.deepEqual(state.providers, [{
    id: "rex",
    label: "Rex",
    hosts: {
      add: ["/bin/space-rex", "host", "add", "--check"],
      discover: ["/bin/space-rex", "host", "discover"],
    },
  }])
  assert.deepEqual(hostProviders(state).map((p) => p.id), ["rex"])
  assert.deepEqual(hostProviders(EMPTY), [])
  assert.deepEqual(parseState(JSON.stringify({ version: 2, monitors: [], spaces: [] })).providers, [])

  assert.deepEqual(parseDiscoveredHosts(JSON.stringify([
    { name: "example.com", target: "example.com", detail: "git@example.com" },
    { name: "nas", detail: "nas.local:2222" },
    { name: "vps" },
    { detail: "nobody" },
  ])), [
    { name: "example.com", target: "example.com", detail: "git@example.com" },
    { name: "nas", target: "nas", detail: "nas.local:2222" },
    { name: "vps", target: "vps", detail: "" },
  ])
  assert.deepEqual(parseDiscoveredHosts("not json"), [])

  assert.equal(addedName("vps\n"), "vps")
  assert.equal(addedName("note\n nas.local \n\n"), "nas.local")
  assert.equal(addedName(""), "")

  const cmd = ["/usr/bin/space-rex", "host", "add", "--check"]
  assert.equal(addFailure("warning\nspace-rex: Rex isn't running on vps. Run `rex server install` there.\n", cmd),
    "Rex isn't running on vps. Run `rex server install` there.")
  assert.equal(addFailure("", cmd), "Couldn't add it.")
  assert.equal(suggestedCommand("Run `ssh -p 2222 me@nas` in a terminal, then `x`."), "ssh -p 2222 me@nas")
  assert.equal(suggestedCommand("Couldn't reach vps."), "")
})

test("a search's rows, windows too, are a flat list of items with no headers", () => {
  const rows = [{ id: "s1", label: "a" }, { id: "w1", window: true, title: "t" }]
  assert.deepEqual(flatItems(rows).map((i) => [i.kind, i.key, i.group]), [["space", "space:s1", ""], ["space", "space:w1", ""]])
  assert.equal(flatItems(rows)[1].row, rows[1])
})

test("a combined search keeps the grouped list until something is typed", () => {
  assert.equal(listsFlat(true, false, true, ""), false)
  assert.equal(listsFlat(true, false, true, "  "), false)
  assert.equal(listsFlat(true, false, true, "a"), true)
  assert.equal(listsFlat(true, true, false, ""), true)
  assert.equal(listsFlat(true, false, false, "a"), false)
  assert.equal(listsFlat(false, false, true, "a"), false)
})

test("tabCountLabel shows the count only past one tab, never on a window row", () => {
  assert.equal(tabCountLabel({ id: "s1", tabs: 3 }), "(3)")
  assert.equal(tabCountLabel({ id: "s1", tabs: 2 }), "(2)")
  assert.equal(tabCountLabel({ id: "s1", tabs: 1 }), "")
  assert.equal(tabCountLabel({ id: "s1", tabs: 0 }), "")
  assert.equal(tabCountLabel({ id: "s1" }), "")
  assert.equal(tabCountLabel({ id: "s1", tabs: "3" }), "")
  assert.equal(tabCountLabel({ id: "window:0x1", window: true, tabs: 3 }), "")
  assert.equal(tabCountLabel(null), "")
})

test("parseState reads a space's tab count, 0 when the line has none", () => {
  const state = parseState(line([
    { id: "s1", label: "a", named: true, active: true, windows: 3, tabs: 4 },
    { id: "s2", label: "b", named: true, active: false, windows: 0 },
  ]))
  assert.deepEqual(state.spaces.map((r) => r.tabs), [4, 0])
})

test("parseBrowserProfiles and filterBrowserProfiles handle valid, unreadable and bad JSON", () => {
  const parsed = parseBrowserProfiles(JSON.stringify({
    browser: "google-chrome",
    readable: true,
    profiles: [
      { folder: "Default", label: "Jas" },
      { folder: "Profile 2", label: "Mike" },
      { folder: "", label: "Ignored" },
    ],
  }))
  assert.deepEqual(parsed, {
    browser: "google-chrome",
    readable: true,
    error: "",
    profiles: [
      { folder: "Default", label: "Jas" },
      { folder: "Profile 2", label: "Mike" },
    ],
  })
  assert.deepEqual(filterBrowserProfiles(parsed.profiles, ""), parsed.profiles)
  assert.deepEqual(filterBrowserProfiles(parsed.profiles, "mi"), [{ folder: "Profile 2", label: "Mike" }])
  assert.deepEqual(filterBrowserProfiles(parsed.profiles, "default"), [{ folder: "Default", label: "Jas" }])
  assert.deepEqual(filterBrowserProfiles(parsed.profiles, "zzz"), [])

  assert.equal(parseBrowserProfiles("not json").error, "Couldn't read browser profiles")
  assert.equal(parseBrowserProfiles(JSON.stringify({ browser: "google-chrome", readable: false, profiles: [] })).error, "Couldn't read browser profiles")
  assert.equal(parseBrowserProfiles(JSON.stringify({ browser: null, readable: true, profiles: [] })).error, "No Chromium browser profiles")
})
