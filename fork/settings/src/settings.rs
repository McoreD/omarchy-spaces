//! The settings `space-settings` and the sidebar's Settings screen know: one
//! list, [`SETTINGS`], that both are made from. A setting is its key in
//! `config.toml` (`section.name`), how it is shown, what it can be, its
//! default, and how to read it from [`Config`]. The panel draws whatever
//! `space-settings schema --json` says, so a new setting is one entry here and
//! the field in `config.rs` it reads; see docs/internals/architecture.md.
//!
//! Settings that are a path or a free string (`sounds.done`, `sounds.waiting`)
//! are not here: they are for the config file.

use std::cell::OnceCell;
use std::fs;

use anyhow::{Context, Result, bail};
use serde_json::{Value as Json, json};
use toml_edit::{Array, DocumentMut, Item as Node, Key, Table, Value as Toml};

use crate::profiles::{DefaultProfiles, pick_profile_from, profile_options_from};
use omarchy_spaces::config::{AUTO, Config};
use omarchy_spaces::{paths, state};

/// Lazy, per-command cache of the default browser's profiles so one command
/// spawns `omarchy-cmd-default-browser` and reads `Local State` at most once
/// (and zero times for unrelated keys), and tests can inject a fake provider.
struct ProfileCache<'a> {
    load: &'a dyn Fn() -> DefaultProfiles,
    loaded: OnceCell<DefaultProfiles>,
}

impl<'a> ProfileCache<'a> {
    fn new(load: &'a dyn Fn() -> DefaultProfiles) -> Self {
        Self {
            load,
            loaded: OnceCell::new(),
        }
    }

    fn live() -> Self {
        Self::new(&crate::profiles::default_profiles)
    }

    fn get(&self) -> &DefaultProfiles {
        self.loaded.get_or_init(self.load)
    }
}

/// What a setting is now, or by default.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    /// The value of one of a choice's options.
    Choice(String),
    /// The values of the options that are on, in the options' order.
    List(Vec<String>),
}

/// A setting's default, as a constant.
#[derive(Debug, Clone, Copy)]
pub enum Initial {
    Bool(bool),
    Choice(&'static str),
    List(&'static [&'static str]),
}

impl Initial {
    pub fn value(self) -> Value {
        match self {
            Initial::Bool(on) => Value::Bool(on),
            Initial::Choice(value) => Value::Choice(value.to_string()),
            Initial::List(values) => Value::List(values.iter().map(|v| v.to_string()).collect()),
        }
    }
}

/// One option of a `Choice`, as a constant.
#[derive(Debug, Clone, Copy)]
pub struct Choice {
    pub value: &'static str,
    pub label: &'static str,
}

/// One option as the panel shows it, for a setting of several.
#[derive(Debug, Clone, PartialEq)]
pub struct Opt {
    pub value: String,
    pub label: String,
    /// A name in the icon theme, or empty.
    pub icon: String,
    /// Whether the panel offers it. One that isn't is still a value `set`
    /// takes (an agent that isn't installed yet).
    pub available: bool,
    /// The name of the group of options it is drawn in (one of the setting's
    /// `groups`), or empty for none. A group's options go together.
    pub group: String,
}

/// A group of the options of a list, and how the panel draws it.
#[derive(Debug, Clone, Copy)]
pub struct Group {
    /// Its title, which an option's `group` names.
    pub name: &'static str,
    /// Drawn as a grid of icons with short names, in place of rows, for a
    /// group of many.
    pub grid: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    /// On or off.
    Bool,
    /// One of a fixed list.
    Choice(&'static [Choice]),
    /// A profile of Omarchy's default Chromium-family browser, or Automatic
    /// (`config::AUTO`, always first).
    BrowserProfile,
    /// Any of a list that can change from one run to the next, in the order it
    /// gives. With `none`, the empty list has a word of its own, which is
    /// exclusive of the others.
    Multi {
        options: fn() -> Vec<Opt>,
        none: bool,
        /// How the options that name a group are drawn together.
        groups: &'static [Group],
        /// What `set` says of a word that isn't an option, `{}` being the word.
        unknown: &'static str,
    },
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Bool => "bool",
            Kind::Choice(_) | Kind::BrowserProfile => "choice",
            Kind::Multi { .. } => "multi",
        }
    }
}

#[derive(Debug)]
pub struct Setting {
    /// `section.name`, as in `config.toml`.
    pub key: &'static str,
    pub label: &'static str,
    /// One line under the label, or empty.
    pub help: &'static str,
    pub kind: Kind,
    pub default: Initial,
    /// The field of [`Config`] it controls.
    pub get: fn(&Config) -> Value,
}

impl Setting {
    pub fn section(&self) -> &str {
        self.key
            .split_once('.')
            .map_or(self.key, |(section, _)| section)
    }

    pub fn name(&self) -> &str {
        self.key.split_once('.').map_or("", |(_, name)| name)
    }

    /// Every option of a `Choice`, `BrowserProfile` or `Multi`, unavailable
    /// ones too.
    fn options_with(&self, profiles: &ProfileCache) -> Vec<Opt> {
        match self.kind {
            Kind::Bool => Vec::new(),
            Kind::Choice(choices) => choices
                .iter()
                .map(|choice| Opt {
                    value: choice.value.to_string(),
                    label: choice.label.to_string(),
                    icon: String::new(),
                    available: true,
                    group: String::new(),
                })
                .collect(),
            Kind::BrowserProfile => profile_options_from(profiles.get()),
            Kind::Multi { options, .. } => options(),
        }
    }
}

/// A section's id, its title, and the page (a tab of the panel) it is on. The
/// sections of one page are together, and a page is named by its title.
pub type Section = (&'static str, &'static str, &'static str);

/// The sections, in the order the panel shows them. A page's title is shown
/// once, as its tab; a page of one section shows no section title under it.
pub const SECTIONS: &[Section] = &[
    ("restore", "Restore", "General"),
    ("sounds", "Sounds", "General"),
    ("tabs", "Tabs", "General"),
    ("search", "Search", "General"),
    ("browser", "Browser", "Browser"),
];

const TAB_STYLES: &[Choice] = &[
    Choice {
        value: "browser",
        label: "Like a browser",
    },
    Choice {
        value: "omarchy",
        label: "Like Omarchy",
    },
];

/// The settings, in the order the panel shows them, a section's together.
pub static SETTINGS: &[Setting] = &[
    Setting {
        key: "restore.enabled",
        label: "Restore on start",
        help: "Open your spaces again after you log out or restart.",
        kind: Kind::Bool,
        default: Initial::Bool(true),
        get: |config| Value::Bool(config.restore.enabled),
    },
    Setting {
        key: "sounds.enabled",
        label: "Play sounds",
        help: "When an agent starts waiting for you, or finishes unseen.",
        kind: Kind::Bool,
        default: Initial::Bool(false),
        get: |config| Value::Bool(config.sounds.enabled),
    },
    Setting {
        key: "tabs.style",
        label: "Tabs",
        help: "Like a browser, numbers close up as tabs end; like Omarchy, they stay and 1-5 always show.",
        kind: Kind::Choice(TAB_STYLES),
        default: Initial::Choice("browser"),
        get: |config| Value::Choice(config.tabs.style.clone()),
    },
    Setting {
        key: "search.windows",
        label: "Space search finds windows too",
        help: "Find space also lists windows by title or app, under their space. Find window always does.",
        kind: Kind::Bool,
        default: Initial::Bool(false),
        get: |config| Value::Bool(config.search.windows),
    },
    Setting {
        key: "browser.profile",
        label: "Open links in",
        help: "The browser profile links open in, in every space that has none of its own. Automatic keeps to the profile a space's windows are in.",
        kind: Kind::BrowserProfile,
        default: Initial::Choice(AUTO),
        get: |config| Value::Choice(config.browser_profile().unwrap_or(AUTO).to_string()),
    },
];

/// The setting `key` names.
pub fn find(key: &str) -> Result<&'static Setting> {
    find_in(SETTINGS, key)
}

