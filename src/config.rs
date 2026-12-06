//! `~/.config/omarchy-spaces/config.toml`, the global config: what Spaces
//! itself does. What Omarchy has a setting for, such as which terminal to
//! open, is Omarchy's to say (`launch.rs`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::SystemTime;

use anyhow::{Context, Result};
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer};

use crate::paths;

/// Settings that aren't ours: misspelled, or an older or newer Spaces'. Each
/// table takes its own, to warn of them; the rest of the file still counts.
type Unknown = BTreeMap<String, IgnoredAny>;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    /// What runs inside new terminals (`space shell`).
    pub terminal: Terminal,
    /// What comes back after a restart (`space restore`).
    pub restore: Restore,
    /// The sounds when an agent needs you (`sound.rs`).
    pub sounds: Sounds,
    /// What a new space opens with (`space new`).
    pub new_space: OnNew,
    /// What a new tab opens with (`space tab new`).
    pub new_tab: OnNew,
    /// How a space's tabs are numbered and shown (`monitors.rs`).
    pub tabs: Tabs,
    /// What the sidebar's search finds (the QML reads it).
    pub search: Search,
    /// Which browser profile links open in (`commands/browser.rs`). A
    /// non-table value (`browser = "x"`) warns as unknown rather than stopping
    /// the rest of the config from loading.
    #[serde(deserialize_with = "browser_or_default")]
    pub browser: BrowserConfig,
    #[serde(flatten)]
    unknown: Unknown,
}

/// `[new_space]` and `[new_tab]`: a command to run in place of the terminal
/// that a new space or tab opens with.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct OnNew {
    /// `None` opens the terminal as always. A command is run by `sh -c` in the
    /// space's folder, with `SPACE_ID`, `SPACE_DIR` and `SPACE_TAB` set, and
    /// `""` opens nothing at all, an empty space or tab.
    pub command: Option<String>,
    #[serde(flatten)]
    unknown: Unknown,
}

/// What the `[browser] profile` setting says for Automatic.
pub const AUTO: &str = "auto";

/// `[browser]`: the profile links open in for all spaces. Spaces doesn't use
/// it: the fork's `space-open-link` reads it, and the Settings screen sets it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct BrowserConfig {
    /// The folder of the profile (`Default`, `Profile 3`) links open in, or
    /// `auto` (or nothing) for the profile the space's windows are in. Not
    /// checked here: a profile that no longer exists is for `space-open-link`
    /// to notice, as it opens a page, and for the settings to report, so a
    /// profile that went never makes the file unreadable.
    #[serde(deserialize_with = "style_or_nothing")]
    pub profile: String,
    /// The browser (`google-chrome`, `brave-browser`, …) that `profile`
    /// belongs to, or empty when an older or hand-written config omitted it.
    #[serde(deserialize_with = "style_or_nothing")]
    pub profile_browser: String,
    /// Set when `browser` in `config.toml` wasn't a table (e.g. `browser = "x"`),
    /// so `Config::unknown()` warns about it while the rest of the file loads.
    #[serde(skip)]
    not_a_table: bool,
    #[serde(flatten)]
    unknown: Unknown,
}

/// `[terminal]`: what runs inside new terminals (`space shell`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Terminal {
    /// A command your shell runs through, such as `["space", "rex", "shell"]`
    /// or `["ssh", "-t", "hal-1"]`. It gets no arguments for a plain terminal
    /// (start your shell there), and `-- <argv...>` for a command to run in
    /// that shell. Skipped by `--exec` and by restores that resume a command.
    #[serde(deserialize_with = "deserialize_wrapper")]
    pub wrapper: Option<Vec<String>>,
    #[serde(flatten)]
    unknown: Unknown,
}

fn browser_or_default<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BrowserConfig, D::Error> {
    match toml::Value::deserialize(d)? {
        table @ toml::Value::Table(_) => Ok(table.try_into().unwrap_or_default()),
        _ => Ok(BrowserConfig {
            not_a_table: true,
            ..BrowserConfig::default()
        }),
    }
}

/// How the tabs of a space are numbered and shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TabStyle {
    /// As a browser's: numbered 1, 2, 3, ... again as one ends.
    #[default]
    Browser,
    /// As Omarchy's workspaces: each keeps its number, and 1-5 always show.
    Omarchy,
}

