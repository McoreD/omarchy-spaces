//! `space browser`: a browser window for the space you are in, in the browser
//! and profile its windows are in. What each space last had is kept in
//! `~/.local/state/omarchy-spaces/browser.json`.
//!
//! Set as the handler of links (`space-browser.desktop`), it opens a link in
//! the space you are in: as a tab of the space's browser window when it has
//! one, else in a window of its own, whichever space the browser's last
//! window was in.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use crate::browser::{self, Browser};
use crate::hypr::{self, Client, Hypr};
use crate::launch;
use crate::live;
use crate::name::{self, HOME};
use crate::paths;
use crate::state;
use crate::terminal::{self, shell_quote};

/// The desktop entries that would hand a link back to `space browser`, one way
/// or another. As Omarchy's default browser, either would have its launcher run
/// `space browser`, which runs it.
const COMES_BACK: &[&str] = &["space-browser.desktop", "omarchy-browser.desktop"];

/// How long to wait for Hyprland to have focused the window a link is to
/// open in.
const FOCUS_WAIT: Duration = Duration::from_secs(1);

/// How long the browser takes to note that its window has focus: Chromium
/// opens a link in the window it last noted as active.
const FOCUS_SETTLE: Duration = Duration::from_millis(250);

/// `space browser [<url>]`: a window of the browser and profile of the space's
/// most recently focused browser window, else of those it last had, else of
/// Omarchy's default browser. A link goes in a tab of that window when the
/// space has one. If that can't be done, a link is still opened, by Omarchy's
/// browser.
pub fn open_browser(url: Option<String>) -> Result<()> {
    if let Some(url) = &url
        && url.starts_with('-')
    {
        bail!("{url:?} isn't a link");
    }
    match open_in_space(url.as_deref()) {
        Err(e) if url.is_some() => {
            eprintln!("space: {e:#}: opening the link with Omarchy's browser");
            launch_omarchy(url.as_deref(), &paths::home())
        }
        result => result,
    }
}

fn open_in_space(url: Option<&str>) -> Result<()> {
    let hypr = Hypr::from_env()?;
    // A link comes from another app, whose window tells the space it's in.
    let (dir, space) = match url {
        Some(_) => live::app_caller_folder(&hypr)?,
        None => live::caller_folder(&hypr)?,
    };
    let space = space.unwrap_or_else(|| HOME.to_string());

    let file = paths::state_dir().join("browser.json");
    let mut had: BTreeMap<String, Browser> =
        serde_json::from_str(&state::read_optional(&file)?).unwrap_or_default();
    let clients = hypr.clients()?;
    let windows = browser_windows(&clients, &space, browser::of_process);
    let browser = match windows.first() {
        Some((_, browser)) => {
            if had.get(&space) != Some(browser) {
                had.insert(space, browser.clone());
                state::write_atomic(&file, &serde_json::to_string_pretty(&had)?)?;
            }
            Some(browser.clone())
        }
        None => had.get(&space).cloned().or_else(default_browser),
    };

    let launcher = launch::app_launcher();
    if let (Some(url), Some(browser)) = (url, &browser)
        && let Some(window) = tab_window(&windows, browser)
        && let Some(command) = with_pages(browser, &[url]).tab_command(launcher)
        && focus(&hypr, &window.address).is_ok()
    {
        return terminal::launch(&command, &dir);
    }

    let command = match browser
        .map(|browser| with_pages(&browser, url.as_slice()))
        .and_then(|browser| browser.command(launcher))
    {
        Some(command) => command,
        None => omarchy_command(url)?,
    };
    terminal::launch(&command, &dir)
}

fn with_pages(browser: &Browser, urls: &[&str]) -> Browser {
    Browser {
        urls: urls.iter().map(|url| url.to_string()).collect(),
        tab: 0,
        ..browser.clone()
    }
}

/// The space's windows of a browser an adapter knows, the most recently
/// focused first, each with its browser and profile.
fn browser_windows<'a>(
    clients: &'a [Client],
    space: &str,
    identify: impl Fn(u32) -> Option<Browser>,
) -> Vec<(&'a Client, Browser)> {
    let mut windows: Vec<&Client> = clients
        .iter()
        .filter(|client| name::locate(client.workspace.id, &client.workspace.name).space() == space)
        .collect();
    // Windows that never had focus say -1, and go last.
    windows.sort_by_key(|client| u64::try_from(client.focus).unwrap_or(u64::MAX));
    windows
        .into_iter()
        .filter_map(|client| {
            let browser = identify(u32::try_from(client.pid).ok()?)?;
            Some((client, browser))
        })
        .collect()
}

/// The window to open a link as a tab in: the space's most recently focused
/// regular window of this browser and profile. A web app's window has no tabs,
/// though the browser's process is the same. `None` when there is none, and
/// the link is to have a window.
fn tab_window<'a>(windows: &[(&'a Client, Browser)], browser: &Browser) -> Option<&'a Client> {
    windows
        .iter()
        .find(|(client, other)| {
            !browser::is_web_app(&client.class)
                && other.name == browser.name
                && other.profile == browser.profile
        })
        .map(|(client, _)| *client)
}

/// Goes to a window, and waits until the browser has noticed, as it opens a
/// link in the window it last had focus in. A window that has focus already
/// needs neither.
fn focus(hypr: &Hypr, address: &str) -> Result<()> {
    let focused = || hypr.active_window_address().ok().flatten();
    if focused().as_deref() == Some(address) {
        return Ok(());
    }
    hypr.dispatch(&hypr::focus_window(address))?;
    let end = Instant::now() + FOCUS_WAIT;
    while focused().as_deref() != Some(address) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(FOCUS_SETTLE);
    Ok(())
}