fn find_in<'a>(settings: &'a [Setting], key: &str) -> Result<&'a Setting> {
    match settings.iter().find(|setting| setting.key == key) {
        Some(setting) => Ok(setting),
        None => {
            let keys: Vec<&str> = settings.iter().map(|setting| setting.key).collect();
            bail!(
                "there's no setting '{key}' to change: use {}",
                keys.join(", ")
            )
        }
    }
}

/// What `raw` means for a setting, or why it isn't one.
pub fn parse(setting: &Setting, raw: &str) -> Result<Value> {
    parse_with(setting, raw, &ProfileCache::live()).map(|(value, _)| value)
}

/// Parses `raw` for `setting`, returning the value and (for `browser.profile`
/// when a concrete profile is picked) the default browser it belongs to.
fn parse_with(
    setting: &Setting,
    raw: &str,
    profiles: &ProfileCache,
) -> Result<(Value, Option<String>)> {
    let key = setting.key;
    let word = raw.trim();
    match setting.kind {
        Kind::Bool => match word.to_lowercase().as_str() {
            "true" | "on" => Ok((Value::Bool(true), None)),
            "false" | "off" => Ok((Value::Bool(false), None)),
            _ => bail!("'{word}' isn't a value for {key}: use true, false, on or off"),
        },
        Kind::Choice(choices) => {
            let found = choices
                .iter()
                .find(|choice| choice.value.eq_ignore_ascii_case(word));
            match found {
                Some(choice) => Ok((Value::Choice(choice.value.to_string()), None)),
                None => {
                    let values: Vec<&str> = choices.iter().map(|choice| choice.value).collect();
                    bail!(
                        "'{word}' isn't a value for {key}: use {}",
                        values.join(", ")
                    )
                }
            }
        }
        Kind::BrowserProfile => {
            if word.is_empty() || word.eq_ignore_ascii_case(AUTO) {
                return Ok((Value::Choice(AUTO.to_string()), None));
            }
            pick_profile_from(profiles.get(), word)
                .map(|(browser, folder)| (Value::Choice(folder), Some(browser)))
                .map_err(|e| anyhow::anyhow!("'{word}' isn't a value for {key}: {e:#}"))
        }
        Kind::Multi { none, unknown, .. } => {
            let words: Vec<&str> = word
                .split(',')
                .map(str::trim)
                .filter(|word| !word.is_empty())
                .collect();
            if words.iter().any(|w| w.eq_ignore_ascii_case("none")) {
                if !none {
                    bail!("{key} can't be none");
                }
                if words.len() > 1 {
                    bail!("'none' can't go with anything else");
                }
                return Ok((Value::List(Vec::new()), None));
            }
            if words.is_empty() && !none {
                bail!("{key} needs at least one value");
            }
            let known = setting.options_with(profiles);
            let mut values = Vec::new();
            for word in words {
                let word = word.to_lowercase();
                if !known.iter().any(|opt| opt.value == word) {
                    bail!("{}", unknown.replace("{}", &word));
                }
                values.push(word);
            }
            Ok((Value::List(values), None))
        }
    }
}

/// A value as `space-settings get` and `set` say it.
pub fn show(value: &Value) -> String {
    match value {
        Value::Bool(on) => on.to_string(),
        Value::Choice(value) => value.clone(),
        Value::List(values) if values.is_empty() => "none".to_string(),
        Value::List(values) => values.join(","),
    }
}

fn json(value: &Value) -> Json {
    match value {
        Value::Bool(on) => json!(on),
        Value::Choice(value) => json!(value),
        Value::List(values) => json!(values),
    }
}

/// What Spaces uses for each of `selected` (indices into `settings`), as
/// `Config::load` judges the file: as a whole. A file that isn't TOML, or has
/// a value that isn't valid, isn't used at all, so every setting is its
/// default, and each has the `problem` (naming the setting at fault, where it
/// is one). A value that is read as another (a `tabs.style` that is neither
/// style is a browser's) has its `problem` alone, checked only for `selected`
/// so querying an unrelated key never spawns `omarchy-cmd-default-browser`.
fn judge_selected(
    settings: &[Setting],
    selected: &[usize],
    text: &str,
    profiles: &ProfileCache,
) -> Vec<(Value, Option<String>)> {
    let defaults = |why: String| -> Vec<(Value, Option<String>)> {
        selected
            .iter()
            .map(|&i| ((settings[i].get)(&Config::default()), Some(why.clone())))
            .collect()
    };
    let table: toml::Table = match text.parse() {
        Ok(table) => table,
        Err(e) => {
            return defaults(format!(
                "config.toml can't be read ({}), so Spaces uses the defaults until it is fixed",
                e.message()
            ));
        }
    };
    match Config::parse(text, &paths::config_file()) {
        Ok(config) => selected
            .iter()
            .map(|&i| {
                let setting = &settings[i];
                let mut value = (setting.get)(&config);
                let problem = not_a_choice(setting, &table, &value, profiles);
                // A profile that isn't one is Automatic, as `space-open-link`
                // takes it.
                if problem.is_some() && matches!(setting.kind, Kind::BrowserProfile) {
                    value = setting.default.value();
                }
                (value, problem)
            })
            .collect(),
        Err(e) => {
            let bad: Vec<&str> = settings
                .iter()
                .filter(|setting| read_value(setting, &table).is_err())
                .map(|setting| setting.key)
                .collect();
            defaults(if bad.is_empty() {
                format!(
                    "config.toml has a value that isn't valid ({:#}), so Spaces uses the defaults until it is fixed",
                    e.root_cause()
                )
            } else {
                format!(
                    "config.toml has a value for {} that isn't valid, so Spaces uses the defaults until it is fixed; changing it replaces it",
                    bad.join(", ")
                )
            })
        }
    }
}

fn judge_with(
    settings: &[Setting],
    text: &str,
    profiles: &ProfileCache,
) -> Vec<(Value, Option<String>)> {
    let all: Vec<usize> = (0..settings.len()).collect();
    judge_selected(settings, &all, text, profiles)
}

