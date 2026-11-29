# space-find-window

Finds a window in any space, by its title or its app, and goes to it: its space, its tab and the monitor it's on. It's an example of a picker built from two commands, so you can make your own with any launcher instead:

- `space ls --json` lists each space's windows as `clients`, with their address, tab, app and title.
- `space window focus <address>` goes to one, on its own tab, and remembers that tab for the space, so going back to the space lands there too.

This one shows the windows in Omarchy's menu, each with its app, space and tab under it. It needs `jq`.

## Try it

1. Copy the script somewhere on your `PATH`:

```sh
install -m 755 space-find-window ~/.local/bin/space-find-window
```

2. Bind it to a key in `~/.config/hypr/bindings.lua`:

```lua
o.rebind("SUPER + SHIFT + F", "Find a window", "space-find-window")
```

`SUPER + SHIFT + F` opens Omarchy's file manager by default; pick another key to keep it.
