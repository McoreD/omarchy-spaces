//! `space browser`: a browser window for the space you are in, in the browser
//! and profile its windows are in. What each space last had is kept in
//! `~/.local/state/omarchy-spaces/browser.json`.

use std::collections::BTreeMap;
use std::process::Command;

use anyhow::Result;

use crate::browser::{ADAPTERS, Browser, SessionFile};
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
            // Without a page, the browser's own new tab: the adapter opens
            // no window at all for an empty list of pages.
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
/// a browser adapter knows, and whose profile is certain: a window whose
/// profile can't be told is passed over for the next most recent, never
/// guessed.
fn recent_browser(clients: &[hypr::Client], space: &str) -> Option<Browser> {
    let mut windows: Vec<&hypr::Client> = clients
        .iter()
        .filter(|client| {
            // As `live.rs` does: a special workspace isn't one of the space's.
            !client.workspace.name.is_empty()
                && !client.workspace.name.starts_with("special:")
                && name::locate(client.workspace.id, &client.workspace.name).space() == space
        })
        .collect();
    // 0 is the window that has focus, 1 the one before it; -1 has never had
    // it, so it goes last.
    windows.sort_by_key(|client| (client.focus < 0, client.focus));
    windows.into_iter().find_map(|client| of_window(client))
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

/// The browser a window is, with its profile and no pages, if an adapter
/// knows it by the session files its process has open: to open another window
/// like its regular ones. One process may run several profiles, so with more
/// than one it is the profile that has a window titled as this one, and only
/// when that is exactly one. `None` when it can't be told: a window of the
/// wrong profile is worse than none.
fn of_window(client: &hypr::Client) -> Option<Browser> {
    let pid = u32::try_from(client.pid).ok()?;
    ADAPTERS.iter().find_map(|adapter| {
        let files: Vec<SessionFile> = adapter
            .session_files(pid)
            .into_iter()
            .filter(|file| file.group == REGULAR)
            .collect();
        if files.is_empty() {
            return None;
        }
        let mut profiles: Vec<(&str, &str)> = files
            .iter()
            .map(|file| (file.name, file.profile.as_str()))
            .collect();
        profiles.sort_unstable();
        profiles.dedup();
        let (name, profile) = match profiles[..] {
            [only] => only,
            _ => {
                let mut titled = profiles.iter().filter(|(_, profile)| {
                    files
                        .iter()
                        .filter(|file| file.profile == *profile)
                        .flat_map(|file| adapter.read_session(file))
                        .any(|noted| is_title_of(&client.title, &noted.title))
                });
                match (titled.next(), titled.next()) {
                    (Some(&one), None) => one,
                    _ => return None,
                }
            }
        };
        Some(Browser {
            name: name.to_string(),
            class: String::new(),
            profile: Some(profile.to_string()),
            app: false,
            urls: Vec::new(),
            tab: 0,
        })
    })
}

/// Whether a window titled `title` shows the page titled `page`: the title is
/// that page's, with at most the browser's name after it (` - Chromium`, which
/// holds no ` - ` itself). A title that only starts with the page's, or an
/// empty page title, tells nothing. The same rule as `Browsers::refresh` and
/// `space-open-link` apply.
fn is_title_of(title: &str, page: &str) -> bool {
    if page.is_empty() {
        return false;
    }
    match title.strip_prefix(page) {
        Some("") => true,
        Some(rest) => rest
            .strip_prefix(" - ")
            .is_some_and(|brand| !brand.contains(" - ")),
        None => false,
    }
}

/// Omarchy's default browser, if an adapter knows it. Its profile is left
/// unnamed, not made `Default`: nothing says which the space should have, and
/// without `--profile-directory` the browser opens the profile it was last
/// used in, as Omarchy's own launcher does. A profile is only named when a
/// window of the space shows it.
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

#[cfg(test)]
mod tests {
    use super::is_title_of;

    #[test]
    fn a_title_is_a_pages_with_at_most_the_browsers_name_after() {
        assert!(is_title_of("beta", "beta"));
        assert!(is_title_of("beta - Google Chrome", "beta"));
        assert!(!is_title_of("beta - more - Google Chrome", "beta"));
        assert!(!is_title_of("beta and more - Google Chrome", "beta"));
        assert!(!is_title_of("anything", ""));
    }
}