/// Why a choice's value in the file isn't the one in use, when Spaces reads it
/// as another instead of refusing the file (`tabs.style`, `browser.profile`).
fn not_a_choice(
    setting: &Setting,
    table: &toml::Table,
    used: &Value,
    profiles: &ProfileCache,
) -> Option<String> {
    if !matches!(setting.kind, Kind::Choice(_) | Kind::BrowserProfile) {
        return None;
    }
    let section = table.get(setting.section())?;
    let Some(section) = section.as_table() else {
        if matches!(setting.kind, Kind::BrowserProfile) {
            return Some(format!(
                "{} in config.toml can't be read because [{}] isn't a table, so Spaces opens links the automatic way",
                setting.key,
                setting.section()
            ));
        }
        return None;
    };
    let found = section.get(setting.name())?;
    if matches!(setting.kind, Kind::BrowserProfile) {
        let word = found.as_str().map(str::trim);
        if word.is_some_and(|w| w.is_empty() || w.eq_ignore_ascii_case(AUTO)) {
            return None;
        }
        let Some(word) = word else {
            return Some(format!(
                "{} in config.toml isn't one of the browser's profiles, so Spaces opens links the automatic way; changing it replaces it",
                setting.key
            ));
        };
        let stored_browser = section
            .get("profile_browser")
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|b| !b.is_empty());
        return match profiles.get() {
            DefaultProfiles::Unsupported => Some(format!(
                "{} in config.toml is ignored because Omarchy's default browser doesn't have profiles Spaces can read (Chrome, Chromium, Brave or Edge), so Spaces opens links the automatic way",
                setting.key
            )),
            DefaultProfiles::Unreadable { browser } => {
                if let Some(stored) = stored_browser
                    && stored != browser
                {
                    return Some(format!(
                        "{} in config.toml is for {stored}, not {browser}, so Spaces opens links the automatic way; changing it replaces it",
                        setting.key
                    ));
                }
                Some(format!(
                    "{} in config.toml couldn't be checked because {browser}'s Local State couldn't be read, so Spaces opens links the automatic way",
                    setting.key
                ))
            }
            DefaultProfiles::Available { browser, profiles } => {
                if let Some(stored) = stored_browser
                    && stored != browser
                {
                    return Some(format!(
                        "{} in config.toml is for {stored}, not {browser}, so Spaces opens links the automatic way; changing it replaces it",
                        setting.key
                    ));
                }
                if profiles.iter().any(|p| p.folder == word) {
                    return None;
                }
                let named: Vec<&str> = profiles
                    .iter()
                    .filter(|p| p.name.eq_ignore_ascii_case(word))
                    .map(|p| p.folder.as_str())
                    .collect();
                if !named.is_empty() {
                    return Some(format!(
                        "{} in config.toml must be the profile's folder ({}), not its name '{word}', so Spaces opens links the automatic way; changing it replaces it",
                        setting.key,
                        named.join(", ")
                    ));
                }
                Some(format!(
                    "{} in config.toml isn't one of {browser}'s profiles, so Spaces opens links the automatic way; changing it replaces it",
                    setting.key
                ))
            }
        };
    }
    if found
        .as_str()
        .is_some_and(|word| parse_with(setting, word, profiles).is_ok())
    {
        return None;
    }
    Some(format!(
        "{} in config.toml isn't one of its options, so Spaces uses {}; changing it replaces it",
        setting.key,
        show(used)
    ))
}

fn read_text() -> Result<String> {
    let path = paths::config_file();
    match fs::read_to_string(&path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e).with_context(|| format!("can't read {}", paths::tilde(&path))),
    }
}

/// `space-settings get [key]`: what Spaces uses now, the config's or the
/// default, as `Config::load` judges the file (see `judge_selected`), warning
/// of a problem. With no key, every setting: `key = value` lines, or a JSON
/// object.
pub fn get(key: Option<&str>, as_json: bool) -> Result<String> {
    let selected: Vec<usize> = match key {
        Some(key) => {
            let setting = find(key)?;
            vec![SETTINGS.iter().position(|s| s.key == setting.key).unwrap()]
        }
        None => (0..SETTINGS.len()).collect(),
    };
    let text = read_text()?;
    let profiles = ProfileCache::live();
    let judged = judge_selected(SETTINGS, &selected, &text, &profiles);
    let chosen: Vec<(&Setting, &Value)> = selected
        .iter()
        .zip(&judged)
        .map(|(&at, (value, _))| (&SETTINGS[at], value))
        .collect();
    let mut told: Vec<&str> = Vec::new();
    for (_, problem) in &judged {
        if let Some(problem) = problem
            && !told.contains(&problem.as_str())
        {
            eprintln!("space-settings: warning: {problem}");
            told.push(problem);
        }
    }
    Ok(match (key, as_json) {
        (Some(_), true) => serde_json::to_string(&json(chosen[0].1))?,
        (Some(_), false) => show(chosen[0].1),
        (None, true) => {
            let object: serde_json::Map<String, Json> = chosen
                .iter()
                .map(|(setting, value)| (setting.key.to_string(), json(value)))
                .collect();
            serde_json::to_string(&object)?
        }
        (None, false) => chosen
            .iter()
            .map(|(setting, value)| format!("{} = {}", setting.key, show(value)))
            .collect::<Vec<_>>()
            .join("\n"),
    })
}

/// `space-settings set <key> <value>`: writes the setting, touching nothing else
/// in the file, comments included. A value the setting can't have is refused,
/// so a mistake never gets in.
pub fn set(key: &str, raw: &str) -> Result<()> {
    let setting = find(key)?;
    let profiles = ProfileCache::live();
    let (value, browser) = parse_with(setting, raw, &profiles)?;
    edit(setting, Some(&value), browser.as_deref())
}

/// `space-settings unset <key>`: takes the setting out of the file, so it is
/// the default again.
pub fn unset(key: &str) -> Result<()> {
    edit(find(key)?, None, None)
}

fn edit(setting: &Setting, value: Option<&Value>, browser: Option<&str>) -> Result<()> {
    let path = paths::config_file();
    // Two `space-settings` at once, as the panel's and a script's, don't undo
    // each other's change: the read and the write are one step.
    let lock = state::lock(&paths::state_dir(), ".config.lock")?;
    let text = read_text()?;
    let edited = if matches!(setting.kind, Kind::BrowserProfile) {
        with_browser_profile(&text, value, browser)
    } else {
        // The name it had before goes: left in beside it, it would read as a
        // second `enabled`, which Spaces refuses.
        match legacy_name(setting) {
            Some(old) => renamed(&text, setting.section(), old, setting.name()),
            None => Ok(text.clone()),
        }
        .and_then(|text| with_value(&text, setting.section(), setting.name(), value))
    }
    .with_context(|| format!("can't read {}", paths::tilde(&path)))?;
    if edited == text {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("can't make {}", paths::tilde(dir)))?;
    }
    let was = omarchy_spaces::config::tab_style();
    // Through a symlink to the real file, keeping its mode.
    state::write_atomic(&path, &edited)
        .with_context(|| format!("can't save {}", paths::tilde(&path)))?;
    drop(lock);
    // The style of the tabs counts from now: the Lua in Hyprland goes by what
    // `space` has noted of it. Going back to a browser's, the gaps close once
    // (as `space watch` does too, if it's running, so that one's enough).
    let now = omarchy_spaces::config::tab_style();
    if was == omarchy_spaces::config::TabStyle::Omarchy
        && now == omarchy_spaces::config::TabStyle::Browser
        && let Err(e) = omarchy_spaces::commands::tab::renumber()
    {
        eprintln!("space-settings: warning: the tabs couldn't be numbered again: {e:#}");
    }
    Ok(())
}

