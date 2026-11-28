//! `space browser`: a browser window for the space you are in, in the browser
//! and profile its windows are in. What each space last had is kept in
//! `~/.local/state/omarchy-spaces/browser.json`.
//!
//! With `space browser --hook` (`hook.rs`) it also opens the links other apps
//! ask for, in the space you are in: as a tab of the space's browser window
//! when it has one, else in a window of its own, whichever space the browser's
//! last window was in.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};

use crate::browser::{self, Browser};
use crate::hypr::{self, Client, Hypr};
use crate::launch;
use crate::live;
use crate::name::{self, HOME};
use crate::paths;
use crate::state;
use crate::terminal::{self, shell_quote};

/// How long to wait for Hyprland to have focused the window a link is to
/// open in.
const FOCUS_WAIT: Duration = Duration::from_secs(1);

/// How long the browser takes to note that its window has focus: Chromium
/// opens a link in the window it last noted as active.
const FOCUS_SETTLE: Duration = Duration::from_millis(250);

/// A window of a browser, with the browsers its process has windows of: one
/// for each profile. Chromium has all its profiles in a process, so with more
/// than one the window's own isn't known.
type Window<'a> = (&'a Client, Vec<Browser>);

/// `space browser [<url>]`: a window of the browser and profile of the space's
/// most recently focused browser window, else of those it last had, else of
/// Omarchy's default browser. A link goes in a tab of that window when the
/// space has one. A link is never dropped: if that can't be done, Omarchy's
/// browser opens it, and if that can't, a notification says so.
pub fn open_browser(url: Option<String>) -> Result<()> {
    let Some(link) = url.as_deref() else {
        // The app launcher's "Browser" is this: a window of the space's, else
        // Omarchy's browser, and a notification if neither opens.
        if let Err(e) = open_in_space(None) {
            eprintln!("space: {e:#}: opening Omarchy's browser");
            if let Err(e) = launch_omarchy(None, &paths::home()) {
                notify(&e);
                return Err(e);
            }
        }
        return Ok(());
    };
    if link.starts_with('-') {
        let e = anyhow!("{link:?} isn't a link");
        notify(&e);
        return Err(e);
    }
    if let Err(e) = open_in_space(Some(link)) {
        eprintln!("space: {e:#}: opening the link with Omarchy's browser");
        if let Err(e) = launch_omarchy(Some(link), &paths::home()) {
            notify(&e);
            return Err(e);
        }
    }
    Ok(())
}

/// Says in a notification that a link wasn't opened, as `omarchy-launch-browser`
/// does of a browser it can't find.
fn notify(error: &anyhow::Error) {
    let _ = Command::new("omarchy-notification-send")
        .args([
            "-u",
            "critical",
            "--app-name",
            "Spaces",
            "Couldn't open a link",
        ])
        .arg(format!("{error:#}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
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
    let windows = browser_windows(&clients, &space, browser::profiles_of);
    let browser = match recent_browser(&windows, had.get(&space)) {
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
    if let (Some(url), Some(browser)) = (url, &browser)
        && let Some(window) = tab_window(&windows, browser)
        && let Some(command) = with_pages(browser, &[url]).tab_command(launcher)
        // Not where the browser would put it, if it isn't there yet: then
        // a window of its own, in the space you are in.
        && focus(&hypr, &window.address).unwrap_or(false)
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
/// focused first, each with its process's browsers. Not those on special
/// workspaces, such as a scratchpad. A process is looked at once.
fn browser_windows<'a>(
    clients: &'a [Client],
    space: &str,
    identify: impl Fn(u32) -> Vec<Browser>,
) -> Vec<Window<'a>> {
    let mut windows: Vec<&Client> = clients
        .iter()
        .filter(|client| {
            client.workspace.id >= 0
                && !client.workspace.name.starts_with("special")
                && name::locate(client.workspace.id, &client.workspace.name).space() == space
        })
        .collect();
    // Windows that never had focus say -1, and go last.
    windows.sort_by_key(|client| u64::try_from(client.focus).unwrap_or(u64::MAX));
    let known: RefCell<HashMap<u32, Vec<Browser>>> = RefCell::new(HashMap::new());
    windows
        .into_iter()
        .filter_map(|client| {
            let pid = u32::try_from(client.pid).ok()?;
            let browsers = known
                .borrow_mut()
                .entry(pid)
                .or_insert_with(|| identify(pid))
                .clone();
            (!browsers.is_empty()).then_some((client, browsers))
        })
        .collect()
}

/// The browser and profile of the space's most recently focused browser
/// window. Of a process with several profiles, the one the space last had if
/// it is among them, else the first.
fn recent_browser(windows: &[Window], had: Option<&Browser>) -> Option<Browser> {
    let (_, browsers) = windows.first()?;
    had.filter(|had| browsers.contains(had))
        .or_else(|| browsers.first())
        .cloned()
}

/// The window to open a link as a tab in: the space's most recently focused
/// regular window of this browser and profile, when it's sure to be that
/// profile's. Not a web app's window, which has no tabs, though the browser's
/// process is the same; nor a floating one or developer tools, which are
/// popups, Picture-in-Picture and the like (a window you float yourself isn't
/// one to take a tab); nor one of a process with more than one profile, for
/// the browser would pick the window of the profile by its own account. `None`
/// when there is none, and the link is to have a window.
fn tab_window<'a>(windows: &[Window<'a>], browser: &Browser) -> Option<&'a Client> {
    windows
        .iter()
        .find(|(client, browsers)| {
            !browser::is_web_app(&client.class)
                && !client.floating
                && !client.title.starts_with("DevTools")
                && matches!(browsers.as_slice(), [only]
                    if only.name == browser.name && only.profile == browser.profile)
        })
        .map(|(client, _)| *client)
}

