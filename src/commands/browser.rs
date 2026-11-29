//! `space browser`: a browser window for the space you are in, in the browser
//! and profile its windows are in. What each space last had is kept in
//! `~/.local/state/omarchy-spaces/browser.json`.
//!
//! With `space browser --hook` (`hook.rs`) it also opens the links other apps
//! ask for, in the space you are in: as a tab of the space's browser window
//! when it has one, else in a window of its own, whichever space the browser's
//! last window was in.
//!
//! A profile can be chosen for it: one for a space (`space browser --profile`,
//! its menu in the sidebar), else one for all (`[browser] profile`). A chosen
//! profile is the one links open in, whatever profile the space's windows are
//! in, and only with a Chromium-family default browser, which has profiles to
//! read (`browser::profiles_of`).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};

use crate::browser::profiles::{self, Profile};
use crate::browser::{self, Browser};
use crate::config::{AUTO, Config};
use crate::hypr::{self, Client, Hypr};
use crate::launch;
use crate::live;
use crate::name::{self, HOME};
use crate::paths;
use crate::settings::Opt;
use crate::spaces::Store;
use crate::state;
use crate::terminal::{self, shell_quote};

/// How long to wait for Hyprland to have focused the window a link is to
/// open in.
const FOCUS_WAIT: Duration = Duration::from_secs(1);

/// How long the browser takes to note that its window has focus: Chromium
/// opens a link in the window it last noted as active.
const FOCUS_SETTLE: Duration = Duration::from_millis(250);

/// A window of a browser: its process's browser, and its profile if that is
/// known. Chromium has all its profiles in a process, so the window's own is
/// told by its title (`Known::profile_of`), which the session files lag
/// behind: a title they don't have yet says nothing.
struct Window<'a> {
    client: &'a Client,
    /// The browser, with no profile, of its process.
    browser: Browser,
    /// With its profile, when sure.
    known: Option<Browser>,
}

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
    say("Couldn't open a link", &format!("{error:#}"));
}

fn say(title: &str, body: &str) {
    let _ = Command::new("omarchy-notification-send")
        .args(["-u", "critical", "--app-name", "Spaces", title])
        .arg(body)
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
    let windows = browser_windows(&clients, &space, browser::known_process);
    let default_entry_cell = std::cell::OnceCell::new();
    let get_default_entry = || default_entry_cell.get_or_init(default_entry).as_deref();
    let outcome = chosen_profile(&space, get_default_entry);
    let chosen_profile_info = match &outcome {
        ProfileOutcome::Use(browser) => browser
            .profile
            .as_ref()
            .map(|folder| (browser.name.clone(), folder.clone())),
        ProfileOutcome::Automatic { .. } => None,
    };
    let browser = match outcome {
        // The profile chosen, in the default browser: a tab of its window in
        // this space if one is positively of it, else a window of its own.
        ProfileOutcome::Use(browser) => Some(browser),
        ProfileOutcome::Automatic { skip_had } => {
            let remembered = filter_remembered(had.get(&space), skip_had.as_ref());
            match recent_browser(&windows, remembered) {
                Some(browser) => {
                    // What it is sure of only: not to forget a profile for want of one.
                    if browser.profile.is_some() && had.get(&space) != Some(&browser) {
                        had.insert(space, browser.clone());
                        state::write_atomic(&file, &serde_json::to_string_pretty(&had)?)?;
                    }
                    Some(browser)
                }
                None => remembered
                    .cloned()
                    .or_else(|| default_browser_from_entry(get_default_entry())),
            }
        }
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
        None => {
            if let Some((name, folder)) = chosen_profile_info {
                let (title, body) = unapplied_notification(&name, &folder);
                say(title, &body);
            }
            omarchy_command_with(url, get_default_entry())?
        }
    };
    terminal::launch(&command, &dir)
}

/// Drops a remembered `browser.json` entry when it points at a chosen profile
/// that was deleted (or a browser whose `Local State` couldn't be read), so
/// falling back to Automatic never relaunches and recreates a deleted profile.
fn filter_remembered<'a>(
    had: Option<&'a Browser>,
    skip: Option<&(String, Option<String>)>,
) -> Option<&'a Browser> {
    had.filter(|b| match skip {
        Some((browser, Some(folder))) => {
            !(b.name == *browser && b.profile.as_deref() == Some(folder.as_str()))
        }
        Some((browser, None)) => b.name != *browser,
        None => true,
    })
}

/// A window of the browser in the profile of this folder, with nothing in it.
fn profile_browser(name: &str, folder: &str) -> Browser {
    Browser {
        name: name.to_string(),
        class: String::new(),
        profile: Some(folder.to_string()),
        app: false,
        urls: Vec::new(),
        tab: 0,
    }
}

/// What Spaces knows of Omarchy's default browser's profiles right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefaultProfiles {
    /// Not a Chromium-family browser whose profiles Spaces can read.
    Unsupported,
    /// A Chromium-family browser, with the profiles its `Local State` lists.
    Available {
        browser: String,
        profiles: Vec<Profile>,
    },
    /// A Chromium-family browser whose `Local State` couldn't be read.
    Unreadable { browser: String },
}