/// Updates `[browser] profile` together with `[browser] profile_browser` so
/// setting a profile records which browser it belongs to, and setting `auto`
/// or unsetting clears any stale `profile_browser`.
fn with_browser_profile(
    text: &str,
    value: Option<&Value>,
    browser: Option<&str>,
) -> Result<String> {
    let text = with_value(text, "browser", "profile", value)?;
    let browser_val = browser.map(|b| Value::Choice(b.to_string()));
    with_value(&text, "browser", "profile_browser", browser_val.as_ref())
}

fn toml(value: &Value) -> Toml {
    match value {
        Value::Bool(on) => Toml::from(*on),
        Value::Choice(value) => Toml::from(value.as_str()),
        Value::List(values) => {
            let mut array = Array::new();
            for value in values {
                array.push(value.as_str());
            }
            Toml::Array(array)
        }
    }
}

/// The file's text with `[section] name` set, or taken out with `None`, the
/// rest as it was.
fn with_value(text: &str, section: &str, name: &str, value: Option<&Value>) -> Result<String> {
    let mut doc: DocumentMut = text.parse()?;
    let Some(value) = value else {
        let emptied = match doc.get_mut(section).and_then(Node::as_table_like_mut) {
            Some(table) => table.remove(name).is_some() && table.is_empty(),
            None => false,
        };
        if emptied {
            drop_empty(&mut doc, section);
        }
        return Ok(doc.to_string());
    };
    let table = match doc
        .entry(section)
        .or_insert_with(|| Node::Table(Table::new()))
        .as_table_like_mut()
    {
        Some(table) => table,
        None => bail!("{section} isn't a table"),
    };
    let mut new = toml(value);
    // Keeps what is around the old value, such as a comment after it.
    if let Some(old) = table.get(name).and_then(Node::as_value) {
        *new.decor_mut() = old.decor().clone();
    }
    match table.get_mut(name) {
        // In place, so the key keeps the comment above it.
        Some(old) => *old = Node::Value(new),
        None => {
            table.insert(name, Node::Value(new));
        }
    }
    Ok(doc.to_string())
}

/// Takes out `section`, a table or an inline table with nothing left in it,
/// unless a comment is on its own line (`[restore] # why`). What was written
/// above it, a comment on the file, goes to what follows, so it stays.
fn drop_empty(doc: &mut DocumentMut, section: &str) {
    let (prefix, suffix) = match doc.get(section) {
        Some(Node::Table(table)) => (
            table.decor().prefix().and_then(|p| p.as_str()),
            table.decor().suffix().and_then(|p| p.as_str()),
        ),
        Some(Node::Value(Toml::InlineTable(table))) => (
            table.decor().prefix().and_then(|p| p.as_str()),
            table.decor().suffix().and_then(|p| p.as_str()),
        ),
        _ => return,
    };
    if suffix.is_some_and(|text| text.contains('#')) {
        return;
    }
    let above = prefix.filter(|text| text.contains('#')).map(str::to_string);
    let keys: Vec<String> = doc.iter().map(|(key, _)| key.to_string()).collect();
    let next = keys
        .iter()
        .position(|key| key == section)
        .and_then(|at| keys.get(at + 1));
    doc.remove(section);
    let Some(above) = above else { return };
    let following = next.and_then(|key| match doc.get_mut(key) {
        Some(Node::Table(table)) => Some(table.decor_mut()),
        _ => None,
    });
    match following {
        Some(decor) => {
            let old = decor.prefix().and_then(|p| p.as_str()).unwrap_or("");
            decor.set_prefix(format!("{above}{old}"));
        }
        None => {
            let old = doc.trailing().as_str().unwrap_or("");
            let text = format!("{old}{above}");
            doc.set_trailing(text);
        }
    }
}

/// `space-settings schema --json`: every setting, with what it is now, for the
/// panel to draw.
pub fn schema_json() -> Result<String> {
    let path = paths::config_file();
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| format!("can't read {}", paths::tilde(&path))),
    };
    let profiles = ProfileCache::live();
    Ok(serde_json::to_string(&schema_with(
        SETTINGS, &text, &profiles,
    ))?)
}

/// What the config text says of a setting, or the default when it says
/// nothing; or why it can't be read, in which case a bad value anywhere else
/// in the file doesn't count.
/// The file's text with `[section] old` called `new`, its value and what is
/// after it as they were. Nothing changes when `old` isn't there, or `new` is.
fn renamed(text: &str, section: &str, old: &str, new: &str) -> Result<String> {
    let mut doc: DocumentMut = text.parse()?;
    if let Some(table) = doc.get_mut(section).and_then(Node::as_table_mut) {
        if table.contains_key(new) {
            // Both there: `new` stands and `old` goes.
            table.remove(old);
        } else if table.contains_key(old) {
            // In place: the same place among the keys, and the same comments
            // and spacing around it, with only the name changed.
            let keys: Vec<String> = table.iter().map(|(key, _)| key.to_string()).collect();
            let mut entries = Vec::new();
            for key in keys {
                if let Some(entry) = table.remove_entry(&key) {
                    entries.push(entry);
                }
            }
            for (key, item) in entries {
                if key.get() == old {
                    let renamed = Key::new(new).with_leaf_decor(key.leaf_decor().clone());
                    table.insert_formatted(&renamed, item);
                } else {
                    table.insert_formatted(&key, item);
                }
            }
        }
    } else if let Some(table) = doc.get_mut(section).and_then(Node::as_table_like_mut) {
        // An inline table: no comments of its own to keep.
        if table.contains_key(new) {
            table.remove(old);
        } else if let Some(item) = table.remove(old) {
            table.insert(new, item);
        }
    }
    Ok(doc.to_string())
}

/// The name a setting went by in an older config, which still reads as it
/// (`[restore] auto`, 0.4.0, is `enabled`).
fn legacy_name(setting: &Setting) -> Option<&'static str> {
    (setting.key == "restore.enabled").then_some("auto")
}

fn read_value(setting: &Setting, table: &toml::Table) -> Result<Value> {
    let found = match table.get(setting.section()) {
        None => None,
        Some(toml::Value::Table(section)) => section
            .get(setting.name())
            .or_else(|| legacy_name(setting).and_then(|old| section.get(old))),
        Some(_) => bail!("{} isn't a table", setting.section()),
    };
    let Some(found) = found else {
        return Ok((setting.get)(&Config::default()));
    };
    let mut section = toml::Table::new();
    section.insert(setting.name().to_string(), found.clone());
    let mut only = toml::Table::new();
    only.insert(setting.section().to_string(), toml::Value::Table(section));
    let config: Config = toml::Value::Table(only).try_into()?;
    Ok((setting.get)(&config))
}

