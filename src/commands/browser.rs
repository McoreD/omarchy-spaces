//! `space browser`: a browser window for the space you are in, in the browser
//! and profile its windows are in. What each space last had is kept in
//! `~/.local/state/omarchy-spaces/browser.json`.

use std::collections::BTreeMap;
use std::process::Command;

use anyhow::Result;

use crate::browser::{ADAPTERS, Browser, BrowserAdapter, SessionFile};
use crate::browser_title;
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
    windows
        .into_iter()
        .find_map(|client| of_window(client, clients))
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
/// like its regular ones. Only a regular window of a class the adapter owns
/// counts: a web app's doesn't, and an Incognito or Guest window shows no
/// title of the profile's session. One process may run several profiles, so
/// it is the profile that has a window titled as this one, and only when that
/// is exactly one, also when the process has a single profile: its other
/// windows (Incognito, Guest, another profile's) would be taken for it.
/// `None` when it can't be told: a window of the wrong profile is worse than
/// none.
fn of_window(client: &hypr::Client, clients: &[hypr::Client]) -> Option<Browser> {
    let pid = u32::try_from(client.pid).ok()?;
    ADAPTERS
        .iter()
        .find_map(|adapter| of_window_in(*adapter, pid, client, clients))
}

fn of_window_in(
    adapter: &dyn BrowserAdapter,
    pid: u32,
    client: &hypr::Client,
    clients: &[hypr::Client],
) -> Option<Browser> {
    if !adapter.owns_window_class(&client.class) || adapter.web_app_site(&client.class).is_some() {
        return None;
    }
    let files: Vec<SessionFile> = adapter
        .session_files(pid)
        .into_iter()
        .filter(|file| file.group == REGULAR)
        .collect();
    let mut profiles: Vec<(&str, &str)> = files
        .iter()
        .map(|file| (file.name, file.profile.as_str()))
        .collect();
    profiles.sort_unstable();
    profiles.dedup();
    let mut titled = profiles.iter().filter(|(_, profile)| {
        files
            .iter()
            .filter(|file| file.profile == *profile)
            .flat_map(|file| adapter.read_session(file))
            .any(|noted| is_title_of(&client.class, &client.title, &noted.title))
    });
    let (name, profile) = match (titled.next(), titled.next()) {
        (Some(&one), None) => one,
        _ => return None,
    };
    // As many windows of the process with this title as the session notes
    // with it, or the window could be another's (Incognito, Guest, a web
    // app's) that shows the same page.
    let same = clients
        .iter()
        .filter(|other| other.pid == client.pid && other.title == client.title)
        .count();
    let noted = files
        .iter()
        .filter(|file| file.profile == profile)
        .flat_map(|file| adapter.read_session(file))
        .filter(|noted| is_title_of(&client.class, &client.title, &noted.title))
        .count();
    if same > noted {
        return None;
    }
    Some(Browser {
        name: name.to_string(),
        class: String::new(),
        profile: Some(profile.to_string()),
        app: false,
        urls: Vec::new(),
        tab: 0,
    })
}