impl DefaultProfiles {
    /// The Chromium-family default browser's desktop entry name, if one is default.
    pub fn browser(&self) -> Option<&str> {
        match self {
            DefaultProfiles::Unsupported => None,
            DefaultProfiles::Available { browser, .. }
            | DefaultProfiles::Unreadable { browser } => Some(browser.as_str()),
        }
    }
}

/// Where a chosen browser profile came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Space,
    Global,
}

/// A stored browser profile choice: its value (expected to be a folder) and
/// which browser it belongs to (`None` for old/bare entries).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Choice<'a> {
    folder: &'a str,
    browser: Option<&'a str>,
}

/// What a link is to be opened in, by what is chosen and what there is.
#[derive(Debug, PartialEq, Eq)]
enum Chosen {
    /// The profile the space's windows are in, as it has always been.
    Automatic,
    /// The folder of a profile of the browser.
    Profile(String),
    /// A profile that is chosen and isn't there any more.
    Missing { folder: String, source: Source },
    /// A profile written by display name instead of its folder name.
    ByName {
        name: String,
        folders: Vec<String>,
        source: Source,
    },
    /// A Chromium default browser's `Local State` couldn't be read while a
    /// profile was chosen for it.
    Unreadable { folder: String, source: Source },
}

enum ProfileOutcome {
    Use(Browser),
    Automatic {
        skip_had: Option<(String, Option<String>)>,
    },
}

/// The profile for a link: the space's own, else the one for all, else
/// Automatic. A space override recorded for a different browser than the
/// current default is ignored and falls through to a valid global choice, and
/// then to Automatic, so links never open in the wrong account.
fn choose(space: Option<Choice>, all: Option<Choice>, current: &DefaultProfiles) -> Chosen {
    let Some(current_browser) = current.browser() else {
        return Chosen::Automatic;
    };
    let matches_browser = |c: &Choice| c.browser.is_none_or(|b| b == current_browser);
    let Some((source, wanted)) = space
        .filter(matches_browser)
        .map(|c| (Source::Space, c))
        .or_else(|| all.filter(matches_browser).map(|c| (Source::Global, c)))
    else {
        return Chosen::Automatic;
    };
    match current {
        DefaultProfiles::Unsupported => Chosen::Automatic,
        DefaultProfiles::Unreadable { .. } => Chosen::Unreadable {
            folder: wanted.folder.to_string(),
            source,
        },
        DefaultProfiles::Available { profiles, .. } => {
            if profiles.iter().any(|p| p.folder == wanted.folder) {
                return Chosen::Profile(wanted.folder.to_string());
            }
            let folders: Vec<String> = profiles
                .iter()
                .filter(|p| !wanted.folder.is_empty() && p.name.eq_ignore_ascii_case(wanted.folder))
                .map(|p| p.folder.clone())
                .collect();
            if !folders.is_empty() {
                return Chosen::ByName {
                    name: wanted.folder.to_string(),
                    folders,
                    source,
                };
            }
            Chosen::Missing {
                folder: wanted.folder.to_string(),
                source,
            }
        }
    }
}

fn where_to_fix(source: Source) -> &'static str {
    match source {
        Source::Space => "the space's menu or with `space browser --profile`",
        Source::Global => "Spaces' settings",
    }
}

fn missing_notification(browser: &str, folder: &str, source: Source) -> (&'static str, String) {
    (
        "A browser profile is gone",
        format!(
            "The profile '{folder}' of {browser} isn't there any more, so links open as they did before it was chosen. Choose another in {}.",
            where_to_fix(source)
        ),
    )
}

fn by_name_notification(
    browser: &str,
    name: &str,
    folders: &[String],
    source: Source,
) -> (&'static str, String) {
    (
        "Browser profile must be a folder name",
        format!(
            "'{name}' is a profile name of {browser}, not its folder ({}), so links open as they did before it was chosen. Use the folder name in {}.",
            folders.join(", "),
            where_to_fix(source)
        ),
    )
}

fn unreadable_notification(browser: &str, folder: &str, source: Source) -> (&'static str, String) {
    (
        "Couldn't read browser profiles",
        format!(
            "Spaces couldn't read {browser}'s profiles (Local State), so links can't use the chosen profile '{folder}'. Check {browser} or change it in {}.",
            where_to_fix(source)
        ),
    )
}

fn unapplied_notification(browser: &str, folder: &str) -> (&'static str, String) {
    (
        "Couldn't open in chosen profile",
        format!(
            "Spaces couldn't open this link directly in {browser}'s profile '{folder}', so it fell back to Omarchy's default browser."
        ),
    )
}