/// Goes to a window, and waits until the browser has noticed, as it opens a
/// link in the window it last had focus in. Whether it has focus: a window
/// that has it already needs neither.
fn focus(hypr: &Hypr, address: &str) -> Result<bool> {
    let focused = || hypr.active_window_address().ok().flatten();
    if focused().as_deref() == Some(address) {
        return Ok(true);
    }
    hypr.dispatch(&hypr::focus_window(address))?;
    let end = Instant::now() + FOCUS_WAIT;
    while focused().as_deref() != Some(address) {
        if Instant::now() >= end {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(FOCUS_SETTLE);
    Ok(true)
}

/// Omarchy's default browser's desktop entry, `google-chrome.desktop`.
fn default_entry() -> Option<String> {
    let output = Command::new("omarchy-cmd-default-browser").output().ok()?;
    let entry = String::from_utf8(output.stdout).ok()?;
    Some(entry.trim().to_string()).filter(|entry| !entry.is_empty())
}

/// Whether this entry, as the default browser, would hand a link back to
/// `space browser`: it runs `space`, or is Omarchy's own that runs
/// `omarchy-launch-browser`, which has the default browser open it.
fn comes_back(entry: &str) -> bool {
    let program = entry
        .strip_suffix(".desktop")
        .and_then(browser::desktop::program);
    entry == "omarchy-browser.desktop" || program.is_some_and(|program| runs_space(&program))
}

fn runs_space(program: &str) -> bool {
    program == "space" || program.ends_with("/space")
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

/// What opens a page the way Omarchy does, in the real default browser: unless
/// that would come back to us.
fn omarchy_command(url: Option<&str>) -> Result<String> {
    if let Some(entry) = default_entry()
        && comes_back(&entry)
    {
        bail!(
            "Omarchy's default browser is {entry}, which would hand the link back to \
             `space browser`: choose a browser with `omarchy default browser`"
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

    /// What identifies a process: Chrome's is 100, with one profile.
    fn identify(pid: u32) -> Vec<Browser> {
        if pid == 100 {
            vec![chrome("Default")]
        } else {
            Vec::new()
        }
    }

    fn windows<'a>(clients: &'a [Client], space: &str) -> Vec<Window<'a>> {
        browser_windows(clients, space, identify)
    }

    fn address(window: Option<&Client>) -> Option<String> {
        window.map(|client| client.address.clone())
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
            client("0x3", "s1:1", "kitty", 2),
        ];
        let here = windows(&clients, "s1");
        assert!(tab_window(&here, &chrome("Default")).is_none());
        // The browser the space follows can still come from the app's window.
        assert_eq!(here.len(), 1);
        assert!(windows(&clients, "s3").is_empty());
    }

    #[test]
    fn popups_floating_windows_and_scratchpads_take_no_tabs() {
        let mut clients = [
            client("0x1", "s1:1", "google-chrome", 0),
            client("0x2", "s1:1", "google-chrome", 1),
            client("0x3", "special:scratch", "google-chrome", 2),
            client("0x4", "s1:1", "google-chrome", 3),
        ];
        clients[0].floating = true;
        clients[1].title = "DevTools - example.com/".into();
        clients[2].workspace.id = -98;
        let here = windows(&clients, "s1");
        assert_eq!(here.len(), 3, "not the scratchpad's");
        assert_eq!(
            address(tab_window(&here, &chrome("Default"))),
            Some("0x4".into())
        );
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
    fn a_process_with_two_profiles_is_not_told_which_a_window_is() {
        let clients = [
            client("0x1", "s1:1", "google-chrome", 0),
            client("0x2", "s1:2", "google-chrome", 1),
        ];
        let two = |_| vec![chrome("Default"), chrome("Work")];
        let here = browser_windows(&clients, "s1", two);
        // A new window of the space's profile, not a tab of a guessed one.
        assert!(tab_window(&here, &chrome("Work")).is_none());
        assert!(tab_window(&here, &chrome("Default")).is_none());
        assert_eq!(
            recent_browser(&here, Some(&chrome("Work"))),
            Some(chrome("Work"))
        );
        assert_eq!(
            recent_browser(&here, Some(&chrome("Other"))),
            Some(chrome("Default"))
        );
        assert_eq!(recent_browser(&here, None), Some(chrome("Default")));
        assert_eq!(recent_browser(&[], None), None);
    }

    #[test]
    fn a_process_is_looked_at_once() {
        let clients = [
            client("0x1", "s1:1", "google-chrome", 0),
            client("0x2", "s1:2", "google-chrome", 1),
            client("0x3", "s1:2", "kitty", 2),
        ];
        let looked = std::cell::Cell::new(0);
        let here = browser_windows(&clients, "s1", |pid| {
            looked.set(looked.get() + 1);
            identify(pid)
        });
        assert_eq!(
            (here.len(), looked.get()),
            (2, 2),
            "two processes, three windows"
        );
    }

    #[test]
    fn home_is_a_space_like_the_others() {
        let clients = [client("0x1", "2", "google-chrome", 0)];
        assert_eq!(windows(&clients, HOME).len(), 1);
        assert!(windows(&clients, "s1").is_empty());
    }

    #[test]
    fn never_opens_links_with_what_hands_them_back() {
        assert!(comes_back("omarchy-browser.desktop"));
        for program in ["space", "/home/m/.local/bin/space"] {
            assert!(runs_space(program));
        }
        for program in ["google-chrome-stable", "/usr/bin/aspace", "spacex"] {
            assert!(!runs_space(program));
        }
        // No such entry here: it runs nothing.
        assert!(!comes_back("no-such-browser-here.desktop"));
    }
}