fn schema_with(settings: &[Setting], text: &str, profiles: &ProfileCache) -> Json {
    let judged = judge_with(settings, text, profiles);
    let sections: Vec<Json> = SECTIONS
        .iter()
        .map(|(id, title, page)| json!({ "id": id, "title": title, "page": page }))
        .collect();
    let settings: Vec<Json> = settings
        .iter()
        .zip(judged)
        .map(|(setting, (value, problem))| {
            let section = setting.section();
            let (title, page) = SECTIONS
                .iter()
                .find(|(id, _, _)| *id == section)
                .map_or((section, section), |(_, title, page)| (*title, *page));
            let mut entry = json!({
                "key": setting.key,
                "section": section,
                "section_title": title,
                "page": page,
                "label": setting.label,
                "help": setting.help,
                "type": setting.kind.name(),
                "default": json(&setting.default.value()),
                "value": json(&value),
            });
            if let Some(problem) = problem {
                entry["problem"] = json!(problem);
            }
            if matches!(setting.kind, Kind::BrowserProfile)
                && let Some(browser) = profiles.get().browser()
            {
                entry["browser"] = json!(browser);
            }
            if !matches!(setting.kind, Kind::Bool) {
                let options: Vec<Json> = setting
                    .options_with(profiles)
                    .into_iter()
                    .filter(|opt| opt.available)
                    .map(|opt| {
                        let mut option = json!({ "value": opt.value, "label": opt.label });
                        if !opt.icon.is_empty() {
                            option["icon"] = json!(opt.icon);
                        }
                        if !opt.group.is_empty() {
                            option["group"] = json!(opt.group);
                        }
                        option
                    })
                    .collect();
                entry["options"] = json!(options);
            }
            if let Kind::Multi { none, groups, .. } = setting.kind {
                entry["none"] = json!(none);
                let groups: Vec<Json> = groups
                    .iter()
                    .map(|group| json!({ "name": group.name, "grid": group.grid }))
                    .collect();
                entry["groups"] = json!(groups);
            }
            entry
        })
        .collect();
    json!({ "version": 1, "sections": sections, "settings": settings })
}

#[cfg(test)]
mod tests {
    use super::*;

    const STYLES: &[Choice] = &[
        Choice {
            value: "browser",
            label: "Like a browser",
        },
        Choice {
            value: "omarchy",
            label: "Like Omarchy",
        },
    ];

    fn words(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }

    fn options() -> Vec<Opt> {
        let opt = |value: &str, label: &str, available: bool| Opt {
            value: value.to_string(),
            label: label.to_string(),
            icon: String::new(),
            available,
            group: if value == "b" {
                "Bs".into()
            } else {
                String::new()
            },
        };
        vec![
            opt("a", "A", true),
            opt("b", "B", true),
            opt("gone", "Gone", false),
        ]
    }

    /// One of each kind, for what the real settings don't have yet.
    static SAMPLE: &[Setting] = &[
        Setting {
            key: "sounds.enabled",
            label: "On",
            help: "",
            kind: Kind::Bool,
            default: Initial::Bool(false),
            get: |config| Value::Bool(config.sounds.enabled),
        },
        Setting {
            key: "tabs.style",
            label: "Tabs",
            help: "How they look.",
            kind: Kind::Choice(STYLES),
            default: Initial::Choice("browser"),
            get: |_| Value::Choice("omarchy".into()),
        },
        Setting {
            key: "tabs.pick",
            label: "Pick",
            help: "",
            kind: Kind::Multi {
                options,
                none: false,
                groups: &[],
                unknown: "no '{}'",
            },
            default: Initial::List(&["a"]),
            get: |_| Value::List(vec!["a".into(), "b".into()]),
        },
        Setting {
            key: "tabs.some",
            label: "Some",
            help: "",
            kind: Kind::Multi {
                options,
                none: true,
                groups: &[Group {
                    name: "Bs",
                    grid: true,
                }],
                unknown: "no '{}'",
            },
            default: Initial::List(&[]),
            get: |_| Value::List(Vec::new()),
        },
    ];

