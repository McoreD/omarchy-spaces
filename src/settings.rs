//! The settings `space config` and the sidebar's Settings screen know: one
//! list, [`SETTINGS`], that both are made from. A setting is its key in
//! `config.toml` (`section.name`), how it is shown, what it can be, its
//! default, and how to read it from [`Config`]. The panel draws whatever
//! `space config schema --json` says, so a new setting is one entry here and
//! the field in `config.rs` it reads; see docs/internals/architecture.md.
//!
//! Settings that are a path or a free string (`sounds.done`, `sounds.waiting`)
//! are not here: they are for the config file.

use std::fs;

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value as Json, json};
use toml_edit::{DocumentMut, Item as Node, Table, Value as Toml};

use crate::config::Config;
use crate::paths;
use crate::state;

/// What a setting is now, or by default.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    /// The value of one of a choice's options.
    Choice(String),
}

/// A setting's default, as a constant.
#[derive(Debug, Clone, Copy)]
pub enum Initial {
    Bool(bool),
    Choice(&'static str),
}

impl Initial {
    pub fn value(self) -> Value {
        match self {
            Initial::Bool(on) => Value::Bool(on),
            Initial::Choice(value) => Value::Choice(value.to_string()),
        }
    }
}

/// One option of a `Choice`.
#[derive(Debug, Clone, Copy)]
pub struct Choice {
    pub value: &'static str,
    pub label: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    /// On or off.
    Bool,
    /// One of a fixed list.
    Choice(&'static [Choice]),
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Bool => "bool",
            Kind::Choice(_) => "choice",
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
}

/// A section's id, its title, and the page (a tab of the panel) it is on. The
/// sections of one page are together, and a page is named by its title.
pub type Section = (&'static str, &'static str, &'static str);

/// The sections, in the order the panel shows them. A page's title is shown
/// once, as its tab; a page of one section shows no section title under it.
pub const SECTIONS: &[Section] = &[
    ("restore", "Restore", "Restore"),
    ("sounds", "Sounds", "Sounds"),
];

/// The settings, in the order the panel shows them, a section's together.
pub static SETTINGS: &[Setting] = &[
    Setting {
        key: "restore.auto",
        label: "Restore on start",
        help: "Open your spaces again after you log out or restart.",
        kind: Kind::Bool,
        default: Initial::Bool(true),
        get: |config| Value::Bool(config.restore.auto),
    },
    Setting {
        key: "restore.agents",
        label: "Agents' conversations",
        help: "Pick them up again where they were.",
        kind: Kind::Bool,
        default: Initial::Bool(true),
        get: |config| Value::Bool(config.restore.agents),
    },
    Setting {
        key: "restore.browsers",
        label: "Browser windows",
        help: "Open them again; off also stops saving the pages you have open.",
        kind: Kind::Bool,
        default: Initial::Bool(true),
        get: |config| Value::Bool(config.restore.browsers),
    },
    Setting {
        key: "sounds.enabled",
        label: "Play sounds",
        help: "When an agent starts waiting for you, or finishes unseen.",
        kind: Kind::Bool,
        default: Initial::Bool(false),
        get: |config| Value::Bool(config.sounds.enabled),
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
    let key = setting.key;
    let word = raw.trim();
    match setting.kind {
        Kind::Bool => match word.to_lowercase().as_str() {
            "true" | "on" => Ok(Value::Bool(true)),
            "false" | "off" => Ok(Value::Bool(false)),
            _ => bail!("'{word}' isn't a value for {key}: use true, false, on or off"),
        },
        Kind::Choice(choices) => {
            let found = choices
                .iter()
                .find(|choice| choice.value.eq_ignore_ascii_case(word));
            match found {
                Some(choice) => Ok(Value::Choice(choice.value.to_string())),
                None => {
                    let values: Vec<&str> = choices.iter().map(|choice| choice.value).collect();
                    bail!(
                        "'{word}' isn't a value for {key}: use {}",
                        values.join(", ")
                    )
                }
            }
        }
    }
}

/// A value as `space config get` and `set` say it.
pub fn show(value: &Value) -> String {
    match value {
        Value::Bool(on) => on.to_string(),
        Value::Choice(value) => value.clone(),
    }
}

fn json(value: &Value) -> Json {
    match value {
        Value::Bool(on) => json!(on),
        Value::Choice(value) => json!(value),
    }
}

/// `space config get [key]`: what is in effect, which is the config's value,
/// or the default when it has none. When the file doesn't load as a whole,
/// Spaces goes by the defaults (`Config::load_or_default`, which says so), so
/// so does this. With no key, every setting, as `key = value` lines or, with
/// `--json`, an object.
pub fn get(key: Option<&str>, as_json: bool) -> Result<String> {
    let config = Config::load_or_default();
    Ok(match key {
        Some(key) => {
            let value = (find(key)?.get)(&config);
            if as_json {
                serde_json::to_string(&json(&value))?
            } else {
                show(&value)
            }
        }
        None => all(SETTINGS, &config, as_json)?,
    })
}

fn all(settings: &[Setting], config: &Config, as_json: bool) -> Result<String> {
    if as_json {
        let object: Map<String, Json> = settings
            .iter()
            .map(|setting| (setting.key.to_string(), json(&(setting.get)(config))))
            .collect();
        return Ok(serde_json::to_string(&object)?);
    }
    let lines: Vec<String> = settings
        .iter()
        .map(|setting| format!("{} = {}", setting.key, show(&(setting.get)(config))))
        .collect();
    Ok(lines.join("\n"))
}

/// `space config set <key> <value>`: writes the setting, touching nothing else
/// in the file, comments included. A value the setting can't have is refused,
/// so a mistake never gets in.
pub fn set(key: &str, raw: &str) -> Result<()> {
    let setting = find(key)?;
    let value = parse(setting, raw)?;
    edit(setting, Some(&value))
}

/// `space config unset <key>`: takes the setting out of the file, so it is
/// the default again.
pub fn unset(key: &str) -> Result<()> {
    edit(find(key)?, None)
}

fn read_text() -> Result<String> {
    let path = paths::config_file();
    match fs::read_to_string(&path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e).with_context(|| format!("can't read {}", paths::tilde(&path))),
    }
}

fn edit(setting: &Setting, value: Option<&Value>) -> Result<()> {
    let path = paths::config_file();
    // Two `space config` at once, as the panel's and a script's, don't undo
    // each other's change.
    let _lock = state::lock(&paths::state_dir(), ".config.lock")?;
    let text = read_text()?;
    let edited = with_value(&text, setting.section(), setting.name(), value)
        .with_context(|| format!("can't read {}", paths::tilde(&path)))?;
    if edited == text {
        return Ok(());
    }
    // Through a symlink to the real file, keeping its mode.
    state::write_atomic(&path, &edited)
        .with_context(|| format!("can't save {}", paths::tilde(&path)))
}

fn toml(value: &Value) -> Toml {
    match value {
        Value::Bool(on) => Toml::from(*on),
        Value::Choice(value) => Toml::from(value.as_str()),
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

/// `space config schema --json`: every setting, with what is in effect, for
/// the panel to draw.
pub fn schema_json() -> Result<String> {
    Ok(serde_json::to_string(&schema(SETTINGS, &read_text()?))?)
}

/// What the config text says of one setting, or why it can't be read.
fn read_value(setting: &Setting, table: &toml::Table) -> Result<Value> {
    let found = match table.get(setting.section()) {
        None => None,
        Some(toml::Value::Table(section)) => section.get(setting.name()),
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

/// Why Spaces isn't using the file, if it isn't: it loads the file as a whole
/// (`Config::load`), and one value it can't read means the defaults for all of
/// them. `None` when it loads.
fn unusable(settings: &[Setting], text: &str) -> Option<String> {
    let table: toml::Table = match text.parse() {
        Ok(table) => table,
        Err(e) => {
            return Some(format!(
                "config.toml can't be read ({}), so Spaces is using the defaults until it is fixed",
                e.message()
            ));
        }
    };
    let why = toml::from_str::<Config>(text).err()?;
    let culprit = settings
        .iter()
        .find(|setting| read_value(setting, &table).is_err());
    Some(match culprit {
        Some(setting) => format!(
            "config.toml has a value for {} that isn't valid, so Spaces is using the defaults until it is fixed; changing it here replaces it",
            setting.key
        ),
        None => format!(
            "config.toml has a value that isn't valid ({}), so Spaces is using the defaults until it is fixed",
            why.message()
        ),
    })
}

fn schema(settings: &[Setting], text: &str) -> Json {
    let problem = unusable(settings, text);
    let config = if problem.is_some() {
        Config::default()
    } else {
        toml::from_str(text).unwrap_or_default()
    };
    let settings: Vec<Json> = settings
        .iter()
        .map(|setting| {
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
                "value": json(&(setting.get)(&config)),
            });
            if let Some(problem) = &problem {
                entry["problem"] = json!(problem);
            }
            if let Kind::Choice(choices) = setting.kind {
                let options: Vec<Json> = choices
                    .iter()
                    .map(|choice| json!({ "value": choice.value, "label": choice.label }))
                    .collect();
                entry["options"] = json!(options);
            }
            entry
        })
        .collect();
    json!({ "version": 1, "settings": settings })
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
            key: "demo.style",
            label: "Style",
            help: "How they look.",
            kind: Kind::Choice(STYLES),
            default: Initial::Choice("browser"),
            get: |_| Value::Choice("omarchy".into()),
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
        for setting in SETTINGS.iter().chain(SAMPLE) {
            keys.insert(setting.key);
            assert!(!setting.section().is_empty() && !setting.name().is_empty());
            assert!(!setting.label.is_empty());
            if let Kind::Choice(choices) = setting.kind {
                let Initial::Choice(default) = setting.default else {
                    panic!("{}: a choice's default is one of its options", setting.key);
                };
                assert!(choices.iter().any(|choice| choice.value == default));
            }
        }
        for setting in SETTINGS {
            assert!(
                SECTIONS.iter().any(|(id, _, _)| *id == setting.section()),
                "{} has no section",
                setting.key
            );
        }
        // A section's settings are together.
        let mut seen: Vec<&str> = Vec::new();
        for section in SETTINGS.iter().map(|s| s.section()) {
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
            parse("demo.style", "Omarchy").unwrap(),
            Value::Choice("omarchy".into())
        );
        let err = parse("demo.style", "tabbed").unwrap_err().to_string();
        assert!(err.contains("browser, omarchy"), "{err}");
    }

    #[test]
    fn shows_values_as_they_are_set() {
        assert_eq!(show(&Value::Bool(true)), "true");
        assert_eq!(show(&Value::Choice("omarchy".into())), "omarchy");
    }

    #[test]
    fn an_unknown_key_says_which_there_are() {
        let err = find("restore.nothing").unwrap_err().to_string();
        assert!(err.contains("no setting 'restore.nothing'"), "{err}");
        assert!(
            err.contains("restore.auto") && err.contains("sounds.enabled"),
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
        let on = |text: &str| set(text, "sounds.enabled", Value::Bool(true));
        assert_eq!(on(""), "[sounds]\nenabled = true\n");
        let text = "# mine\n[restore]\nauto = false # keep\n\n\
                    [sounds]\n# loud?\nenabled = false # no\nother = 1\n\n\
                    [tail]\nx = 1\n";
        assert_eq!(
            on(text),
            text.replace("enabled = false # no", "enabled = true # no")
        );
        // A table that isn't there yet comes after the rest.
        assert_eq!(
            on("[restore]\nauto = true # on\n"),
            "[restore]\nauto = true # on\n\n[sounds]\nenabled = true\n"
        );
        // Dotted and inline forms are edited in place.
        assert_eq!(
            on("sounds = { enabled = false }\n"),
            "sounds = { enabled = true }\n"
        );
        assert!(
            with_value(
                "sounds = 3\n",
                "sounds",
                "enabled",
                Some(&Value::Bool(true))
            )
            .is_err()
        );
        assert!(with_value("[sounds\n", "sounds", "enabled", Some(&Value::Bool(true))).is_err());
        assert_eq!(
            set("", "demo.style", Value::Choice("omarchy".into())),
            "[demo]\nstyle = \"omarchy\"\n"
        );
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
        assert_eq!(unset(text, "sounds", "done"), text);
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

    #[test]
    fn the_schema_says_everything_the_panel_draws() {
        let schema = schema(SAMPLE, "");
        assert_eq!(schema["version"], 1);
        assert!(schema.get("sections").is_none());
        let settings = schema["settings"].as_array().unwrap();
        assert_eq!(settings.len(), 2);
        assert_eq!(
            settings[0],
            json!({
                "key": "sounds.enabled", "section": "sounds", "section_title": "Sounds", "page": "Sounds",
                "label": "On", "help": "", "type": "bool", "default": false, "value": false,
            })
        );
        assert_eq!(
            settings[1],
            json!({
                "key": "demo.style", "section": "demo", "section_title": "demo", "page": "demo",
                "label": "Style", "help": "How they look.", "type": "choice",
                "default": "browser", "value": "omarchy",
                "options": [
                    { "value": "browser", "label": "Like a browser" },
                    { "value": "omarchy", "label": "Like Omarchy" },
                ],
            })
        );
    }

    #[test]
    fn every_setting_round_trips_through_the_file_and_config() {
        for setting in SETTINGS.iter() {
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
        let broken = schema(
            SETTINGS,
            "[sounds]\nenabled = \"yes\"\n[restore]\nauto = false\n",
        );
        let settings = broken["settings"].as_array().unwrap();
        assert_eq!(settings.len(), SETTINGS.len());
        for entry in settings {
            // Spaces loads the file whole, so this is what is in effect.
            assert_eq!(entry["value"], entry["default"], "{entry}");
            let problem = entry["problem"].as_str().unwrap();
            assert!(
                problem.contains("sounds.enabled") && problem.contains("using the defaults"),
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

        // A value that isn't one of ours, or isn't TOML, says so too.
        for text in ["[sounds]\ndone = 3\n", "[restore\nauto = 1\n"] {
            let bad = schema(SETTINGS, text);
            for entry in bad["settings"].as_array().unwrap() {
                assert_eq!(entry["value"], entry["default"]);
                assert!(entry["problem"].as_str().unwrap().contains("defaults"));
            }
        }
        // A good file has no problem, and its values.
        let good = schema(SETTINGS, "[restore]\nauto = false\n");
        let settings = good["settings"].as_array().unwrap();
        assert_eq!(settings[0]["value"], false);
        assert!(settings.iter().all(|s| s.get("problem").is_none()));
    }

    #[test]
    fn lists_every_setting_for_scripts() {
        let mut config = Config::default();
        config.restore.auto = false;
        assert_eq!(
            all(SETTINGS, &config, false).unwrap(),
            "restore.auto = false\nrestore.agents = true\nrestore.browsers = true\nsounds.enabled = false"
        );
        let object: Json = serde_json::from_str(&all(SETTINGS, &config, true).unwrap()).unwrap();
        assert_eq!(
            object,
            json!({
                "restore.auto": false, "restore.agents": true,
                "restore.browsers": true, "sounds.enabled": false,
            })
        );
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
