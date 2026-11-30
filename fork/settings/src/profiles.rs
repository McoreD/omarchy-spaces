//! The profiles of a Chromium-family browser, from its `Local State` file
//! (`profile.info_cache`: each profile's folder, with its name and account),
//! read when asked, so a profile renamed in the browser is renamed here. A
//! profile is kept by its folder (`Default`, `Profile 3`), which doesn't
//! change when it is renamed.

use std::process::Command;

use anyhow::{Result, bail};
use serde_json::Value;

use crate::settings::Opt;
use omarchy_spaces::config::AUTO;
use omarchy_spaces::paths;

/// One profile of the browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// Its folder in the browser's data: `Default`, `Profile 3`.
    pub folder: String,
    /// The name it has in the browser.
    pub name: String,
    /// The account signed in to it, or empty.
    pub account: String,
}

/// The profiles `Local State` lists: `Default` first, then `Profile N` by
/// number, then the rest by folder. `None` when it isn't that file's JSON.
pub fn parse(text: &str) -> Option<Vec<Profile>> {
    let state: Value = serde_json::from_str(text).ok()?;
    let cache = state.get("profile")?.get("info_cache")?.as_object()?;
    let mut profiles: Vec<Profile> = cache
        .iter()
        .map(|(folder, info)| {
            let text = |key: &str| {
                info.get(key)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim()
                    .to_string()
            };
            Profile {
                folder: folder.clone(),
                name: text("name"),
                account: text("user_name"),
            }
        })
        .collect();
    profiles.sort_by_key(|p| order(&p.folder));
    Some(profiles)
}

fn order(folder: &str) -> (u8, u64, String) {
    if folder == "Default" {
        return (0, 0, String::new());
    }
    match folder
        .strip_prefix("Profile ")
        .and_then(|n| n.parse::<u64>().ok())
    {
        Some(n) => (1, n, String::new()),
        None => (2, 0, folder.to_string()),
    }
}

/// What to call each profile, by folder: its name, and where two have the
/// same name, with the account (else the folder) in brackets, to tell them
/// apart.
pub fn labels(profiles: &[Profile]) -> Vec<(String, String)> {
    let shown = |p: &Profile| {
        if p.name.is_empty() {
            p.folder.clone()
        } else {
            p.name.clone()
        }
    };
    profiles
        .iter()
        .map(|p| {
            let name = shown(p);
            let twins = profiles
                .iter()
                .filter(|other| shown(other).eq_ignore_ascii_case(&name))
                .count();
            let label = match (twins > 1, p.account.is_empty()) {
                (false, _) => name,
                (true, false) => format!("{name} ({})", p.account),
                (true, true) => format!("{name} ({})", p.folder),
            };
            (p.folder.clone(), label)
        })
        .collect()
}

/// The folder of the profile `word` names: a folder exactly, else a name
/// (any case). A name two profiles have is an error that lists their folders.
pub fn resolve(profiles: &[Profile], word: &str) -> Result<String> {
    let word = word.trim();
    if let Some(p) = profiles.iter().find(|p| p.folder == word) {
        return Ok(p.folder.clone());
    }
    let named: Vec<&Profile> = profiles
        .iter()
        .filter(|p| !word.is_empty() && p.name.eq_ignore_ascii_case(word))
        .collect();
    match named.as_slice() {
        [one] => Ok(one.folder.clone()),
        [] => {
            let folders: Vec<&str> = profiles.iter().map(|p| p.folder.as_str()).collect();
            bail!(
                "there's no profile '{word}': use a profile's name or folder ({})",
                folders.join(", ")
            )
        }
        several => {
            let folders: Vec<&str> = several.iter().map(|p| p.folder.as_str()).collect();
            bail!(
                "'{word}' is the name of {} profiles: use a folder ({})",
                several.len(),
                folders.join(", ")
            )
        }
    }
}

/// The profiles of a Chromium-family browser, from its `Local State`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserProfiles {
    /// Not a Chromium-family browser whose profiles Spaces reads.
    Unsupported,
    /// A Chromium-family browser, with the profiles its `Local State` lists.
    Available(Vec<Profile>),
    /// A Chromium-family browser whose `Local State` couldn't be read or parsed.
    Unreadable,
}

/// The browsers Omarchy offers: their desktop entry, and where they keep their
/// data under the config folder (as `src/browser/chromium.rs` has it).
const FAMILY: &[(&str, &str)] = &[
    ("chromium", "chromium"),
    ("google-chrome", "google-chrome"),
    ("brave-browser", "BraveSoftware/Brave-Browser"),
    ("brave-origin", "BraveSoftware/Brave-Origin"),
    ("microsoft-edge", "microsoft-edge"),
];

fn data_dir(name: &str) -> Option<std::path::PathBuf> {
    let (_, dir) = FAMILY.iter().find(|(known, _)| *known == name)?;
    Some(paths::config_dir().join(dir))
}