    fn sample(key: &str) -> &'static Setting {
        find_in(SAMPLE, key).unwrap()
    }

    #[test]
    fn every_registered_default_is_the_configs() {
        let config = Config::default();
        for setting in SETTINGS {
            assert_eq!(
                setting.default.value(),
                (setting.get)(&config),
                "{}'s default isn't Config's",
                setting.key
            );
        }
    }

    #[test]
    fn the_registry_is_well_formed() {
        let mut keys = std::collections::BTreeSet::new();
        for setting in SETTINGS {
            assert!(keys.insert(setting.key), "{} twice", setting.key);
            assert!(!setting.section().is_empty() && !setting.name().is_empty());
            assert!(
                SECTIONS.iter().any(|(id, _, _)| *id == setting.section()),
                "{} has no section",
                setting.key
            );
            assert!(!setting.label.is_empty());
            if let Kind::Choice(choices) = setting.kind {
                let Initial::Choice(default) = setting.default else {
                    panic!("{}: a choice's default is one of its options", setting.key);
                };
                assert!(choices.iter().any(|choice| choice.value == default));
            }
        }
        // A section's settings are together.
        let sections: Vec<&str> = SETTINGS.iter().map(|s| s.section()).collect();
        let mut seen: Vec<&str> = Vec::new();
        for section in sections {
            if seen.last() != Some(&section) {
                assert!(!seen.contains(&section), "{section} is split");
                seen.push(section);
            }
        }
        // A page's sections are together too, so a page is one run of settings.
        let mut pages: Vec<&str> = Vec::new();
        for (id, title, page) in SECTIONS {
            assert!(!page.is_empty() && !title.is_empty(), "{id} has no page");
            if pages.last() != Some(page) {
                assert!(!pages.contains(page), "page {page} is split");
                pages.push(page);
            }
        }
    }

    #[test]
    fn the_space_search_finds_windows_only_when_asked() {
        let setting = find("search.windows").unwrap();
        assert!(matches!(setting.kind, Kind::Bool));
        assert_eq!(setting.default.value(), Value::Bool(false));
        assert_eq!((setting.get)(&Config::default()), Value::Bool(false));
        let section = SECTIONS.iter().find(|s| s.0 == "search").unwrap();
        assert_eq!((section.1, section.2), ("Search", "General"));
        let value = parse(setting, "on").unwrap();
        assert_eq!(value, Value::Bool(true));
        let text = with_value("", "search", "windows", Some(&value)).unwrap();
        let config: Config = toml::from_str(&text).unwrap();
        assert_eq!((setting.get)(&config), Value::Bool(true), "{text}");
    }

    #[test]
    fn the_tabs_style_is_the_configs_own() {
        let setting = find("tabs.style").unwrap();
        assert_eq!((setting.get)(&Config::default()), setting.default.value());
        for word in ["browser", "omarchy"] {
            let value = parse(setting, word).unwrap();
            let text = with_value("", "tabs", "style", Some(&value)).unwrap();
            let config: Config = toml::from_str(&text).unwrap();
            assert_eq!((setting.get)(&config), value, "{text}");
        }
        assert!(parse(setting, "chrome").is_err());
        assert_eq!(
            parse(setting, "Omarchy").unwrap(),
            Value::Choice("omarchy".into())
        );
    }

    #[test]
    fn reads_what_each_kind_takes() {
        let parse = |key: &str, raw: &str| parse(sample(key), raw);
        for (raw, on) in [
            ("true", true),
            ("ON", true),
            ("false", false),
            (" off ", false),
        ] {
            assert_eq!(
                parse("sounds.enabled", raw).unwrap(),
                Value::Bool(on),
                "{raw}"
            );
        }
        assert!(parse("sounds.enabled", "maybe").is_err());
        assert!(parse("sounds.enabled", "").is_err());

        assert_eq!(
            parse("tabs.style", "Omarchy").unwrap(),
            Value::Choice("omarchy".into())
        );
        let err = parse("tabs.style", "tabbed").unwrap_err().to_string();
        assert!(err.contains("browser, omarchy"), "{err}");

        let list = |values: &[&str]| Value::List(words(values));
        assert_eq!(parse("tabs.some", "A, b").unwrap(), list(&["a", "b"]));
        assert_eq!(
            parse("tabs.some", "gone").unwrap(),
            list(&["gone"]),
            "known, not offered"
        );
        assert_eq!(parse("tabs.some", "none").unwrap(), list(&[]));
        assert_eq!(parse("tabs.some", "").unwrap(), list(&[]));
        assert!(parse("tabs.some", "none,a").is_err());
        assert_eq!(parse("tabs.some", "c").unwrap_err().to_string(), "no 'c'");
        assert!(parse("tabs.pick", "none").is_err(), "this one has no none");
        assert!(parse("tabs.pick", "").is_err());
        assert_eq!(parse("tabs.pick", "b").unwrap(), list(&["b"]));
    }

    #[test]
    fn shows_values_as_they_are_set() {
        assert_eq!(show(&Value::Bool(true)), "true");
        assert_eq!(show(&Value::Choice("omarchy".into())), "omarchy");
        assert_eq!(
            show(&Value::List(words(&["files", "claude"]))),
            "files,claude"
        );
        assert_eq!(show(&Value::List(Vec::new())), "none");
    }

    #[test]
    fn an_unknown_key_says_which_there_are() {
        let err = find("restore.nothing").unwrap_err().to_string();
        assert!(err.contains("no setting 'restore.nothing'"), "{err}");
        assert!(
            err.contains("restore.enabled") && err.contains("tabs.style"),
            "{err}"
        );
        assert!(find("sounds.done").is_err(), "file only");
    }

    #[test]
    fn edits_only_the_setting() {
        let set = |text: &str, key: &str, value: Value| {
            let setting = sample(key);
            with_value(text, setting.section(), setting.name(), Some(&value)).unwrap()
        };
        let open = |text: &str, values: &[&str]| {
            with_value(text, "new_space", "open", Some(&Value::List(words(values)))).unwrap()
        };
        assert_eq!(open("", &["files"]), "[new_space]\nopen = [\"files\"]\n");
        let text = "# mine\n[restore]\nauto = false # keep\n\n\
                    [new_space]\n# what opens\nopen = [\"terminal\"] # default\nother = 1\n\n\
                    [sounds]\nenabled = true\n";
        let edited = open(text, &["files", "claude"]);
        assert_eq!(
            edited,
            text.replace(
                "open = [\"terminal\"] # default",
                "open = [\"files\", \"claude\"] # default"
            )
        );
        assert!(open(text, &[]).contains("open = [] # default\n"));
        // A table that isn't there yet comes after the rest.
        let edited = open("[sounds]\nenabled = true # on\n", &["terminal"]);
        assert_eq!(
            edited,
            "[sounds]\nenabled = true # on\n\n[new_space]\nopen = [\"terminal\"]\n"
        );
        // Dotted and inline forms are edited in place.
        assert_eq!(
            open("new_space = { open = [\"files\"] }\n", &["terminal"]),
            "new_space = { open = [\"terminal\"] }\n"
        );
        assert!(
            with_value(
                "new_space = 3\n",
                "new_space",
                "open",
                Some(&Value::List(vec![]))
            )
            .is_err()
        );
        assert!(
            with_value(
                "[new_space\n",
                "new_space",
                "open",
                Some(&Value::List(vec![]))
            )
            .is_err()
        );

        // Other kinds, with their comments.
        assert_eq!(
            set(
                "[sounds]\n# loud?\nenabled = false # no\n",
                "sounds.enabled",
                Value::Bool(true)
            ),
            "[sounds]\n# loud?\nenabled = true # no\n"
        );
        assert_eq!(
            set("", "tabs.style", Value::Choice("omarchy".into())),
            "[tabs]\nstyle = \"omarchy\"\n"
        );
    }

    #[test]
    fn the_old_name_is_renamed_in_place_and_never_left_beside_the_new() {
        let text = "[restore]\nauto = false # why\n";
        assert_eq!(
            renamed(text, "restore", "auto", "enabled").unwrap(),
            "[restore]\nenabled = false # why\n"
        );
        // Its place among the keys, and the comment above it, stay.
        let text = "[restore]\n# first\nbrowsers = true\n\n# whether it opens again\nauto = false # why\nagents = true\n";
        assert_eq!(
            renamed(text, "restore", "auto", "enabled").unwrap(),
            "[restore]\n# first\nbrowsers = true\n\n# whether it opens again\nenabled = false # why\nagents = true\n"
        );
        let both = "[restore]\nauto = false\nenabled = true\n";
        assert_eq!(
            renamed(both, "restore", "auto", "enabled").unwrap(),
            "[restore]\nenabled = true\n"
        );
        let none = "[sounds]\nenabled = true\n";
        assert_eq!(renamed(none, "restore", "auto", "enabled").unwrap(), none);
    }

    #[test]
    fn unsets_only_the_setting() {
        let unset =
            |text: &str, section: &str, name: &str| with_value(text, section, name, None).unwrap();
        let text = "# mine\n[restore]\nauto = false # keep\nbrowsers = false\n\n[sounds]\nenabled = true\n";
        assert_eq!(
            unset(text, "restore", "browsers"),
            "# mine\n[restore]\nauto = false # keep\n\n[sounds]\nenabled = true\n"
        );
        // Not there: as it was.
        assert_eq!(unset(text, "restore", "agents"), text);
        assert_eq!(unset(text, "new_space", "open"), text);
        // A table with nothing left goes, unless it has a comment of its own.
        assert_eq!(
            unset(
                "[sounds]\nenabled = true\n\n[restore]\nauto = false\n",
                "restore",
                "auto"
            ),
            "[sounds]\nenabled = true\n"
        );
        assert_eq!(unset("", "restore", "auto"), "");
        assert!(with_value("[restore\n", "restore", "auto", None).is_err());
    }

    fn fake_profiles() -> DefaultProfiles {
        use crate::profiles::Profile;
        DefaultProfiles::Available {
            browser: "google-chrome".into(),
            profiles: vec![
                Profile {
                    folder: "Default".into(),
                    name: "Alex".into(),
                    account: String::new(),
                },
                Profile {
                    folder: "Profile 3".into(),
                    name: "Work".into(),
                    account: String::new(),
                },
            ],
        }
    }

    fn no_browser() -> DefaultProfiles {
        DefaultProfiles::Unsupported
    }

    #[test]
    fn the_schema_says_everything_the_panel_draws() {
        let profiles = ProfileCache::new(&no_browser);
        let schema = schema_with(SAMPLE, "", &profiles);
        assert_eq!(schema["version"], 1);
        let settings = schema["settings"].as_array().unwrap();
        assert_eq!(settings.len(), 4);

        assert_eq!(
            settings[0],
            json!({
                "key": "sounds.enabled", "section": "sounds", "section_title": "Sounds", "page": "General",
                "label": "On", "help": "", "type": "bool", "default": false, "value": false,
            })
        );
        assert_eq!(
            settings[1],
            json!({
                "key": "tabs.style", "section": "tabs", "section_title": "Tabs", "page": "General",
                "label": "Tabs", "help": "How they look.", "type": "choice",
                "default": "browser", "value": "omarchy",
                "options": [
                    { "value": "browser", "label": "Like a browser" },
                    { "value": "omarchy", "label": "Like Omarchy" },
                ],
            })
        );
        assert_eq!(settings[2]["type"], "multi");
        assert_eq!(settings[2]["none"], false);
        assert_eq!(settings[2]["value"], json!(["a", "b"]));
        assert_eq!(
            settings[2]["options"],
            json!([{ "value": "a", "label": "A" }, { "value": "b", "label": "B", "group": "Bs" }]),
            "what isn't available isn't offered, and a group is named"
        );
        assert_eq!(settings[2]["groups"], json!([]));
        assert_eq!(settings[3]["none"], true);
        assert_eq!(
            settings[3]["groups"],
            json!([{ "name": "Bs", "grid": true }])
        );
    }

    #[test]
    fn every_setting_round_trips_through_the_file_and_config() {
        let profiles = ProfileCache::new(&no_browser);
        for setting in SETTINGS {
            let default = setting.default.value();
            let other = match setting.kind {
                Kind::Bool => Value::Bool(default != Value::Bool(true)),
                Kind::Choice(choices) => Value::Choice(
                    choices
                        .iter()
                        .map(|choice| choice.value.to_string())
                        .find(|value| Value::Choice(value.clone()) != default)
                        .expect("a choice has two options"),
                ),
                // Any word is the file's to hold; whether it's a profile is
                // for the judging.
                Kind::BrowserProfile => Value::Choice("Profile 3".into()),
                Kind::Multi { .. } => {
                    let first = setting
                        .options_with(&profiles)
                        .into_iter()
                        .find(|opt| Value::List(vec![opt.value.clone()]) != default);
                    Value::List(vec![first.expect("an option to differ").value])
                }
            };
            assert_ne!(other, default, "{}", setting.key);
            let text = with_value("", setting.section(), setting.name(), Some(&other)).unwrap();
            let config: Config =
                toml::from_str(&text).unwrap_or_else(|e| panic!("{}: {text}: {e}", setting.key));
            assert_eq!(
                (setting.get)(&config),
                other,
                "{} isn't {text}",
                setting.key
            );
        }
    }

    #[test]
    fn a_bad_value_means_the_defaults_everywhere() {
        let profiles = ProfileCache::new(&fake_profiles);
        let bad = schema_with(
            SETTINGS,
            "[sounds]\nenabled = \"yes\"\n[restore]\nauto = false\n",
            &profiles,
        );
        let settings = bad["settings"].as_array().unwrap();
        assert_eq!(settings.len(), SETTINGS.len());
        // As `Config::load` judges it: the file isn't used, so every setting
        // is its default, each saying which value is at fault.
        for entry in settings {
            let default = SETTINGS
                .iter()
                .find(|s| s.key == entry["key"])
                .unwrap()
                .default
                .value();
            assert_eq!(entry["value"], json(&default), "{}", entry["key"]);
            let problem = entry["problem"].as_str().unwrap();
            assert!(
                problem.contains("sounds.enabled") && problem.contains("defaults"),
                "{problem}"
            );
        }

        // Setting it replaces the bad value, and the rest stays.
        let fixed = with_value(
            "[sounds]\nenabled = \"yes\" # hm\n[restore]\nauto = false\n",
            "sounds",
            "enabled",
            Some(&Value::Bool(true)),
        )
        .unwrap();
        assert_eq!(
            fixed,
            "[sounds]\nenabled = true # hm\n[restore]\nauto = false\n"
        );

        // A file that isn't TOML says so on every setting.
        let broken = schema_of_broken(&profiles);
        assert!(
            broken
                .iter()
                .all(|s| s["problem"].as_str().unwrap().contains("can't be read"))
        );

        // A good file has no problem, and its values.
        let good = schema_with(SETTINGS, "[restore]\nauto = false\n", &profiles);
        let good = good["settings"].as_array().unwrap();
        assert!(good.iter().all(|s| s.get("problem").is_none()));
        let auto = good.iter().find(|s| s["key"] == "restore.enabled").unwrap();
        assert_eq!(auto["value"], false);
    }

    #[test]
    fn a_tab_style_that_is_neither_is_a_browsers_with_a_problem_of_its_own() {
        let profiles = ProfileCache::new(&fake_profiles);
        for text in ["[tabs]\nstyle = \"chrome\"\n", "[tabs]\nstyle = 3\n"] {
            let judged = judge_with(
                SETTINGS,
                &format!("[restore]\nauto = false\n{text}"),
                &profiles,
            );
            for (setting, (value, problem)) in SETTINGS.iter().zip(&judged) {
                match setting.key {
                    "tabs.style" => {
                        assert_eq!(*value, Value::Choice("browser".into()));
                        let problem = problem.as_deref().unwrap();
                        assert!(problem.contains("tabs.style"), "{problem}");
                    }
                    // The rest of the file still counts.
                    "restore.enabled" => {
                        assert_eq!(*value, Value::Bool(false));
                        assert!(problem.is_none());
                    }
                    _ => assert!(problem.is_none(), "{}", setting.key),
                }
            }
        }
    }

    #[test]
    fn a_profile_is_picked_by_value_or_name_and_auto_is_the_default() {
        let setting = find("browser.profile").unwrap();
        let profiles = ProfileCache::new(&fake_profiles);
        let take = |word: &str| parse_with(setting, word, &profiles).map(|(v, b)| (show(&v), b));
        assert_eq!(take("auto").unwrap(), ("auto".into(), None));
        assert_eq!(take("AUTO").unwrap(), ("auto".into(), None));
        assert_eq!(
            take("Profile 3").unwrap(),
            ("Profile 3".into(), Some("google-chrome".into()))
        );
        assert_eq!(
            take("work").unwrap(),
            ("Profile 3".into(), Some("google-chrome".into()))
        );
        let e = take("nobody").unwrap_err().to_string();
        assert!(
            e.contains("browser.profile") && e.contains("no profile"),
            "{e}"
        );
        let schema = schema_with(std::slice::from_ref(setting), "", &profiles);
        let entry = &schema["settings"][0];
        assert_eq!(entry["type"], "choice");
        assert_eq!(entry["value"], "auto");
        assert_eq!(entry["options"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn a_profile_that_is_not_there_is_a_problem_of_that_setting_alone() {
        let profiles = ProfileCache::new(&fake_profiles);
        let all = [
            find("browser.profile").unwrap(),
            find("restore.enabled").unwrap(),
        ];
        let settings_vec: Vec<usize> = all
            .iter()
            .map(|s| SETTINGS.iter().position(|x| x.key == s.key).unwrap())
            .collect();
        for text in [
            "[browser]\nprofile = \"Profile 99\"\n[restore]\nauto = false\n",
            "[browser]\nprofile = 5\n[restore]\nauto = false\n",
            "[browser]\nprofile = \"Work\"\n[restore]\nauto = false\n",
            "[browser]\nprofile = \"Profile 3\"\nprofile_browser = \"brave-browser\"\n[restore]\nauto = false\n",
        ] {
            let judged = judge_selected(SETTINGS, &settings_vec, text, &profiles);
            let (value, problem) = &judged[0];
            assert_eq!(*value, Value::Choice(AUTO.into()), "{text}");
            let problem = problem.as_deref().unwrap();
            assert!(problem.contains("browser.profile"), "{problem}");
            // The rest of the file counts.
            assert_eq!(judged[1], (Value::Bool(false), None), "{text}");
        }
        // Hand-written name specifically explains it must be the folder, not deleted.
        let (_, name_problem) = &judge_selected(
            SETTINGS,
            &settings_vec,
            "[browser]\nprofile = \"Work\"\n",
            &profiles,
        )[0];
        let name_problem = name_problem.as_deref().unwrap();
        assert!(
            name_problem.contains("folder (Profile 3)") && name_problem.contains("Work"),
            "{name_problem}"
        );

        for (text, shown) in [
            ("[browser]\nprofile = \"Profile 3\"\n", "Profile 3"),
            (
                "[browser]\nprofile = \"Profile 3\"\nprofile_browser = \"google-chrome\"\n",
                "Profile 3",
            ),
            ("[browser]\nprofile = \"auto\"\n", "auto"),
            ("[browser]\nprofile = \"\"\n", "auto"),
            ("", "auto"),
        ] {
            let (value, problem) = &judge_selected(SETTINGS, &settings_vec, text, &profiles)[0];
            assert_eq!((show(value), problem.as_deref()), (shown.into(), None));
        }
        // Non-Chromium default browser with a folder configured: ticks Automatic
        // and reports it as ignored on browser.profile only.
        let none = ProfileCache::new(&no_browser);
        let judged_none = judge_selected(
            SETTINGS,
            &settings_vec,
            "[browser]\nprofile = \"Profile 3\"\n[restore]\nauto = false\n",
            &none,
        );
        let (value, problem) = &judged_none[0];
        assert_eq!(show(value), "auto");
        let problem = problem.as_deref().unwrap();
        assert!(
            problem.contains("browser.profile") && problem.contains("ignored"),
            "{problem}"
        );
        assert_eq!(judged_none[1], (Value::Bool(false), None));

        // Non-table `browser = "x"` doesn't fail the rest of the config and
        // marks a problem on browser.profile only.
        let judged_non_table = judge_selected(
            SETTINGS,
            &settings_vec,
            "browser = \"x\"\n[restore]\nauto = false\n",
            &profiles,
        );
        assert_eq!(show(&judged_non_table[0].0), "auto");
        assert!(
            judged_non_table[0]
                .1
                .as_deref()
                .unwrap()
                .contains("browser.profile")
        );
        assert_eq!(judged_non_table[1], (Value::Bool(false), None));

        // Unreadable Local State reports a problem and falls back to auto.
        let unreadable = ProfileCache::new(&|| DefaultProfiles::Unreadable {
            browser: "google-chrome".into(),
        });
        let (value, problem) = &judge_selected(
            SETTINGS,
            &settings_vec,
            "[browser]\nprofile = \"Profile 3\"\n",
            &unreadable,
        )[0];
        assert_eq!(show(value), "auto");
        assert!(
            problem.as_deref().unwrap().contains("Local State"),
            "{problem:?}"
        );
    }

    #[test]
    fn unrelated_get_never_queries_browser_and_schema_queries_at_most_once() {
        let calls = std::cell::Cell::new(0);
        let load = || {
            calls.set(calls.get() + 1);
            fake_profiles()
        };
        let restore_idx = SETTINGS
            .iter()
            .position(|s| s.key == "restore.enabled")
            .unwrap();
        let cache = ProfileCache::new(&load);
        let judged = judge_selected(
            SETTINGS,
            &[restore_idx],
            "[browser]\nprofile = \"Profile 3\"\n[restore]\nauto = false\n",
            &cache,
        );
        assert_eq!(judged[0], (Value::Bool(false), None));
        assert_eq!(
            calls.get(),
            0,
            "unrelated key must not spawn default-browser or read Local State"
        );

        let cache = ProfileCache::new(&load);
        let _ = schema_with(SETTINGS, "[browser]\nprofile = \"Profile 3\"\n", &cache);
        assert_eq!(calls.get(), 1, "schema queries the browser at most once");
    }

    #[test]
    fn browser_profile_edit_writes_and_clears_profile_browser() {
        let set_p = with_browser_profile(
            "",
            Some(&Value::Choice("Profile 3".into())),
            Some("google-chrome"),
        )
        .unwrap();
        assert_eq!(
            set_p,
            "[browser]\nprofile = \"Profile 3\"\nprofile_browser = \"google-chrome\"\n"
        );
        let set_auto =
            with_browser_profile(&set_p, Some(&Value::Choice(AUTO.into())), None).unwrap();
        assert_eq!(set_auto, "[browser]\nprofile = \"auto\"\n");
        let unset_all = with_browser_profile(&set_p, None, None).unwrap();
        assert_eq!(unset_all, "");
    }

    fn schema_of_broken(profiles: &ProfileCache) -> Vec<Json> {
        schema_with(SETTINGS, "[restore\nauto = 1\n", profiles)["settings"]
            .as_array()
            .unwrap()
            .clone()
    }

    #[test]
    fn unsetting_the_last_key_drops_the_table_but_keeps_the_file_comment() {
        let unset =
            |text: &str, section: &str, name: &str| with_value(text, section, name, None).unwrap();
        assert_eq!(
            unset("# mine\n[restore]\nauto = false\n", "restore", "auto"),
            "# mine\n"
        );
        assert_eq!(
            unset(
                "# mine\n[restore]\nauto = false\n\n[sounds]\nenabled = true\n",
                "restore",
                "auto"
            ),
            "# mine\n\n[sounds]\nenabled = true\n"
        );
        assert_eq!(unset("restore = { auto = false }\n", "restore", "auto"), "");
        assert_eq!(
            unset(
                "a = 1\nrestore = { auto = false }\nb = 2\n",
                "restore",
                "auto"
            ),
            "a = 1\nb = 2\n"
        );
        assert_eq!(
            unset(
                "restore = { auto = false, agents = true }\n",
                "restore",
                "auto"
            ),
            "restore = { agents = true }\n"
        );
        // A comment on the header's own line stays with it.
        assert_eq!(
            unset("[restore] # why\nauto = false\n", "restore", "auto"),
            "[restore] # why\n"
        );
    }
}
