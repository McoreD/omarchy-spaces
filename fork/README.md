# Fork-only companions

Things this fork keeps outside the Rust core, built on `space`'s public primitives (`space current`, `space ls --json`, `space window ls --json`, `space window go`, `space meta`). They are not meant for upstream.

- `bin/space-open-link`: links from other apps open in the space you are in, with a browser profile per space (meta `browser.profile`, `browser.profile_browser`) or for all (`[browser] profile` in `config.toml`). Python 3, standard library only. See [docs/guide/browser.md](../docs/guide/browser.md).

Tests: `python3 -I -m unittest discover -s fork/tests` (a fake `space`, `hyprctl` and browser on PATH, all in a temp folder).

Install: link `fork/bin/space-open-link` into `~/.local/bin`, then run `space-open-link --hook` once.