/// The default browser's name and the folder of the profile chosen for this
/// space, if one is and it exists. A profile that doesn't exist, was written by
/// display name, or couldn't be verified because `Local State` is unreadable is
/// told of in a notification, once until resolved.
fn chosen_profile<'a>(
    space: &str,
    default_entry: impl FnOnce() -> Option<&'a str>,
) -> ProfileOutcome {
    let state = paths::state_dir();
    let own = Store::load(&state).ok().and_then(|store| {
        let entry = store.get(space)?;
        let folder = entry.browser_profile.clone()?;
        Some((folder, entry.browser_profile_browser.clone()))
    });
    let config = Config::load_or_default();
    let global = config.browser_profile().map(|folder| {
        (
            folder.to_string(),
            config.browser_profile_browser().map(str::to_string),
        )
    });
    // Nothing chosen: nothing to look up.
    if own.is_none() && global.is_none() {
        return ProfileOutcome::Automatic { skip_had: None };
    }
    let current = default_profiles_from_entry(default_entry());
    let own_ref = own.as_ref().map(|(folder, browser)| Choice {
        folder,
        browser: browser.as_deref(),
    });
    let global_ref = global.as_ref().map(|(folder, browser)| Choice {
        folder,
        browser: browser.as_deref(),
    });
    let chosen = choose(own_ref, global_ref, &current);
    let note_file = state.join("browser-profile-missing");
    match (&current, chosen) {
        (DefaultProfiles::Available { browser, profiles }, Chosen::Profile(folder)) => {
            clear_unreadable_marker(&note_file, browser);
            note_missing(&note_file, None, profiles, |_| {});
            ProfileOutcome::Use(profile_browser(browser, &folder))
        }
        (DefaultProfiles::Available { browser, profiles }, Chosen::Missing { folder, source }) => {
            clear_unreadable_marker(&note_file, browser);
            note_missing(&note_file, Some(&folder), profiles, |folder| {
                let (title, body) = missing_notification(browser, folder, source);
                say(title, &body);
            });
            ProfileOutcome::Automatic {
                skip_had: Some((browser.clone(), Some(folder))),
            }
        }
        (
            DefaultProfiles::Available { browser, profiles },
            Chosen::ByName {
                name,
                folders,
                source,
            },
        ) => {
            clear_unreadable_marker(&note_file, browser);
            let marker = format!("name:{name}");
            note_missing(&note_file, Some(&marker), profiles, |_| {
                let (title, body) = by_name_notification(browser, &name, &folders, source);
                say(title, &body);
            });
            ProfileOutcome::Automatic { skip_had: None }
        }
        (DefaultProfiles::Available { browser, profiles }, Chosen::Automatic) => {
            clear_unreadable_marker(&note_file, browser);
            note_missing(&note_file, None, profiles, |_| {});
            ProfileOutcome::Automatic { skip_had: None }
        }
        (DefaultProfiles::Unreadable { browser }, Chosen::Unreadable { folder, source }) => {
            let marker = format!("unreadable:{browser}");
            note_missing(&note_file, Some(&marker), &[], |_| {
                let (title, body) = unreadable_notification(browser, &folder, source);
                say(title, &body);
            });
            ProfileOutcome::Automatic {
                skip_had: Some((browser.clone(), None)),
            }
        }
        _ => ProfileOutcome::Automatic { skip_had: None },
    }
}

fn clear_unreadable_marker(file: &Path, browser: &str) {
    let marker = format!("unreadable:{browser}");
    let text = state::read_optional(file).unwrap_or_default();
    let kept: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && *line != marker)
        .collect();
    if kept.len() != text.lines().filter(|l| !l.trim().is_empty()).count() {
        let _ = state::write_atomic(file, &kept.join("\n"));
    }
}

/// Tells in a notification of a chosen profile that is gone (or written by
/// name), once for each until that specific profile resolves in `profiles`.
/// `file` holds the markers told of, a line each: one is dropped only when
/// `profiles` now has that folder, so alternating spaces never clear another
/// space's marker or repeat notifications.
fn note_missing(file: &Path, missing: Option<&str>, profiles: &[Profile], tell: impl FnOnce(&str)) {
    let text = state::read_optional(file).unwrap_or_default();
    let mut told: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let before = told.len();
    told.retain(|entry| {
        let folder = entry.strip_prefix("name:").unwrap_or(entry);
        !profiles.iter().any(|p| p.folder == folder)
    });
    let mut changed = told.len() != before;
    if let Some(folder) = missing
        && !told.contains(&folder)
    {
        tell(folder);
        told.push(folder);
        changed = true;
    }
    if changed {
        let _ = state::write_atomic(file, &told.join("\n"));
    }
}

/// Omarchy's default browser's profiles from a desktop entry name.
pub fn default_profiles_from_entry(entry: Option<&str>) -> DefaultProfiles {
    let Some(name) = entry.and_then(|e| e.strip_suffix(".desktop")) else {
        return DefaultProfiles::Unsupported;
    };
    match browser::profiles_of(name) {
        browser::BrowserProfiles::Unsupported => DefaultProfiles::Unsupported,
        browser::BrowserProfiles::Available(profiles) => DefaultProfiles::Available {
            browser: name.to_string(),
            profiles,
        },
        browser::BrowserProfiles::Unreadable => DefaultProfiles::Unreadable {
            browser: name.to_string(),
        },
    }
}

/// Omarchy's default browser, if it has profiles to read, with its profiles.
pub fn default_profiles() -> DefaultProfiles {
    default_profiles_from_entry(default_entry().as_deref())
}