/// The profiles of the Chromium-family browser of this desktop entry name
/// (`google-chrome`), as its `Local State` lists them now.
pub fn profiles_of(name: &str) -> BrowserProfiles {
    let Some(dir) = data_dir(name) else {
        return BrowserProfiles::Unsupported;
    };
    match std::fs::read_to_string(dir.join("Local State"))
        .ok()
        .and_then(|text| parse(&text))
    {
        Some(profiles) => BrowserProfiles::Available(profiles),
        None => BrowserProfiles::Unreadable,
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

/// Omarchy's default browser's desktop entry, `google-chrome.desktop`.
fn default_entry() -> Option<String> {
    let output = Command::new("omarchy-cmd-default-browser").output().ok()?;
    let entry = String::from_utf8(output.stdout).ok()?;
    Some(entry.trim().to_string()).filter(|entry| !entry.is_empty())
}

/// Omarchy's default browser's profiles, if it has profiles to read.
pub fn default_profiles() -> DefaultProfiles {
    let Some(entry) = default_entry() else {
        return DefaultProfiles::Unsupported;
    };
    let Some(name) = entry.strip_suffix(".desktop") else {
        return DefaultProfiles::Unsupported;
    };
    match profiles_of(name) {
        BrowserProfiles::Unsupported => DefaultProfiles::Unsupported,
        BrowserProfiles::Available(profiles) => DefaultProfiles::Available {
            browser: name.to_string(),
            profiles,
        },
        BrowserProfiles::Unreadable => DefaultProfiles::Unreadable {
            browser: name.to_string(),
        },
    }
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
        options.extend(labels(profiles).into_iter().map(|(folder, label)| Opt {
            value: folder,
            label,
            icon: String::new(),
            available: true,
            group: String::new(),
        }));
    }
    options
}

/// The `(browser, folder)` of the profile a word names, a name or a folder,
/// from a loaded [`DefaultProfiles`].
pub fn pick_profile_from(state: &DefaultProfiles, word: &str) -> Result<(String, String)> {
    match state {
        DefaultProfiles::Available { browser, profiles } => {
            resolve(profiles, word).map(|folder| (browser.clone(), folder))
        }
        DefaultProfiles::Unreadable { browser } => {
            bail!("couldn't read {browser}'s profiles from Local State")
        }
        DefaultProfiles::Unsupported => bail!(
            "Omarchy's default browser isn't one whose profiles Spaces can read (Chrome, Chromium, Brave or Edge)"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATE: &str = r#"{"profile":{"info_cache":{
        "Profile 10":{"name":"Ten","user_name":""},
        "Profile 3":{"name":"Work","user_name":"w@example.com"},
        "Default":{"name":"Alex","user_name":"a@example.com"},
        "Profile 2":{"name":"Work","user_name":"w2@example.com"},
        "Profile 4":{"name":"Work","user_name":""},
        "Guest":{"name":"","user_name":""}}}}"#;

    #[test]
    fn lists_default_then_numbers_then_the_rest() {
        let folders: Vec<String> = parse(STATE)
            .unwrap()
            .into_iter()
            .map(|p| p.folder)
            .collect();
        assert_eq!(
            folders,
            [
                "Default",
                "Profile 2",
                "Profile 3",
                "Profile 4",
                "Profile 10",
                "Guest"
            ]
        );
        assert!(parse("not json").is_none());
        assert!(parse("{}").is_none());
    }

    #[test]
    fn two_with_a_name_get_their_account_in_brackets() {
        let labels = labels(&parse(STATE).unwrap());
        let label = |folder: &str| {
            labels
                .iter()
                .find(|(f, _)| f == folder)
                .map(|(_, l)| l.as_str())
                .unwrap()
        };
        assert_eq!(label("Default"), "Alex");
        assert_eq!(label("Profile 2"), "Work (w2@example.com)");
        assert_eq!(label("Profile 3"), "Work (w@example.com)");
        assert_eq!(label("Profile 4"), "Work (Profile 4)");
        assert_eq!(
            label("Guest"),
            "Guest",
            "a profile with no name shows its folder"
        );
    }

    #[test]
    fn a_name_or_folder_finds_one_profile_and_two_of_a_name_is_an_error() {
        let profiles = parse(STATE).unwrap();
        assert_eq!(resolve(&profiles, "Default").unwrap(), "Default");
        assert_eq!(resolve(&profiles, "alex").unwrap(), "Default");
        assert_eq!(resolve(&profiles, "Profile 10").unwrap(), "Profile 10");
        let e = resolve(&profiles, "work").unwrap_err().to_string();
        assert!(e.contains("Profile 2, Profile 3, Profile 4"), "{e}");
        assert!(resolve(&profiles, "nobody").is_err());
        assert!(resolve(&profiles, "").is_err());
    }
}