impl TabStyle {
    pub fn word(self) -> &'static str {
        match self {
            TabStyle::Browser => "browser",
            TabStyle::Omarchy => "omarchy",
        }
    }

    fn of(word: &str) -> Option<Self> {
        match word {
            "browser" => Some(TabStyle::Browser),
            "omarchy" => Some(TabStyle::Omarchy),
            _ => None,
        }
    }
}

/// `[tabs]`: how they're numbered and shown.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tabs {
    /// `browser` or `omarchy`. Anything else, of any type, is read as
    /// `browser`, with a warning, and the rest of the file still counts.
    #[serde(deserialize_with = "style_or_nothing")]
    pub style: String,
    #[serde(flatten)]
    unknown: Unknown,
}

/// A string as written, or nothing when it isn't one (`tabs.style`, which is
/// then read as `browser`; `browser.profile`, as Automatic).
fn style_or_nothing<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match toml::Value::deserialize(d)? {
        toml::Value::String(word) => word,
        _ => String::new(),
    })
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            style: TabStyle::Browser.word().into(),
            unknown: Unknown::new(),
        }
    }
}

fn deserialize_wrapper<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Vec<String>>, D::Error> {
    let argv: Option<Vec<String>> = Option::deserialize(deserializer)?;
    if let Some(ref argv) = argv
        && argv.first().is_none_or(|arg| arg.trim().is_empty())
    {
        return Err(serde::de::Error::custom(
            "terminal.wrapper must be a non-empty command array (e.g. [\"space\", \"rex\", \"shell\"])",
        ));
    }
    Ok(argv)
}

/// `[restore]`: whether your spaces open again after a restart, and the apps to
/// leave closed when they do. Everything else that can come back does.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Restore {
    /// Whether the plugin opens your last spaces again after a restart. `space
    /// restore` does either way. 0.4.0 called it `auto`.
    #[serde(alias = "auto")]
    pub enabled: bool,
    /// Apps not to open again, each by its window class or desktop entry ID,
    /// whatever the case.
    pub skip: Vec<String>,
    #[serde(flatten)]
    unknown: Unknown,
}

impl Restore {
    /// Whether `skip` names this app.
    pub fn skips(&self, class: &str, entry: Option<&str>) -> bool {
        self.skip.iter().any(|name| {
            name.eq_ignore_ascii_case(class) || entry.is_some_and(|e| name.eq_ignore_ascii_case(e))
        })
    }
}

impl Default for Restore {
    fn default() -> Self {
        Self {
            enabled: true,
            skip: Vec::new(),
            unknown: Unknown::new(),
        }
    }
}

/// `[sounds]`: whether to play them, and files in place of the defaults.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Sounds {
    pub enabled: bool,
    /// When an agent finishes while you aren't looking.
    pub done: Option<String>,
    /// When an agent starts waiting for you.
    pub waiting: Option<String>,
    #[serde(flatten)]
    unknown: Unknown,
}

/// `[search]`: what the sidebar's space search finds.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Search {
    /// Whether the space search lists windows too, under their space. Off, it
    /// finds spaces by name alone; the window search always finds windows.
    pub windows: bool,
    #[serde(flatten)]
    unknown: Unknown,
}

impl Config {
    /// Reads the config file, or the defaults when there is none.
    pub fn load() -> Result<Self> {
        Self::load_from(&paths::config_file())
    }