/// The options of `[browser] profile` from a loaded [`DefaultProfiles`].
pub fn profile_options_from(state: &DefaultProfiles) -> Vec<Opt> {
    let mut options = vec![Opt {
        value: AUTO.to_string(),
        label: "Automatic".to_string(),
        icon: String::new(),
        available: true,
        group: String::new(),
    }];
    if let DefaultProfiles::Available { profiles, .. } = state {
        options.extend(
            profiles::labels(profiles)
                .into_iter()
                .map(|(folder, label)| Opt {
                    value: folder,
                    label,
                    icon: String::new(),
                    available: true,
                    group: String::new(),
                }),
        );
    }
    options
}

/// The options of `[browser] profile`: Automatic, and each profile of the
/// default browser by its folder, named as the browser does.
pub fn profile_options() -> Vec<Opt> {
    profile_options_from(&default_profiles())
}

/// The `(browser, folder)` of the profile a word names, a name or a folder,
/// from a loaded [`DefaultProfiles`].
pub fn pick_profile_from(state: &DefaultProfiles, word: &str) -> Result<(String, String)> {
    match state {
        DefaultProfiles::Available { browser, profiles } => {
            profiles::resolve(profiles, word).map(|folder| (browser.clone(), folder))
        }
        DefaultProfiles::Unreadable { browser } => {
            bail!("couldn't read {browser}'s profiles from Local State")
        }
        DefaultProfiles::Unsupported => bail!(
            "Omarchy's default browser isn't one whose profiles Spaces can read (Chrome, Chromium, Brave or Edge)"
        ),
    }
}

/// Formats a profile's label with its folder in brackets without duplicating
/// the folder when the label already is the folder or ends with `(<folder>)`.
fn display_profile(label: &str, folder: &str) -> String {
    if label == folder || label.ends_with(&format!("({folder})")) {
        label.to_string()
    } else {
        format!("{label} ({folder})")
    }
}

struct PickedProfile {
    browser: String,
    folder: String,
    display: String,
}

fn resolve_profile_in(state: &DefaultProfiles, word: &str) -> Result<PickedProfile> {
    let (browser, folder) = pick_profile_from(state, word)?;
    let display = match state {
        DefaultProfiles::Available { profiles, .. } => profiles::labels(profiles)
            .into_iter()
            .find(|(f, _)| *f == folder)
            .map_or_else(
                || folder.clone(),
                |(_, label)| display_profile(&label, &folder),
            ),
        _ => folder.clone(),
    };
    Ok(PickedProfile {
        browser,
        folder,
        display,
    })
}

/// `space browser --profile <folder or name | default> [--space <space>]`:
/// has links of a space (the caller's or active one by default) open in this
/// profile, instead of the one it follows. `default` takes the choice off,
/// leaving what `[browser] profile` says. A word that is a folder or a name is
/// a profile, whatever its case: `Default` is the profile of that name, and
/// `default` the word.
pub fn set_profile(profile: String, target: Option<String>) -> Result<()> {
    // Resolve the profile before taking the spaces lock so spawning
    // `omarchy-cmd-default-browser` and reading `Local State` never hold it.
    let chosen = if profile == "default" {
        None
    } else {
        Some(resolve_profile_in(&default_profiles(), &profile)?)
    };
    let hypr = Hypr::from_env()?;
    let (mut store, rows, seen) = live::lock_rows(Some(&hypr))?;
    let id = super::target_space(target, &rows, seen.as_ref())?;
    let entry = store.entry(&id);
    match &chosen {
        Some(picked) => {
            entry.browser_profile = Some(picked.folder.clone());
            entry.browser_profile_browser = Some(picked.browser.clone());
        }
        None => {
            entry.browser_profile = None;
            entry.browser_profile_browser = None;
        }
    }
    store.save()?;
    drop(store);
    match chosen {
        Some(picked) => println!("Links in {id} open in the profile {}", picked.display),
        None => println!("Links in {id} open in the default profile again"),
    }
    Ok(())
}

fn with_pages(browser: &Browser, urls: &[&str]) -> Browser {
    Browser {
        urls: urls.iter().map(|url| url.to_string()).collect(),
        tab: 0,
        ..browser.clone()
    }
}

/// The space's windows of a browser an adapter knows, the most recently
/// focused first. Not those on special workspaces, such as a scratchpad. A
/// process is looked at once.
fn browser_windows<'a>(
    clients: &'a [Client],
    space: &str,
    identify: impl Fn(u32) -> browser::Known,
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
    let mut processes: HashMap<u32, browser::Known> = HashMap::new();
    windows
        .into_iter()
        .filter_map(|client| {
            let pid = u32::try_from(client.pid).ok()?;
            let process = processes.entry(pid).or_insert_with(|| identify(pid));
            let first = process.profiles().first()?;
            let same = clients
                .iter()
                .filter(|c| c.pid == client.pid && c.title == client.title)
                .count();
            // A web app has no profile to tell, nor tabs.
            let known = if browser::is_web_app(&client.class) {
                None
            } else {
                process.profile_of(&client.class, &client.title, same)
            };
            Some(Window {
                client,
                browser: Browser {
                    profile: None,
                    ..first.clone()
                },
                known,
            })
        })
        .collect()
}