/// Whether a window of `class` titled `title` shows the page titled `page`:
/// the title is that page's alone, or with the browser's own brand after it
/// (` - Chromium`), as `browser_title::page_title` knows it. Anything else
/// after the page ("Docs - Work" for "Docs", ` (Incognito)`), a class whose
/// brand isn't known, or an empty page title, tells nothing.
fn is_title_of(class: &str, title: &str, page: &str) -> bool {
    !page.is_empty() && (title == page || browser_title::without_brand(class, title) == Some(page))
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
    use super::*;
    use crate::browser::{ClassPattern, Noted};
    use crate::desktop::Entries;

    #[test]
    fn a_title_is_a_pages_with_at_most_the_browsers_brand_after() {
        let is = |title, page| is_title_of("google-chrome", title, page);
        assert!(is("beta", "beta"));
        assert!(is("beta - Google Chrome", "beta"));
        assert!(!is("beta - more - Google Chrome", "beta"));
        assert!(!is("beta and more - Google Chrome", "beta"));
        assert!(!is("anything", ""));
        // Not the brand: a profile's name, or another browser's.
        assert!(!is("Docs - Work", "Docs"));
        assert!(!is("Docs - Work - Google Chrome", "Docs"));
        assert!(is("Docs - Work - Google Chrome", "Docs - Work"));
        assert!(!is("Docs - Chromium", "Docs"));
        assert!(!is_title_of("unknown", "Docs - Chromium", "Docs"));
    }

    struct Fake {
        profiles: Vec<(&'static str, &'static str)>,
    }

    impl BrowserAdapter for Fake {
        fn owns_browser(&self, name: &str) -> bool {
            name == "google-chrome"
        }
        fn owns_window_class(&self, class: &str) -> bool {
            class == "google-chrome" || class.starts_with("chrome-app.")
        }
        fn session_files(&self, _pid: u32) -> Vec<SessionFile> {
            self.profiles
                .iter()
                .map(|(profile, _)| SessionFile {
                    path: profile.into(),
                    name: "google-chrome",
                    profile: profile.to_string(),
                    group: REGULAR,
                })
                .collect()
        }
        fn read_session(&self, file: &SessionFile) -> Vec<Noted> {
            self.profiles
                .iter()
                .filter(|(profile, _)| *profile == file.profile)
                .map(|(_, title)| Noted {
                    id: 1,
                    browser: Browser {
                        name: "google-chrome".into(),
                        class: String::new(),
                        profile: None,
                        app: false,
                        urls: Vec::new(),
                        tab: 0,
                    },
                    title: title.to_string(),
                })
                .collect()
        }
        fn window_group(&self, _: &crate::browser::Window) -> u8 {
            REGULAR
        }
        fn web_app_site<'a>(&self, class: &'a str) -> Option<&'a str> {
            class.strip_prefix("chrome-app.")
        }
        fn class_pattern(&self, _: &Browser) -> ClassPattern {
            ClassPattern::exact("google-chrome")
        }
        fn browser_command(&self, _: &Browser, _: &Entries) -> Option<Vec<String>> {
            None
        }
        fn opens_itself(&self, _: &Browser) -> bool {
            false
        }
    }

    fn client(class: &str, title: &str) -> hypr::Client {
        serde_json::from_value(serde_json::json!({
            "pid": 7,
            "class": class,
            "title": title,
            "workspace": {"id": 1, "name": "1"},
        }))
        .unwrap()
    }

    fn profile(adapter: &Fake, class: &str, title: &str) -> Option<String> {
        let window = client(class, title);
        of_window_in(adapter, 7, &window, std::slice::from_ref(&window)).and_then(|b| b.profile)
    }

    #[test]
    fn a_web_app_window_takes_no_profile() {
        let one = Fake {
            profiles: vec![("Default", "Docs")],
        };
        assert_eq!(
            profile(&one, "google-chrome", "Docs - Google Chrome"),
            Some("Default".into())
        );
        assert_eq!(
            profile(&one, "chrome-app.docs.example__-Default", "Docs"),
            None
        );
        assert_eq!(profile(&one, "firefox", "Docs - Google Chrome"), None);
    }

    #[test]
    fn a_lone_profile_needs_a_title_of_its_session_too() {
        let one = Fake {
            profiles: vec![("Default", "Docs")],
        };
        // Another profile's or an Incognito window of the same process.
        assert_eq!(profile(&one, "google-chrome", "Mail - Google Chrome"), None);
        assert_eq!(
            profile(&one, "google-chrome", "Docs - Work - Google Chrome"),
            None
        );
        assert_eq!(
            profile(&one, "google-chrome", "Docs - Google Chrome (Incognito)"),
            None
        );
    }

    #[test]
    fn a_new_tab_window_is_the_profile_that_alone_has_one() {
        assert!(is_title_of(
            "google-chrome",
            "New Tab - Google Chrome",
            "New Tab"
        ));
        assert!(is_title_of("Google-Chrome", "Docs - Google Chrome", "Docs"));
        let one = Fake {
            profiles: vec![("Default", "Docs"), ("Profile 1", "New Tab")],
        };
        assert_eq!(
            profile(&one, "google-chrome", "New Tab - Google Chrome"),
            Some("Profile 1".into())
        );
        let both = Fake {
            profiles: vec![("Default", "New Tab"), ("Profile 1", "New Tab")],
        };
        assert_eq!(
            profile(&both, "google-chrome", "New Tab - Google Chrome"),
            None
        );
    }

    #[test]
    fn another_window_of_the_process_with_the_same_title_makes_it_unsure() {
        let one = Fake {
            profiles: vec![("Default", "Docs")],
        };
        let a = client("google-chrome", "Docs - Google Chrome");
        let mut b = client("google-chrome", "Docs - Google Chrome");
        b.address = "0x2".into();
        let both = [a.clone(), b];
        assert!(of_window_in(&one, 7, &a, &both).is_none());
        assert!(of_window_in(&one, 7, &a, std::slice::from_ref(&a)).is_some());
        // A window of another process with that title doesn't count.
        let mut other = client("google-chrome", "Docs - Google Chrome");
        other.pid = 8;
        assert!(of_window_in(&one, 7, &a, &[a.clone(), other]).is_some());
    }

    #[test]
    fn two_profiles_with_the_same_title_are_not_told_apart() {
        let two = Fake {
            profiles: vec![("Default", "Docs"), ("Profile 1", "Docs")],
        };
        assert_eq!(profile(&two, "google-chrome", "Docs - Google Chrome"), None);
        let two = Fake {
            profiles: vec![("Default", "Docs"), ("Profile 1", "Mail")],
        };
        assert_eq!(
            profile(&two, "google-chrome", "Mail - Google Chrome"),
            Some("Profile 1".into())
        );
    }
}