    /// Reads the config file, warning and falling back to defaults when it
    /// can't be read.
    pub fn load_or_default() -> Self {
        Self::load().unwrap_or_else(|e| {
            eprintln!("space: warning: {e:#}");
            Self::default()
        })
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => {
                let config = Self::parse(&text, path)?;
                for setting in config.unknown() {
                    eprintln!(
                        "space: warning: there's no setting '{setting}', in {}",
                        paths::tilde(path)
                    );
                }
                Ok(config)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("can't read {}", paths::tilde(path))),
        }
    }

    /// What `text` of the file at `path` says, as Spaces uses it, with no
    /// warning of a setting it doesn't know. `Err` if it can't be used as a
    /// whole.
    pub fn parse(text: &str, path: &Path) -> Result<Self> {
        let mut config: Self = toml::from_str(text)
            .map_err(restore_auto_hint)
            .with_context(|| format!("can't read {}", paths::tilde(path)))?;
        // A style that isn't one is read as a browser's. `tab_style()` is the
        // one that warns of it, so that it's said once.
        if TabStyle::of(&config.tabs.style).is_none() {
            config.tabs.style = TabStyle::Browser.word().into();
        }
        Ok(config)
    }

    /// The style of the tabs. A style that isn't one reads as `browser`.
    pub fn tab_style(&self) -> TabStyle {
        TabStyle::of(&self.tabs.style).unwrap_or_default()
    }

    /// The profile links open in, if one is chosen.
    pub fn browser_profile(&self) -> Option<&str> {
        let profile = self.browser.profile.trim();
        (!profile.is_empty() && !profile.eq_ignore_ascii_case(AUTO)).then_some(profile)
    }

    /// The browser (`google-chrome`, `brave-browser`, …) that
    /// [`Self::browser_profile`] belongs to, if recorded. `None` when no
    /// profile is chosen or when an older/hand-written config omitted it.
    pub fn browser_profile_browser(&self) -> Option<&str> {
        self.browser_profile()?;
        let browser = self.browser.profile_browser.trim();
        (!browser.is_empty()).then_some(browser)
    }

    /// The settings that aren't ours, as `sounds.bell`.
    fn unknown(&self) -> Vec<String> {
        let mut out: Vec<String> = [
            ("", &self.unknown),
            ("terminal.", &self.terminal.unknown),
            ("restore.", &self.restore.unknown),
            ("sounds.", &self.sounds.unknown),
            ("new_space.", &self.new_space.unknown),
            ("tabs.", &self.tabs.unknown),
            ("search.", &self.search.unknown),
            ("browser.", &self.browser.unknown),
            ("new_tab.", &self.new_tab.unknown),
        ]
        .into_iter()
        .flat_map(|(table, unknown)| unknown.keys().map(move |key| format!("{table}{key}")))
        .collect();
        if self.browser.not_a_table {
            out.push("browser".to_string());
        }
        out
    }
}

/// When a file last changed, its size, which file it is (device and inode)
/// and when its inode last changed; `None` for no file. The time and the size
/// alone miss a file replaced by another of the same length (`omarchy` and
/// `browser`) within the time's grain, or with its time put back.
type Stamp = Option<(SystemTime, u64, u64, u64, i64, i64)>;

fn stamp_of(meta: &fs::Metadata) -> Stamp {
    use std::os::unix::fs::MetadataExt;
    Some((
        meta.modified().ok()?,
        meta.len(),
        meta.dev(),
        meta.ino(),
        meta.ctime(),
        meta.ctime_nsec(),
    ))
}

/// What the config file last said of the tabs, and when it said it, so that
/// it's read again only after a change: the tabs ask on every look at them,
/// many a second in `space watch`.
static TAB_STYLE: Mutex<Option<(Stamp, TabStyle)>> = Mutex::new(None);

/// The style of the tabs: the one thing that `space`, the plugin and the Lua
/// in Hyprland all go by, so that they can't disagree. It's what the config
/// says now, read again when the file changes, and every `space` that reads
/// it writes it to a file of its own in the state folder (`paths::tab_style`),
/// which the Lua reads. A file that can't be read as TOML, as it may be
/// halfway through an edit, leaves the style as it last was, as does one with
/// something else wrong in it: only `[tabs] style` counts. No file or no
/// setting is `browser`.
pub fn tab_style() -> TabStyle {
    let Ok(mut cached) = TAB_STYLE.lock() else {
        return TabStyle::default();
    };
    read_tab_style(&paths::config_file(), &paths::tab_style_file(), &mut cached)
}