/// The browser and profile for a window of the space's: those of its most
/// recently focused window that is sure of its profile, else those the space
/// last had if it's of that browser, else the browser with no profile, for it
/// to choose.
fn recent_browser(windows: &[Window], had: Option<&Browser>) -> Option<Browser> {
    let first = windows.first()?;
    if let Some(known) = windows
        .iter()
        .filter(|w| w.browser.name == first.browser.name)
        .find_map(|w| w.known.as_ref())
    {
        return Some(known.clone());
    }
    Some(
        had.filter(|had| had.name == first.browser.name)
            .cloned()
            .unwrap_or_else(|| first.browser.clone()),
    )
}

/// The window to open a link as a tab in: the space's most recently focused
/// regular window known to be of this browser and profile. Not a web app's
/// window, which has no tabs, though the browser's process is the same; nor a
/// floating one or developer tools, which are popups, Picture-in-Picture and
/// the like (a window you float yourself isn't one to take a tab); nor one
/// whose profile isn't known, for a tab opened for a profile goes to the
/// window of it the browser last had focus in. `None` when there is none, and
/// the link is to have a window.
fn tab_window<'a>(windows: &[Window<'a>], browser: &Browser) -> Option<&'a Client> {
    windows
        .iter()
        .find(|w| {
            !browser::is_web_app(&w.client.class)
                && !w.client.floating
                && !w.client.title.starts_with("DevTools")
                && w.known.as_ref().is_some_and(|known| {
                    known.name == browser.name && known.profile == browser.profile
                })
        })
        .map(|w| w.client)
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
fn default_browser_from_entry(entry: Option<&str>) -> Option<Browser> {
    let name = entry?.strip_suffix(".desktop")?;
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
fn omarchy_command_with(url: Option<&str>, entry: Option<&str>) -> Result<String> {
    if let Some(entry) = entry
        && comes_back(entry)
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

fn omarchy_command(url: Option<&str>) -> Result<String> {
    omarchy_command_with(url, default_entry().as_deref())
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
            "title": format!("Page {address} - Google Chrome"),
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
    fn identify(pid: u32) -> browser::Known {
        if pid == 100 {
            // Each window's page is in its session file.
            let noted = ["0x1", "0x2", "0x3", "0x4", "0x5"]
                .iter()
                .map(|a| (chrome("Default"), format!("Page {a}")))
                .collect();
            browser::Known::new(vec![chrome("Default")], noted)
        } else {
            browser::Known::default()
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
        assert_eq!(windows.last().unwrap().client.address, "0x5");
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

    /// One Chrome process with two profiles open, as it has them.
    fn two_profiles(titles: &[(&str, &str)]) -> browser::Known {
        browser::Known::new(
            vec![chrome("Default"), chrome("Profile 3")],
            titles
                .iter()
                .map(|(profile, title)| (chrome(profile), title.to_string()))
                .collect(),
        )
    }

    fn titled(mut client: Client, title: &str) -> Client {
        client.title = title.into();
        client
    }

    #[test]
    fn two_profiles_in_a_process_are_told_apart_by_title() {
        let clients = [
            titled(
                client("0x1", "s1:1", "google-chrome", 0),
                "Docs - Google Chrome",
            ),
            titled(
                client("0x2", "s1:2", "google-chrome", 1),
                "Mail - Google Chrome",
            ),
        ];
        let known = || two_profiles(&[("Default", "Mail"), ("Profile 3", "Docs")]);
        let here = browser_windows(&clients, "s1", |_| known());
        // The window used last is Profile 3's: it takes the tab, and the
        // profile is passed on.
        let recent = recent_browser(&here, Some(&chrome("Default"))).unwrap();
        assert_eq!(recent, chrome("Profile 3"));
        assert_eq!(address(tab_window(&here, &recent)), Some("0x1".into()));
        assert_eq!(
            address(tab_window(&here, &chrome("Default"))),
            Some("0x2".into())
        );
    }

    #[test]
    fn a_title_must_be_the_pages_whole_not_the_start_of_it() {
        let clients = [titled(
            client("0x1", "s1:1", "google-chrome", 0),
            "Mail - Inbox - Google Chrome",
        )];
        let here = browser_windows(&clients, "s1", |_| two_profiles(&[("Default", "Mail")]));
        assert!(here[0].known.is_none());
        // Nor another brand's.
        let clients = [titled(
            client("0x1", "s1:1", "google-chrome", 0),
            "Mail - Brave",
        )];
        let here = browser_windows(&clients, "s1", |_| two_profiles(&[("Default", "Mail")]));
        assert!(here[0].known.is_none());
    }

    #[test]
    fn a_title_more_windows_have_than_are_noted_is_not_told() {
        // Another space's window has the title too, and the files note one.
        let mut other = titled(
            client("0x2", "s2:1", "google-chrome", 1),
            "Docs - Google Chrome",
        );
        other.address = "0x2".into();
        let clients = [
            titled(
                client("0x1", "s1:1", "google-chrome", 0),
                "Docs - Google Chrome",
            ),
            other,
        ];
        let here = browser_windows(&clients, "s1", |_| two_profiles(&[("Profile 3", "Docs")]));
        assert!(here[0].known.is_none());
        let here = browser_windows(&clients, "s1", |_| {
            two_profiles(&[("Profile 3", "Docs"), ("Profile 3", "Docs")])
        });
        assert_eq!(here[0].known, Some(chrome("Profile 3")));
    }

    #[test]
    fn one_profile_is_no_surer_than_its_titles() {
        let clients = [client("0x1", "s1:1", "google-chrome", 0)];
        let one =
            |titles: Vec<(Browser, String)>| browser::Known::new(vec![chrome("Default")], titles);
        let here = browser_windows(&clients, "s1", |_| one(Vec::new()));
        assert!(
            here[0].known.is_none(),
            "the files may not list every profile"
        );
        assert!(tab_window(&here, &chrome("Default")).is_none());
    }

    #[test]
    fn a_web_app_is_of_no_profile_and_another_browser_is_not_the_recent_one() {
        let clients = [
            titled(
                client("0x1", "s1:1", "chrome-app.hey.com__-Default", 0),
                "Hey - Google Chrome",
            ),
            client("0x2", "s1:2", "google-chrome", 1),
        ];
        let here = browser_windows(&clients, "s1", |_| {
            browser::Known::new(
                vec![chrome("Default")],
                vec![
                    (chrome("Default"), "Hey".into()),
                    (chrome("Default"), "Page 0x2".into()),
                ],
            )
        });
        assert!(here[0].known.is_none());
        assert_eq!(here[1].known, Some(chrome("Default")));
        // The most recent window is Firefox's, whose windows aren't sure: not
        // Chrome's profile from an older one.
        let mut firefox = chrome("Default");
        firefox.name = "firefox".into();
        let windows = vec![
            Window {
                client: &clients[0],
                browser: Browser {
                    profile: None,
                    ..firefox
                },
                known: None,
            },
            Window {
                client: &clients[1],
                browser: Browser {
                    profile: None,
                    ..chrome("Default")
                },
                known: Some(chrome("Default")),
            },
        ];
        let recent = recent_browser(&windows, None).unwrap();
        assert_eq!((recent.name.as_str(), recent.profile), ("firefox", None));
    }

    #[test]
    fn a_window_the_files_cannot_tell_gets_a_new_window_in_a_profile_chosen() {
        let ambiguous = |title: &str| {
            let clients = [titled(client("0x1", "s1:1", "google-chrome", 0), title)];
            // "New Tab" is in both profiles, a page the files don't have yet
            // in neither.
            let known = || two_profiles(&[("Default", "New Tab"), ("Profile 3", "New Tab")]);
            let here = browser_windows(&clients, "s1", |_| known());
            let browser = recent_browser(&here, Some(&chrome("Profile 3")));
            let tab = tab_window(&here, &chrome("Profile 3")).map(|c| c.address.clone());
            (browser, tab)
        };
        for title in ["New Tab - Google Chrome", "Fresh page - Google Chrome"] {
            // The profile the space had; no tab for a guess.
            assert_eq!(
                ambiguous(title),
                (Some(chrome("Profile 3")), None),
                "{title}"
            );
        }
        // With nothing the space had: Chrome chooses, no profile is named.
        let clients = [client("0x1", "s1:1", "google-chrome", 0)];
        let here = browser_windows(&clients, "s1", |_| two_profiles(&[]));
        let mut any = chrome("Default");
        any.profile = None;
        assert_eq!(recent_browser(&here, None), Some(any));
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

    fn profile(folder: &str) -> Profile {
        Profile {
            folder: folder.into(),
            name: folder.into(),
            account: String::new(),
        }
    }

    fn named_profile(folder: &str, name: &str, account: &str) -> Profile {
        Profile {
            folder: folder.into(),
            name: name.into(),
            account: account.into(),
        }
    }

    fn bare(folder: &str) -> Choice<'_> {
        Choice {
            folder,
            browser: None,
        }
    }

    fn bound<'a>(folder: &'a str, browser: &'a str) -> Choice<'a> {
        Choice {
            folder,
            browser: Some(browser),
        }
    }

    #[test]
    fn the_spaces_profile_comes_before_the_one_for_all_and_that_before_automatic() {
        let current = DefaultProfiles::Available {
            browser: "google-chrome".into(),
            profiles: vec![profile("Default"), profile("Profile 3")],
        };
        let pick = |space: Option<&str>, all: Option<&str>| {
            choose(space.map(bare), all.map(bare), &current)
        };
        assert_eq!(pick(None, None), Chosen::Automatic);
        assert_eq!(
            pick(None, Some("Profile 3")),
            Chosen::Profile("Profile 3".into())
        );
        assert_eq!(
            pick(Some("Default"), Some("Profile 3")),
            Chosen::Profile("Default".into())
        );
        assert_eq!(
            pick(Some("Default"), None),
            Chosen::Profile("Default".into())
        );
    }

    #[test]
    fn a_profile_for_another_browser_is_ignored_to_avoid_the_wrong_account() {
        let brave = DefaultProfiles::Available {
            browser: "brave-browser".into(),
            profiles: vec![profile("Default"), profile("Profile 3")],
        };
        assert_eq!(
            choose(None, Some(bound("Profile 3", "google-chrome")), &brave),
            Chosen::Automatic
        );
        assert_eq!(
            choose(
                Some(bound("Default", "google-chrome")),
                Some(bound("Profile 3", "brave-browser")),
                &brave
            ),
            Chosen::Profile("Profile 3".into()),
            "a space override for another browser falls through to a valid global choice"
        );
        assert_eq!(
            choose(
                Some(bound("Default", "google-chrome")),
                Some(bound("Profile 3", "google-chrome")),
                &brave
            ),
            Chosen::Automatic,
            "when both belong to another browser, falls through to automatic"
        );
        assert_eq!(
            choose(None, Some(bound("Profile 3", "brave-browser")), &brave),
            Chosen::Profile("Profile 3".into())
        );
        // Old/bare choices (no browser recorded) still apply.
        assert_eq!(
            choose(None, Some(bare("Profile 3")), &brave),
            Chosen::Profile("Profile 3".into())
        );
    }

    #[test]
    fn a_profile_that_is_gone_is_missing_and_never_the_other_one() {
        let current = DefaultProfiles::Available {
            browser: "google-chrome".into(),
            profiles: vec![profile("Default")],
        };
        // The space's own is gone: not the one for all, which would be a
        // profile it never asked for.
        assert_eq!(
            choose(Some(bare("Profile 9")), Some(bare("Default")), &current),
            Chosen::Missing {
                folder: "Profile 9".into(),
                source: Source::Space,
            }
        );
        assert_eq!(
            choose(None, Some(bare("Profile 9")), &current),
            Chosen::Missing {
                folder: "Profile 9".into(),
                source: Source::Global,
            }
        );
    }

    #[test]
    fn a_profile_written_by_name_is_not_reported_as_deleted() {
        let current = DefaultProfiles::Available {
            browser: "google-chrome".into(),
            profiles: vec![
                named_profile("Default", "Alex", "a@example.com"),
                named_profile("Profile 3", "Work", "w@example.com"),
                named_profile("Profile 4", "Work", ""),
            ],
        };
        assert_eq!(
            choose(None, Some(bare("Alex")), &current),
            Chosen::ByName {
                name: "Alex".into(),
                folders: vec!["Default".into()],
                source: Source::Global,
            }
        );
        assert_eq!(
            choose(Some(bare("work")), None, &current),
            Chosen::ByName {
                name: "work".into(),
                folders: vec!["Profile 3".into(), "Profile 4".into()],
                source: Source::Space,
            }
        );
        let (_, global_msg) =
            by_name_notification("google-chrome", "Alex", &["Default".into()], Source::Global);
        assert!(
            global_msg.contains("not its folder (Default)")
                && global_msg.contains("Spaces' settings")
                && !global_msg.contains("isn't there any more"),
            "{global_msg}"
        );
        let (_, space_msg) = missing_notification("google-chrome", "Profile 9", Source::Space);
        assert!(
            space_msg.contains("space's menu") && space_msg.contains("space browser --profile"),
            "{space_msg}"
        );
        let (_, global_missing) =
            missing_notification("google-chrome", "Profile 9", Source::Global);
        assert!(
            global_missing.contains("Spaces' settings"),
            "{global_missing}"
        );
    }

    #[test]
    fn unreadable_local_state_notifies_instead_of_silently_using_another_account() {
        let unreadable = DefaultProfiles::Unreadable {
            browser: "google-chrome".into(),
        };
        assert_eq!(
            choose(None, Some(bare("Profile 3")), &unreadable),
            Chosen::Unreadable {
                folder: "Profile 3".into(),
                source: Source::Global,
            }
        );
        assert_eq!(
            choose(Some(bound("Default", "brave-browser")), None, &unreadable),
            Chosen::Automatic,
            "choice belongs to another browser"
        );
        let (_, msg) = unreadable_notification("google-chrome", "Profile 3", Source::Space);
        assert!(
            msg.contains("Local State")
                && msg.contains("space's menu")
                && msg.contains("space browser --profile"),
            "{msg}"
        );
    }

    #[test]
    fn a_browser_with_no_profiles_to_read_ignores_the_choice() {
        assert_eq!(
            choose(
                Some(bare("Default")),
                Some(bare("Default")),
                &DefaultProfiles::Unsupported
            ),
            Chosen::Automatic
        );
    }

    #[test]
    fn a_missing_profile_is_never_launched_from_remembered_had() {
        let had = chrome("Profile 9");
        let skip_same = ("google-chrome".to_string(), Some("Profile 9".to_string()));
        let skip_other = ("google-chrome".to_string(), Some("Profile 3".to_string()));
        let skip_browser = ("google-chrome".to_string(), None);
        assert_eq!(filter_remembered(Some(&had), Some(&skip_same)), None);
        assert_eq!(filter_remembered(Some(&had), Some(&skip_other)), Some(&had));
        assert_eq!(filter_remembered(Some(&had), Some(&skip_browser)), None);
        assert_eq!(filter_remembered(Some(&had), None), Some(&had));
    }

    #[test]
    fn display_profile_never_duplicates_the_folder_suffix() {
        assert_eq!(display_profile("Sam", "Profile 10"), "Sam (Profile 10)");
        assert_eq!(
            display_profile("Work (Profile 4)", "Profile 4"),
            "Work (Profile 4)"
        );
        assert_eq!(display_profile("Guest", "Guest"), "Guest");
        assert_eq!(
            display_profile("Work (w@example.com)", "Profile 3"),
            "Work (w@example.com) (Profile 3)"
        );
    }

    #[test]
    fn alternating_spaces_do_not_clear_other_markers_or_repeat_warnings() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("missing");
        let told = std::cell::RefCell::new(Vec::new());
        let tell = |marker: &str| told.borrow_mut().push(marker.to_string());
        let have = [
            named_profile("Default", "Alex", ""),
            named_profile("Profile 3", "Work", ""),
        ];
        // Space 1 hits ByName("Work"), Space 2 resolves Default, Space 3 hits Missing("Profile 9"),
        // then Space 1 and Space 3 again: neither repeats.
        note_missing(&file, Some("name:Work"), &have, tell);
        clear_unreadable_marker(&file, "google-chrome");
        note_missing(&file, None, &have, tell);
        note_missing(&file, Some("Profile 9"), &have, tell);
        note_missing(&file, Some("name:Work"), &have, tell);
        note_missing(&file, None, &have, tell);
        note_missing(&file, Some("Profile 9"), &have, tell);
        assert_eq!(*told.borrow(), ["name:Work", "Profile 9"]);

        // Only when a folder literally named "Work" appears does "name:Work" clear,
        // leaving "Profile 9" untouched.
        let with_work_folder = [
            named_profile("Default", "Alex", ""),
            named_profile("Work", "Work", ""),
        ];
        note_missing(&file, None, &with_work_folder, tell);
        note_missing(&file, Some("name:Work"), &have, tell);
        note_missing(&file, Some("Profile 9"), &have, tell);
        assert_eq!(*told.borrow(), ["name:Work", "Profile 9", "name:Work"]);
    }

    #[test]
    fn a_chosen_profile_takes_a_tab_only_in_a_window_known_to_be_of_it() {
        // Two windows of the space: the recent one is Default's, the other
        // Profile 3's, told by their titles.
        let clients = [
            titled(
                client("0x1", "s1:1", "google-chrome", 0),
                "Mail - Google Chrome",
            ),
            titled(
                client("0x2", "s1:2", "google-chrome", 1),
                "Docs - Google Chrome",
            ),
            // One whose page the files don't have yet: no one's.
            titled(
                client("0x3", "s1:3", "google-chrome", 2),
                "Fresh - Google Chrome",
            ),
        ];
        let here = browser_windows(&clients, "s1", |_| {
            two_profiles(&[("Default", "Mail"), ("Profile 3", "Docs")])
        });
        let wanted = |folder: &str| profile_browser("google-chrome", folder);
        assert_eq!(
            address(tab_window(&here, &wanted("Profile 3"))),
            Some("0x2".into())
        );
        assert_eq!(
            address(tab_window(&here, &wanted("Default"))),
            Some("0x1".into())
        );
        // A profile with no window in the space gets a window of its own.
        assert!(tab_window(&here, &wanted("Profile 10")).is_none());
        // Where the profile of the windows can't be told, none is a tab.
        let unsure = browser_windows(&clients[2..], "s1", |_| {
            two_profiles(&[("Default", "Mail"), ("Profile 3", "Docs")])
        });
        assert!(tab_window(&unsure, &wanted("Default")).is_none());
        assert!(tab_window(&unsure, &wanted("Profile 3")).is_none());
    }

    #[test]
    fn a_gone_profile_is_said_once_for_each_until_it_is_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("missing");
        let told = std::cell::RefCell::new(Vec::new());
        let tell = |folder: &str| told.borrow_mut().push(folder.to_string());
        let have = [profile("Default")];
        let both = [profile("Default"), profile("Profile 9")];
        // Nothing missing: nothing is written.
        note_missing(&file, None, &have, tell);
        assert!(!file.exists());
        // Two spaces' links, with different profiles gone, and one with none
        // between: each is told once, however they alternate.
        for missing in [
            Some("Profile 9"),
            None,
            Some("Profile 8"),
            Some("Profile 9"),
            None,
            Some("Profile 8"),
        ] {
            note_missing(&file, missing, &have, tell);
        }
        assert_eq!(*told.borrow(), ["Profile 9", "Profile 8"]);
        // Profile 9 comes back, and goes again: told again, Profile 8 not.
        note_missing(&file, None, &both, tell);
        note_missing(&file, Some("Profile 9"), &have, tell);
        note_missing(&file, Some("Profile 8"), &have, tell);
        assert_eq!(*told.borrow(), ["Profile 9", "Profile 8", "Profile 9"]);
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