/// Omarchy's default browser's desktop entry, `google-chrome.desktop`.
fn default_entry() -> Option<String> {
    let output = Command::new("omarchy-cmd-default-browser").output().ok()?;
    let entry = String::from_utf8(output.stdout).ok()?;
    Some(entry.trim().to_string()).filter(|entry| !entry.is_empty())
}

/// Whether this entry, as the default browser, hands what it opens back to us.
fn comes_back(entry: &str) -> bool {
    COMES_BACK.contains(&entry)
}

/// Omarchy's default browser, in its default profile, if an adapter knows it.
fn default_browser() -> Option<Browser> {
    let entry = default_entry()?;
    let name = entry.strip_suffix(".desktop")?;
    browser::known(name).then(|| Browser {
        name: name.to_string(),
        class: String::new(),
        profile: None,
        app: false,
        urls: Vec::new(),
        tab: 0,
    })
}

/// What opens a page the way Omarchy does, unless that comes back to us.
fn omarchy_command(url: Option<&str>) -> Result<String> {
    if let Some(entry) = default_entry()
        && comes_back(&entry)
    {
        bail!(
            "Omarchy's default browser is {entry}, which opens links with `space browser`: \
             choose a browser with `omarchy default browser`"
        );
    }
    let url = url.map(shell_quote).unwrap_or_default();
    Ok(format!(
        "{} omarchy-launch-browser {url}",
        launch::app_launcher()
    ))
}

fn launch_omarchy(url: Option<&str>, dir: &Path) -> Result<()> {
    terminal::launch(&omarchy_command(url)?, dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client(address: &str, workspace: &str, class: &str, focus: i64) -> Client {
        serde_json::from_value(serde_json::json!({
            "address": address,
            // Kitty's own process; the browser's otherwise, web apps too.
            "pid": if class == "kitty" { 200 } else { 100 },
            "class": class,
            "focusHistoryID": focus,
            "workspace": { "id": 5, "name": workspace },
        }))
        .unwrap()
    }

    fn chrome(profile: &str) -> Browser {
        Browser {
            name: "google-chrome".into(),
            class: String::new(),
            profile: Some(profile.into()),
            app: false,
            urls: Vec::new(),
            tab: 0,
        }
    }

    /// What identifies a process: Chrome's is 100.
    fn identify(pid: u32) -> Option<Browser> {
        (pid == 100).then(|| chrome("Default"))
    }

    fn windows<'a>(clients: &'a [Client], space: &str) -> Vec<(&'a Client, Browser)> {
        browser_windows(clients, space, identify)
    }

    #[test]
    fn a_link_is_a_tab_in_the_most_recent_window_of_the_space() {
        let clients = [
            client("0x1", "s1:1", "kitty", 0),
            client("0x2", "s1:2", "google-chrome", 3),
            client("0x3", "s1:1", "google-chrome", 1),
            client("0x4", "s2:1", "google-chrome", 0),
            client("0x5", "s1:3", "google-chrome", -1),
        ];
        let windows = windows(&clients, "s1");
        let address = |window: Option<&Client>| window.map(|c| c.address.clone());
        // Of its tab, or another of the space, the one used last; never
        // another space's; one that never had focus last.
        assert_eq!(
            address(tab_window(&windows, &chrome("Default"))),
            Some("0x3".into())
        );
        assert_eq!(windows.len(), 3, "not the terminal");
        assert_eq!(windows.last().unwrap().0.address, "0x5");
    }

    #[test]
    fn a_link_gets_a_window_when_the_space_has_no_regular_one() {
        let clients = [
            // A web app's: the same process, with no tabs.
            client("0x1", "s1:1", "chrome-app.hey.com__-Default", 0),
            // Another space's.
            client("0x2", "s2:1", "google-chrome", 1),
            // Not a browser: nothing identifies it.
            client("0x3", "s1:1", "kitty", 2),
        ];
        let here = windows(&clients, "s1");
        assert!(tab_window(&here, &chrome("Default")).is_none());
        // The browser the space follows can still come from the app's window.
        assert_eq!(here.len(), 1);
        assert!(windows(&clients, "s3").is_empty());
    }

    #[test]
    fn a_link_stays_in_the_profile_the_space_follows() {
        let clients = [client("0x1", "s1:1", "google-chrome", 0)];
        let here = windows(&clients, "s1");
        assert!(tab_window(&here, &chrome("Default")).is_some());
        assert!(tab_window(&here, &chrome("Profile 1")).is_none());
        let mut firefox = chrome("Default");
        firefox.name = "firefox".into();
        assert!(tab_window(&here, &firefox).is_none());
    }

    #[test]
    fn home_is_a_space_like_the_others() {
        let clients = [client("0x1", "2", "google-chrome", 0)];
        assert_eq!(windows(&clients, HOME).len(), 1);
        assert!(windows(&clients, "s1").is_empty());
    }

    #[test]
    fn never_opens_links_with_what_opens_them_with_us() {
        for entry in ["space-browser.desktop", "omarchy-browser.desktop"] {
            assert!(comes_back(entry));
        }
        for entry in ["google-chrome.desktop", "firefox.desktop", ""] {
            assert!(!comes_back(entry));
        }
    }
}