fn read_tab_style(config: &Path, saved: &Path, cached: &mut Option<(Stamp, TabStyle)>) -> TabStyle {
    let stamp = fs::metadata(config).ok().and_then(|meta| stamp_of(&meta));
    if let Some((was, style)) = *cached
        && was == stamp
    {
        return style;
    }
    // As it last was: here, else in whatever last ran.
    let saved_style = fs::read_to_string(saved)
        .ok()
        .and_then(|text| TabStyle::of(text.trim()));
    let last = cached.map(|(_, style)| style).or(saved_style);
    let style = match fs::read_to_string(config) {
        Ok(text) => match text.parse::<toml::Table>() {
            Ok(table) => style_in(&table, config),
            Err(e) => {
                eprintln!(
                    "space: warning: can't read {}: {e}; the tabs stay {}",
                    paths::tilde(config),
                    last.unwrap_or_default().word()
                );
                last.unwrap_or_default()
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => TabStyle::default(),
        Err(_) => last.unwrap_or_default(),
    };
    if saved_style != Some(style)
        && let Err(e) = crate::state::write_atomic(saved, &format!("{}\n", style.word()))
    {
        eprintln!("space: warning: {e:#}");
    }
    *cached = Some((stamp, style));
    style
}

/// `[tabs] style` of a config, `browser` if it isn't there or isn't a style.
fn style_in(table: &toml::Table, config: &Path) -> TabStyle {
    let Some(style) = table.get("tabs").and_then(|tabs| tabs.get("style")) else {
        return TabStyle::default();
    };
    style.as_str().and_then(TabStyle::of).unwrap_or_else(|| {
        eprintln!(
            "space: warning: tabs.style isn't browser or omarchy, in {}: using browser",
            paths::tilde(config)
        );
        TabStyle::default()
    })
}

/// A toml error as it is said, with a note when `[restore]` has both `auto`
/// and `enabled`, as serde only says the one. The toml error stays the cause.
fn restore_auto_hint(e: toml::de::Error) -> anyhow::Error {
    let duplicate = e.to_string().contains("duplicate field `enabled`");
    let error = anyhow::Error::new(e);
    if duplicate {
        error.context(
            "`[restore]` has both `auto` and `enabled`, which are the same setting: keep `enabled`",
        )
    } else {
        error
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Config> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, text).unwrap();
        Config::load_from(&path)
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let config = Config::load_from(&dir.path().join("config.toml")).unwrap();
        let restore = config.restore;
        assert!(restore.enabled);
        assert!(!config.sounds.enabled, "no new noises unless you ask");
        assert!(!config.search.windows, "space search finds names only");
        assert_eq!(config.terminal.wrapper, None);
    }

    #[test]
    fn reads_terminal_wrapper() {
        let config = read("[terminal]\nwrapper = [\"space\", \"rex\", \"shell\"]\n").unwrap();
        assert_eq!(
            config.terminal.wrapper,
            Some(vec!["space".into(), "rex".into(), "shell".into()])
        );
        assert!(read("[terminal]\nwrapper = []\n").is_err());
        assert!(read("[terminal]\nwrapper = [\"\"]\n").is_err());
        assert!(read("[terminal]\nwrapper = \"space-rex\"\n").is_err());
    }

    #[test]
    fn skips_apps_by_class_or_entry() {
        let config = read("[restore]\nskip = [\"sharex\"]\n").unwrap();
        assert!(config.restore.enabled);
        assert!(config.unknown().is_empty());
        assert!(config.restore.skips("ShareX", None));
        assert!(config.restore.skips("other", Some("ShareX")));
        assert!(!config.restore.skips("sharex-rust", Some("sharex-rust")));
        assert!(!config.restore.skips("", None));
    }

    #[test]
    fn reads_restore() {
        let config = read("[restore]\nenabled = false\n").unwrap();
        assert!(!config.restore.enabled);
        let config = read("[restore]\nauto = false\n").unwrap();
        assert!(!config.restore.enabled, "0.4.0's name still works");
        assert!(config.unknown().is_empty());
    }

    #[test]
    fn reads_sounds() {
        let sounds = read("[sounds]\nenabled = true\ndone = \"~/ding.oga\"\n")
            .unwrap()
            .sounds;
        assert!(sounds.enabled);
        assert_eq!(sounds.done.as_deref(), Some("~/ding.oga"));
        assert_eq!(sounds.waiting, None);
    }

    #[test]
    fn reads_the_tab_style() {
        assert_eq!(read("").unwrap().tab_style(), TabStyle::Browser);
        let style = |text: &str| read(text).unwrap().tab_style();
        assert_eq!(style("[tabs]\nstyle = \"omarchy\"\n"), TabStyle::Omarchy);
        assert_eq!(style("[tabs]\nstyle = \"browser\"\n"), TabStyle::Browser);
        // A word that isn't one: browser, and the file still counts.
        let config = read("[tabs]\nstyle = \"chrome\"\n[restore]\nauto = false\n").unwrap();
        assert_eq!(config.tab_style(), TabStyle::Browser);
        assert_eq!(config.tabs.style, "browser");
        assert!(!config.restore.enabled);
        // Not a string: the same, and the rest of the file still counts.
        let config = read("[tabs]\nstyle = 3\n[restore]\nauto = false\n").unwrap();
        assert_eq!(config.tab_style(), TabStyle::Browser);
        assert!(!config.restore.enabled);
        let config = read("[tabs]\nshape = 1\n").unwrap();
        assert_eq!(config.unknown(), ["tabs.shape"]);
    }

    #[test]
    fn the_style_of_the_tabs_has_one_source() {
        let dir = tempfile::tempdir().unwrap();
        let (config, saved) = (
            dir.path().join("config.toml"),
            dir.path().join("s/tab-style"),
        );
        let style =
            |cached: &mut Option<(Stamp, TabStyle)>| read_tab_style(&config, &saved, cached);
        let said = || fs::read_to_string(&saved).ok();
        let mut cached = None;
        // No config: a browser's.
        assert_eq!(style(&mut cached), TabStyle::Browser);
        assert_eq!(said().as_deref(), Some("browser\n"));

        // Another setting that's wrong doesn't matter, only the style.
        fs::write(
            &config,
            "[sounds]\nenabled = \"yes\"\n[tabs]\nstyle = \"omarchy\"\n",
        )
        .unwrap();
        assert_eq!(style(&mut cached), TabStyle::Omarchy);
        assert_eq!(said().as_deref(), Some("omarchy\n"));

        // Halfway through an edit: as it was, and what it wrote stays.
        fs::write(&config, "[tabs\nstyle = \"browser\"\nand then some\n").unwrap();
        assert_eq!(style(&mut cached), TabStyle::Omarchy);
        assert_eq!(said().as_deref(), Some("omarchy\n"));
        // A process of its own that has seen nothing before goes by the file.
        assert_eq!(style(&mut None), TabStyle::Omarchy);
        // Mended.
        fs::write(&config, "[tabs]\nstyle = \"browser\"\nand = 1\n").unwrap();
        assert_eq!(style(&mut cached), TabStyle::Browser);
        assert_eq!(said().as_deref(), Some("browser\n"));

        // A file replaced by one of the same length and the same time is
        // another file, and is read again.
        assert_eq!(style(&mut cached), TabStyle::Browser);
        let same = fs::metadata(&config).unwrap().modified().unwrap();
        let other = dir.path().join("other");
        fs::write(&other, "[tabs]\nstyle = \"omarchy\"\nand = 1\n").unwrap();
        assert_eq!(
            fs::metadata(&other).unwrap().len(),
            fs::metadata(&config).unwrap().len()
        );
        fs::File::options()
            .write(true)
            .open(&other)
            .unwrap()
            .set_modified(same)
            .unwrap();
        fs::rename(&other, &config).unwrap();
        assert_eq!(
            style(&mut cached),
            TabStyle::Omarchy,
            "a new file, an old time"
        );

        // The forms the Lua once scanned wrongly are read as TOML.
        for (text, want) in [
            ("tabs = { style = \"omarchy\" }\n", TabStyle::Omarchy),
            ("tabs.style = \"omarchy\"\n", TabStyle::Omarchy),
            (
                "[[x]]\n[tabs]\nstyle = 'omarchy' # yes\n",
                TabStyle::Omarchy,
            ),
            ("[other]\nstyle = \"omarchy\"\n", TabStyle::Browser),
            ("[tabs]\nstyle = \"chrome\"\n", TabStyle::Browser),
            ("[tabs]\nstyle = 3\n", TabStyle::Browser),
        ] {
            fs::write(&config, text).unwrap();
            assert_eq!(style(&mut None), want, "{text}");
            assert_eq!(
                said().as_deref(),
                Some(format!("{}\n", want.word()).as_str())
            );
        }
        // Broken with nothing saved: a browser's.
        fs::remove_file(&saved).unwrap();
        fs::write(&config, "[tabs\n").unwrap();
        assert_eq!(style(&mut None), TabStyle::Browser);
    }

    #[test]
    fn a_browser_profile_is_any_string_and_never_stops_the_file_loading() {
        let profile = |text: &str| read(text).unwrap().browser_profile().map(str::to_string);
        assert_eq!(profile(""), None);
        assert_eq!(profile("[browser]\nprofile = \"auto\"\n"), None);
        assert_eq!(profile("[browser]\nprofile = \"AUTO\"\n"), None);
        assert_eq!(profile("[browser]\nprofile = \"\"\n"), None);
        assert_eq!(
            profile("[browser]\nprofile = \"Profile 3\"\n"),
            Some("Profile 3".into())
        );
        // Not a profile, or not even a string: Automatic, the rest counts.
        assert_eq!(profile("[browser]\nprofile = 7\n"), None);
        let config =
            read("[browser]\nprofile = \"Profile 99\"\n[restore]\nauto = false\n").unwrap();
        assert!(!config.restore.enabled);
        let config = read("[browser]\nprofil = \"x\"\n").unwrap();
        assert_eq!(config.unknown(), ["browser.profil"]);
        // Bare profile has no browser; with profile_browser, both are read.
        let bare = read("[browser]\nprofile = \"Profile 3\"\n").unwrap();
        assert_eq!(bare.browser_profile(), Some("Profile 3"));
        assert_eq!(bare.browser_profile_browser(), None);
        let bound =
            read("[browser]\nprofile = \"Profile 3\"\nprofile_browser = \"google-chrome\"\n")
                .unwrap();
        assert_eq!(bound.browser_profile(), Some("Profile 3"));
        assert_eq!(bound.browser_profile_browser(), Some("google-chrome"));
        assert!(bound.unknown().is_empty());
        // `auto` and `enabled` together name both keys.
        let err = read("[restore]\nauto = false\nenabled = true\n").unwrap_err();
        let said = format!("{err:#}");
        assert!(
            said.contains("`auto`") && said.contains("`enabled`"),
            "{said}"
        );
        // Automatic ignores any leftover profile_browser; non-string doesn't break loading.
        let auto =
            read("[browser]\nprofile = \"auto\"\nprofile_browser = \"google-chrome\"\n").unwrap();
        assert_eq!(auto.browser_profile_browser(), None);
        let bad = read("[browser]\nprofile = \"Profile 3\"\nprofile_browser = 7\n").unwrap();
        assert_eq!(bad.browser_profile_browser(), None);
        // A non-table `browser = "x"` warns as unknown and doesn't fail the load.
        let non_table = read("browser = \"x\"\n[restore]\nauto = false\n").unwrap();
        assert!(!non_table.restore.enabled);
        assert_eq!(non_table.browser_profile(), None);
        assert_eq!(non_table.unknown(), ["browser"]);
    }

    #[test]
    fn reads_what_a_new_space_or_tab_opens_with() {
        let config = read("").unwrap();
        assert_eq!(config.new_space.command, None, "unset opens the terminal");
        assert_eq!(config.new_tab.command, None);

        let config = read(
            "[new_space]\ncommand = \"space terminal -- claude\"\n\
             [new_tab]\ncommand = \"\"\n",
        )
        .unwrap();
        assert_eq!(
            config.new_space.command.as_deref(),
            Some("space terminal -- claude")
        );
        assert_eq!(
            config.new_tab.command.as_deref(),
            Some(""),
            "empty is not unset"
        );

        let config = read("[new_tab]\ncmd = \"x\"\n").unwrap();
        assert_eq!(config.new_tab.command, None);
        assert_eq!(config.unknown(), ["new_tab.cmd"]);
        assert!(read("[new_space]\ncommand = 3\n").is_err());
    }

    #[test]
    fn unknown_settings_leave_the_others_be() {
        let config = read(
            "roots = [\"~/dev\"]\n\
             [terminal]\nfont = \"mono\"\n\
             [restore]\nenabled = false\nbrowsers = false\n\
             [sounds]\nenabled = true\nbell = { a = 1.5 }\n\
             [icons]\nsize = 2\n",
        )
        .unwrap();
        assert!(!config.restore.enabled);
        assert!(config.sounds.enabled);
        assert_eq!(
            config.unknown(),
            [
                "icons",
                "roots",
                "terminal.font",
                "restore.browsers",
                "sounds.bell",
            ]
        );

        // A value of the wrong kind is still a mistake.
        assert!(read("[sounds]\nenabled = \"no\"\n").is_err());
    }
}
