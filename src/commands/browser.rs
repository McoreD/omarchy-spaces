//! `space browser`: a browser window for the space you are in, in the browser
//! and profile its windows are in. What each space last had is kept in
//! `~/.local/state/omarchy-spaces/browser.json`.

use std::collections::BTreeMap;
use std::process::Command;

use anyhow::Result;

use crate::browser::{ADAPTERS, Browser};
use crate::desktop;
use crate::hypr::{self, Hypr};
use crate::launch;
use crate::live;
use crate::name::{self, HOME};
use crate::paths;
use crate::state;
use crate::terminal::{self, shell_quote};

/// `space browser [<url>]`: a window of the browser and profile of the space's
/// most recently focused browser window, else of those it last had, else of
/// Omarchy's default browser.
pub fn open_browser(url: Option<String>) -> Result<()> {
    let hypr = Hypr::from_env()?;
    let (dir, space) = live::caller_folder(&hypr)?;
    let space = space.unwrap_or_else(|| HOME.to_string());

    let file = paths::state_dir().join("browser.json");
    let mut had: BTreeMap<String, Browser> =
        serde_json::from_str(&state::read_optional(&file)?).unwrap_or_default();
    let browser = match recent_browser(&hypr.clients()?, &space) {
        Some(browser) => {
            if had.get(&space) != Some(&browser) {
                had.insert(space, browser.clone());
                state::write_atomic(&file, &serde_json::to_string_pretty(&had)?)?;
            }
            Some(browser)
        }
        None => had.get(&space).cloned().or_else(default_browser),
    };

    let launcher = launch::app_launcher();
    let command = browser
        .map(|browser| Browser {
            // Without a page, the browser's own new tab: its adapter opens
            // none of nothing.
            urls: vec![url.clone().unwrap_or_else(|| NEW_TAB.into())],
            ..browser
        })
        .and_then(|browser| browser_argv(&browser))
        .map(|argv| {
            let argv: Vec<String> = argv.iter().map(|arg| shell_quote(arg)).collect();
            format!("{launcher} {}", argv.join(" "))
        })
        .unwrap_or_else(|| {
            let url = url.as_deref().map(shell_quote).unwrap_or_default();
            format!("{launcher} omarchy-launch-browser {url}")
        });
    terminal::launch(&command, &dir)
}

/// The browser and profile of the space's most recently focused window that
/// a browser adapter knows.
fn recent_browser(clients: &[hypr::Client], space: &str) -> Option<Browser> {
    let mut windows: Vec<&hypr::Client> = clients
        .iter()
        .filter(|client| name::locate(client.workspace.id, &client.workspace.name).space() == space)
        .collect();
    windows.sort_by_key(|client| client.focus);
    windows
        .iter()
        .filter_map(|client| u32::try_from(client.pid).ok())
        .find_map(of_process)
}

/// The page a new window opens on when no page was asked for.
const NEW_TAB: &str = "chrome://newtab/";

/// The group of a browser's regular windows, which have tabs (the adapters'
/// `window_group`).
const REGULAR: u8 = 0;

/// The command `argv` that opens a window of `browser`, by the adapter that
/// knows it.
fn browser_argv(browser: &Browser) -> Option<Vec<String>> {
    let adapter = ADAPTERS.iter().find(|a| a.owns_browser(&browser.name))?;
    adapter.browser_command(browser, &desktop::Entries::load())
}

/// The browser a process is, with its profile and no pages, if an adapter
/// knows it by the session files it has open: to open another window like
/// its regular ones.
fn of_process(pid: u32) -> Option<Browser> {
    ADAPTERS.iter().find_map(|adapter| {
        let file = adapter
            .session_files(pid)
            .into_iter()
            .find(|file| file.group == REGULAR)?;
        Some(Browser {
            name: file.name.to_string(),
            class: String::new(),
            profile: Some(file.profile),
            app: false,
            urls: Vec::new(),
            tab: 0,
        })
    })
}

/// Omarchy's default browser, in its default profile, if an adapter knows it.
fn default_browser() -> Option<Browser> {
    let output = Command::new("omarchy-cmd-default-browser").output().ok()?;
    let entry = String::from_utf8(output.stdout).ok()?;
    let name = entry.trim().strip_suffix(".desktop")?;
    ADAPTERS
        .iter()
        .any(|a| a.owns_browser(name))
        .then(|| Browser {
            name: name.to_string(),
            class: String::new(),
            profile: None,
            app: false,
            urls: Vec::new(),
            tab: 0,
        })
}
