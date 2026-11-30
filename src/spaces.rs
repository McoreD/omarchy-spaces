//! Spaces: what Spaces remembers about each one, in
//! `~/.local/state/omarchy-spaces/spaces.json`.
//!
//! A space is a set of Hyprland workspaces, `<id>:1` to `<id>:10`, and with
//! `tabs.style = "browser"` lives as long as they do: when its last window
//! closes and you leave it, Hyprland drops its workspaces and the space is
//! gone. Hyprland is the source of truth for which spaces exist and their
//! windows; this file only adds what Hyprland can't hold. Entries for spaces
//! Hyprland no longer has are pruned whenever the live list is read.
//!
//! With `tabs.style = "omarchy"` an empty space is kept instead, until it is
//! closed explicitly: its entry stays, and the spaces listed are those
//! Hyprland has and those with an entry. A closing space (`Entry::closing`)
//! is the exception, so that its entry isn't made again while its windows
//! are still on their way out.
//!
//! An id is a space's for good: no other is ever given it, and the space gets
//! it back when it's restored (`restore.rs`). So what's still kept by an id,
//! here, in `last` or in a script, is never taken for another space's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};

use crate::folder::Folder;
use crate::name;
use crate::state;

/// The version of `spaces.json`. Goes up when it changes in a way that an
/// older `space` would read wrong; a new field that it can do without isn't
/// one.
const VERSION: u32 = 1;

/// What Spaces remembers about one space.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The name you gave it. Without one, it is called after its folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The icon you picked for its badge: a glyph, an emoji, or an image file
    /// path, in place of the letters of its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The browser profile its links open in, from before it was kept as the
    /// meta key `browser.profile`. Only read: `Store::read` moves it to meta
    /// (`fold_browser_profile`), and it is not written again.
    #[serde(default, skip_serializing)]
    pub browser_profile: Option<String>,
    /// The browser that `browser_profile` belongs to, from before it was kept
    /// as `browser.profile_browser`. Only read, like it.
    #[serde(default, skip_serializing)]
    pub browser_profile_browser: Option<String>,
    /// Opaque metadata owned by external scripts, plugins, or agents. Persisted
    /// across restarts and left untouched by Spaces.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub meta: BTreeMap<String, serde_json::Value>,
    /// The folder of the terminal it follows, last time it was seen; where
    /// it started before that. New terminals in it open here.
    #[serde(flatten)]
    pub folder: Option<Folder>,
    /// The address of the terminal window it follows: its first one, kept
    /// while that window lives, so the name doesn't change with focus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
    /// Its place in the sidebar, lowest first; 0 for none yet. A new space's
    /// is when it was made, in Unix milliseconds, so it comes last and keeps
    /// its place as names change. Moving a space (`space reorder`) hands the
    /// spaces' places out again, in the new order.
    #[serde(default, alias = "created", skip_serializing_if = "is_zero")]
    pub order: u64,
    /// The names you gave its tabs, by what their workspaces are numbered, as
    /// every monitor has its own tab 3 (3 and 13). A tab without one is called
    /// after its most recently focused window. A name lasts as long as its
    /// tab: when Hyprland drops the workspace, the name goes with it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tabs: BTreeMap<u8, String>,
    /// When `space close` marked a space Hyprland still had, in Unix
    /// milliseconds, with `tabs.style = "omarchy"`: it isn't kept while its
    /// windows are on their way out, so the watcher doesn't make it again.
    /// It lapses after `CLOSING` (an app asked to save, and it was
    /// cancelled), and so doesn't outlast a restart.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub closing: u64,
    /// A space made with something to open that hasn't shown a window yet:
    /// not kept until it has, so one whose window never came ends.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fresh: bool,
    /// Marked while the style keeps empty spaces. Only an entry with it is
    /// held back from a browser's pruning when the config can't be trusted,
    /// and one that was never kept goes as it always did.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
}

/// How long a space is closing: longer than apps take to close.
pub const CLOSING: u64 = 30_000;

impl Entry {
    /// Whether it was marked closing lately enough to count.
    pub fn is_closing(&self, now: u64) -> bool {
        self.closing != 0 && now.saturating_sub(self.closing) < CLOSING
    }
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    #[serde(default)]
    version: u32,
    /// The number of the next new space's id. 0 in files from before ids were
    /// kept from being used again.
    #[serde(default)]
    next: u32,
    #[serde(default)]
    spaces: BTreeMap<String, Entry>,
}

#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    pub spaces: BTreeMap<String, Entry>,
    next: u32,
    /// What was read, to write only when something changed.
    read: BTreeMap<String, Entry>,
    read_next: u32,
    /// Whether a kept space was dropped, so that what was there is first
    /// copied aside when it is saved.
    dropped_kept: bool,
    /// Held to save it. A failure to lock only matters then.
    lock: Result<std::fs::File>,
}

impl Store {
    /// Reads it, to look at.
    pub fn load(state_dir: &Path) -> Result<Self> {
        Self::read(state_dir, Err(anyhow!("it was only read")))
    }

    /// Reads it, to change and save: other processes wait to do the same
    /// until it's dropped, so changes made at once are all kept.
    pub fn lock(state_dir: &Path) -> Result<Self> {
        Self::read(state_dir, state::lock(state_dir, ".spaces.lock"))
    }

    fn read(state_dir: &Path, mut lock: Result<std::fs::File>) -> Result<Self> {
        let path = state_dir.join("spaces.json");
        let text = state::read_optional(&path)?;
        let file = if text.trim().is_empty() {
            File::default()
        } else {
            state::parse(&text, VERSION).unwrap_or_else(|e| {
                // One that's going to be saved over is put aside first. Not
                // locked, it may be another by now, and stays.
                if lock.is_ok()
                    && let Err(e) = state::put_aside(&path, &e)
                {
                    lock = Err(e);
                }
                File::default()
            })
        };
        // Read as it is, so that the next save writes it back as meta.
        let read = file.spaces.clone();
        let mut spaces = file.spaces;
        for entry in spaces.values_mut() {
            fold_browser_profile(
                &mut entry.meta,
                &mut entry.browser_profile,
                &mut entry.browser_profile_browser,
            );
        }
        Ok(Self {
            path,
            read,
            spaces,
            next: file.next,
            read_next: file.next,
            dropped_kept: false,
            lock,
        })
    }

    /// What the file holds, without the changes not saved yet.
    pub fn saved(&self) -> &BTreeMap<String, Entry> {
        &self.read
    }

    /// Whether some space is marked kept.
    pub fn has_kept(&self) -> bool {
        self.spaces.values().any(|entry| entry.kept)
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.spaces.get(id)
    }

    pub fn entry(&mut self, id: &str) -> &mut Entry {
        self.spaces.entry(id.to_string()).or_default()
    }

    /// Forgets spaces Hyprland no longer has, except, when `keep` (the
    /// Omarchy style of tabs), those that aren't being closed and have shown
    /// a window: an empty space is kept until you close it. With the
    /// browser style, a kept one goes only when `release` says that style was
    /// chosen (a config that is missing or cut short reads as a browser's
    /// without anyone having chosen it); otherwise it waits, unlisted. `home`
    /// is always there. A kept space that goes is noted for `save`.
    pub fn prune(&mut self, live: &BTreeSet<String>, keep: bool, release: bool, now: u64) {
        for entry in self.spaces.values_mut() {
            if entry.closing != 0 && !entry.is_closing(now) {
                entry.closing = 0;
            }
        }
        let mut dropped = false;
        self.spaces.retain(|id, entry| {
            let stays = id == name::HOME
                || live.contains(id)
                || if keep {
                    !entry.is_closing(now) && !entry.fresh
                } else {
                    entry.kept && !release
                };
            dropped |= !stays && entry.kept;
            stays
        });
        self.dropped_kept |= dropped;
        if !keep && release {
            for entry in self.spaces.values_mut() {
                entry.kept = false;
                entry.closing = 0;
                entry.fresh = false;
            }
        }
    }

    /// An id for a new space: `s1`, `s2`, ..., the next that never was one's.
    /// `taken` are those in use, which may not all have an entry.
    pub fn fresh_id(&mut self, taken: &BTreeSet<String>) -> String {
        let first = self.next.max(1);
        let (n, id) = (first..)
            .map(|n| (n, format!("s{n}")))
            .find(|(_, id)| !taken.contains(id) && !self.spaces.contains_key(id))
            .expect("some id is free");
        self.next = n.saturating_add(1);
        id
    }

    /// Gives a restored space its id back, unless it's in use.
    pub fn claim_id(&mut self, id: &str, taken: &BTreeSet<String>) -> bool {
        let Some(number) = name::id_number(id).filter(|_| !taken.contains(id)) else {
            return false;
        };
        self.next = self.next.max(number.saturating_add(1));
        true
    }

    pub fn save(&mut self) -> Result<()> {
        if self.spaces == self.read && self.next == self.read_next {
            return Ok(());
        }
        if let Err(e) = &self.lock {
            bail!("can't save {}: {e:#}", self.path.display());
        }
        if self.dropped_kept {
            back_up(&self.path);
        }
        let text = serde_json::to_string_pretty(&File {
            version: VERSION,
            next: self.next,
            spaces: self.spaces.clone(),
        })?;
        state::write_atomic(&self.path, &(text + "\n"))
            .with_context(|| format!("can't save {}", self.path.display()))?;
        self.read = self.spaces.clone();
        self.read_next = self.next;
        self.dropped_kept = false;
        Ok(())
    }
}

/// How many copies of `spaces.json` are kept from before kept spaces went.
const BACKUPS: usize = 5;

/// Copies `spaces.json` to `spaces.json.bak-<time>` before it is saved
/// without spaces that were kept, and keeps the last few. To get them back,
/// stop `space watch`, copy a backup over `spaces.json`, and set `tabs.style`
/// to `omarchy` before it starts again.
fn back_up(path: &Path) {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let aside = path.with_file_name(format!("{name}.bak-{}", state::now()));
    if let Err(e) = std::fs::copy(path, &aside) {
        if e.kind() != std::io::ErrorKind::NotFound {
            eprintln!("space: warning: can't back up {}: {e}", path.display());
        }
        return;
    }
    let (Some(dir), prefix) = (path.parent(), format!("{name}.bak-")) else {
        return;
    };
    let mut copies: Vec<(u64, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            let file = f.file_name();
            let at = file.to_str()?.strip_prefix(&prefix)?.parse().ok()?;
            Some((at, f.path()))
        })
        .collect();
    copies.sort();
    let extra = copies.len().saturating_sub(BACKUPS);
    for (_, old) in copies.into_iter().take(extra) {
        let _ = std::fs::remove_file(old);
    }
}

/// A name you give a space: any text, trimmed, on one line. Empty clears it.
pub fn clean_name(raw: &str) -> Result<Option<String>> {
    let name = raw.trim();
    if name.chars().any(char::is_control) {
        bail!("a name has to fit on one line");
    }
    if name.chars().count() > 64 {
        bail!("'{name}' is longer than 64 characters");
    }
    Ok((!name.is_empty()).then(|| name.to_string()))
}

/// Maximum number of metadata keys stored on one space.
pub const MAX_META_KEYS: usize = 64;
/// Maximum serialized byte size of one metadata value.
pub const MAX_META_VALUE_BYTES: usize = 64 * 1024;

/// The meta keys that hold a space's browser profile: its folder (`Default`,
/// `Profile 3`) and the browser (`google-chrome`) it belongs to. Spaces doesn't
/// read them: the fork's `space-open-link` does.
pub const BROWSER_PROFILE_KEY: &str = "browser.profile";
pub const BROWSER_PROFILE_BROWSER_KEY: &str = "browser.profile_browser";

/// Moves a browser profile that was kept in its own fields (`spaces.json` and
/// sessions from before it was meta) into `meta`, without replacing what meta
/// has already.
pub fn fold_browser_profile(
    meta: &mut BTreeMap<String, serde_json::Value>,
    profile: &mut Option<String>,
    browser: &mut Option<String>,
) {
    let (profile, browser) = (profile.take(), browser.take());
    if let Some(profile) = profile.filter(|p| !p.is_empty())
        && !meta.contains_key(BROWSER_PROFILE_KEY)
    {
        meta.insert(
            BROWSER_PROFILE_KEY.into(),
            serde_json::Value::String(profile),
        );
        if let Some(browser) = browser.filter(|b| !b.is_empty())
            && !meta.contains_key(BROWSER_PROFILE_BROWSER_KEY)
        {
            meta.insert(
                BROWSER_PROFILE_BROWSER_KEY.into(),
                serde_json::Value::String(browser),
            );
        }
    }
}

/// A metadata key: non-empty, no whitespace or control characters.
pub fn clean_meta_key(raw: &str) -> Result<String> {
    let key = raw.trim();
    if key.is_empty() {
        bail!("a metadata key can't be empty");
    }
    if key.chars().any(|c| c.is_control() || c.is_whitespace()) {
        bail!("metadata key '{key}' can't contain spaces or control characters");
    }
    if key.chars().count() > 128 {
        bail!("metadata key '{key}' is longer than 128 characters");
    }
    Ok(key.to_string())
}

/// Ensures a metadata value fits within the per-value size cap.
pub fn validate_meta_value(value: &serde_json::Value) -> Result<()> {
    let len = serde_json::to_string(value)?.len();
    if len > MAX_META_VALUE_BYTES {
        bail!("metadata value is larger than {MAX_META_VALUE_BYTES} bytes");
    }
    Ok(())
}

const IMAGE_EXTENSIONS: &[&str] = &["png", "svg", "jpg", "jpeg", "webp", "ico"];

fn is_image_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            IMAGE_EXTENSIONS
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        })
}

fn looks_like_path(raw: &str) -> bool {
    raw.starts_with(['/', '~'])
        || raw.starts_with("./")
        || raw.starts_with("../")
        || raw.starts_with("file://")
        || is_image_extension(Path::new(raw))
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn clean_image_icon(raw: &str) -> Result<String> {
    let stripped = raw
        .strip_prefix("file://localhost")
        .or_else(|| raw.strip_prefix("file://"))
        .map(percent_decode);
    let expanded = crate::paths::expand(stripped.as_deref().unwrap_or(raw));
    let path = if expanded.is_absolute() {
        expanded
    } else {
        std::env::current_dir()
            .context("can't read the current folder")?
            .join(expanded)
    };
    let canonical = std::fs::canonicalize(&path)
        .with_context(|| format!("no image file {}", crate::paths::tilde(&path)))?;
    if !canonical.is_file() {
        bail!("{} is not a file", crate::paths::tilde(&canonical));
    }
    if !is_image_extension(&canonical) {
        bail!("an image icon must be a png, svg, jpg, jpeg, webp, or ico file");
    }
    canonical
        .to_str()
        .map(str::to_string)
        .ok_or_else(|| anyhow!("image path is not valid UTF-8"))
}

/// An icon you give a space: a Nerd Font glyph, an emoji (which can take
/// several characters, as `👩‍💻` is three), or a path to an image file
/// (`png`, `svg`, `jpg`, `jpeg`, `webp`, `ico`). Empty clears it.
pub fn clean_icon(raw: &str) -> Result<Option<String>> {
    let icon = raw.trim();
    if icon.is_empty() {
        return Ok(None);
    }
    if icon.chars().any(char::is_control) {
        bail!("an icon has to fit on one line");
    }
    if looks_like_path(icon) {
        return clean_image_icon(icon).map(Some);
    }
    if icon.chars().any(char::is_whitespace) {
        bail!("an icon is one glyph or emoji (without spaces), or an image file");
    }
    if icon.chars().count() > 16 {
        bail!("'{icon}' is too long for an icon: use one glyph, emoji, or image file");
    }
    Ok(Some(icon.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_prunes() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::lock(dir.path()).unwrap();
        assert!(store.spaces.is_empty());
        store.entry("s1").name = Some("Japanese".into());
        store.entry("s1").icon = Some("🗾".into());
        store.entry("s2").folder = Some(Folder::here("/p/mail"));
        store.entry("s2").tabs.insert(3, "server".into());
        store.entry("home").tabs.insert(13, "mail".into());
        store.save().unwrap();
        drop(store);

        let mut store = Store::load(dir.path()).unwrap();
        assert_eq!(store.get("s1").unwrap().name.as_deref(), Some("Japanese"));
        assert_eq!(store.get("s1").unwrap().icon.as_deref(), Some("🗾"));
        assert_eq!(
            store.get("s2").unwrap().folder,
            Some(Folder::here("/p/mail"))
        );
        assert_eq!(store.get("s2").unwrap().tabs[&3], "server");

        let live: BTreeSet<String> = ["s2".to_string(), "s4".to_string()].into();
        store.prune(&live, false, false, 0);
        assert_eq!(store.spaces.keys().collect::<Vec<_>>(), ["home", "s2"]);
    }

    #[test]
    fn keeps_empty_spaces_with_the_omarchy_style_unless_they_are_closing() {
        let dir = tempfile::tempdir().unwrap();
        let now = 1_000_000;
        let mut store = Store::lock(dir.path()).unwrap();
        for id in ["s1", "s2", "s3", "s4", "home"] {
            store.entry(id).name = Some(id.into());
            store.entry(id).kept = true;
        }
        store.entry("s3").closing = now - 10;
        store.entry("s4").fresh = true;
        let live: BTreeSet<String> = ["s1".to_string()].into();
        let all = store.spaces.clone();

        // A browser's, chosen: only what Hyprland has, and nothing is kept.
        store.prune(&live, false, true, now);
        assert_eq!(store.spaces.keys().collect::<Vec<_>>(), ["home", "s1"]);
        assert!(!store.get("s1").unwrap().kept);
        assert!(store.dropped_kept);

        // Unchosen, the kept ones wait; one never kept goes.
        store.spaces = all.clone();
        store.entry("s2").kept = false;
        store.prune(&live, false, false, now);
        assert_eq!(
            store.spaces.keys().collect::<Vec<_>>(),
            ["home", "s1", "s3", "s4"].map(|s| s)
        );

        // Omarchy's: the empty ones stay, but not what is closing or never
        // had a window.
        store.spaces = all;
        store.prune(&live, true, false, now);
        assert_eq!(
            store.spaces.keys().collect::<Vec<_>>(),
            ["home", "s1", "s2"]
        );
        assert_eq!(store.get("s2").unwrap().name.as_deref(), Some("s2"));

        // A close that was cancelled lapses.
        store.entry("s2").closing = now - CLOSING - 1;
        store.prune(&BTreeSet::new(), true, false, now);
        assert_eq!(store.get("s2").unwrap().closing, 0);
        store.entry("s2").closing = now - 1;
        store.prune(&BTreeSet::new(), true, false, now);
        assert!(
            store.get("s2").is_none(),
            "closing, and Hyprland has dropped it"
        );
    }

    #[test]
    fn a_browser_profile_kept_in_its_own_fields_becomes_meta() {
        let dir = tempfile::tempdir().unwrap();
        // Before the profile was meta: its own fields, and a bare one with no
        // browser; and a space that has meta already, which wins.
        std::fs::write(
            dir.path().join("spaces.json"),
            r#"{"version":1,"next":4,"spaces":{
                "s1":{"name":"a","browser_profile":"Profile 3","browser_profile_browser":"google-chrome"},
                "s2":{"browser_profile":"Default"},
                "s3":{"browser_profile":"Old","meta":{"browser.profile":"New"}}}}"#,
        )
        .unwrap();
        // Read only: meta has it already.
        let store = Store::load(dir.path()).unwrap();
        let meta = |id: &str, key: &str| store.get(id).unwrap().meta.get(key).cloned();
        assert_eq!(meta("s1", BROWSER_PROFILE_KEY), Some("Profile 3".into()));
        assert_eq!(
            meta("s1", BROWSER_PROFILE_BROWSER_KEY),
            Some("google-chrome".into())
        );
        assert_eq!(meta("s2", BROWSER_PROFILE_KEY), Some("Default".into()));
        assert_eq!(meta("s2", BROWSER_PROFILE_BROWSER_KEY), None);
        assert_eq!(meta("s3", BROWSER_PROFILE_KEY), Some("New".into()));
        drop(store);
        // The next save writes meta, and the old fields are gone from the file.
        let mut store = Store::lock(dir.path()).unwrap();
        store.save().unwrap();
        drop(store);
        let text = std::fs::read_to_string(dir.path().join("spaces.json")).unwrap();
        assert!(!text.contains("\"browser_profile"), "{text}");
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(file["spaces"]["s1"]["meta"]["browser.profile"], "Profile 3");
        assert_eq!(
            file["spaces"]["s1"]["meta"]["browser.profile_browser"],
            "google-chrome"
        );
        assert_eq!(file["spaces"]["s2"]["meta"]["browser.profile"], "Default");
        assert_eq!(file["spaces"]["s3"]["meta"]["browser.profile"], "New");
        // Removed again, it stays removed.
        let mut store = Store::lock(dir.path()).unwrap();
        store.entry("s1").meta.remove(BROWSER_PROFILE_KEY);
        store.save().unwrap();
        drop(store);
        let store = Store::load(dir.path()).unwrap();
        assert_eq!(store.get("s1").unwrap().meta.get(BROWSER_PROFILE_KEY), None);
    }

    #[test]
    fn a_save_that_drops_kept_spaces_backs_the_file_up_first() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::lock(dir.path()).unwrap();
        store.entry("s1").kept = true;
        store.entry("s2");
        store.save().unwrap();
        let text = std::fs::read_to_string(dir.path().join("spaces.json")).unwrap();
        let backups = |dir: &Path| {
            std::fs::read_dir(dir)
                .unwrap()
                .flatten()
                .filter(|f| f.file_name().to_string_lossy().contains(".bak-"))
                .map(|f| f.path())
                .collect::<Vec<_>>()
        };
        assert!(backups(dir.path()).is_empty(), "nothing dropped yet");

        // A space that was never kept goes without a copy.
        store.prune(&BTreeSet::from(["s1".to_string()]), false, false, 5);
        store.save().unwrap();
        assert!(backups(dir.path()).is_empty());

        store.prune(&BTreeSet::new(), false, true, 5);
        store.entry("s9").kept = true;
        store.dropped_kept = true;
        store.save().unwrap();
        let copies = backups(dir.path());
        assert_eq!(copies.len(), 1);
        let kept = std::fs::read_to_string(&copies[0]).unwrap();
        assert!(
            kept.contains("s1") && kept != text.replace("s2", ""),
            "{kept}"
        );

        // Only the last few are kept.
        for _ in 0..8 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            store.dropped_kept = true;
            store.entry("s9").name = Some(state::now().to_string());
            store.save().unwrap();
        }
        assert_eq!(backups(dir.path()).len(), BACKUPS);
    }

    #[test]
    fn a_kept_space_keeps_its_id_from_new_spaces() {
        let dir = tempfile::tempdir().unwrap();
        let set = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect();
        let mut store = Store::lock(dir.path()).unwrap();
        let first = store.fresh_id(&set(&[]));
        store.entry(&first).name = Some("kept".into());
        store.save().unwrap();
        drop(store);

        // Nothing of it in Hyprland, but still its own.
        let mut store = Store::lock(dir.path()).unwrap();
        assert_ne!(store.fresh_id(&set(&[])), first);
        store.next = 0;
        assert_ne!(store.fresh_id(&set(&[])), first, "even without the count");
    }

    #[test]
    fn hands_out_each_id_once() {
        let dir = tempfile::tempdir().unwrap();
        let set = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect();
        let mut store = Store::lock(dir.path()).unwrap();
        assert_eq!(store.fresh_id(&set(&[])), "s1");
        assert_eq!(store.fresh_id(&set(&["s1", "s2"])), "s3", "s2 is in use");
        store.save().unwrap();
        drop(store);

        // Even once they're gone.
        let mut store = Store::lock(dir.path()).unwrap();
        assert_eq!(store.fresh_id(&set(&[])), "s4");
        // A restored one is its own again, unless it's in use.
        assert!(store.claim_id("s2", &set(&["s1"])));
        assert_eq!(store.fresh_id(&set(&[])), "s5");
        assert!(!store.claim_id("s2", &set(&["s2"])));
        assert!(!store.claim_id("home", &set(&[])));
        assert!(!store.claim_id("", &set(&[])));
        // From before the count was lost, or from another computer.
        assert!(store.claim_id("s20", &set(&[])));
        assert_eq!(store.fresh_id(&set(&[])), "s21");
    }

    #[test]
    fn a_file_it_cant_read_is_put_aside() {
        for text in ["{ nope", r#"{ "version": 99, "spaces": {} }"#] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("spaces.json");
            std::fs::write(&path, text).unwrap();
            assert!(Store::load(dir.path()).unwrap().spaces.is_empty());
            assert!(path.exists(), "only looked at");

            let mut store = Store::lock(dir.path()).unwrap();
            assert!(store.spaces.is_empty());
            store.entry("s1").name = Some("Mail".into());
            store.save().unwrap();
            let kept = std::fs::read_dir(dir.path()).unwrap().flatten();
            let aside = kept
                .map(|file| file.path())
                .find(|path| path.to_string_lossy().contains("spaces.broken-"));
            assert_eq!(std::fs::read_to_string(aside.unwrap()).unwrap(), text);
            let store = Store::load(dir.path()).unwrap();
            assert_eq!(store.get("s1").unwrap().name.as_deref(), Some("Mail"));
        }
    }

    #[test]
    fn says_its_version_and_reads_files_from_before() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("spaces.json");
        std::fs::write(&path, r#"{ "spaces": { "s1": { "created": 5 } } }"#).unwrap();
        let mut store = Store::lock(dir.path()).unwrap();
        assert_eq!(store.get("s1").unwrap().order, 5);
        store.entry("s1").order = 6;
        store.save().unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            saved,
            serde_json::json!({ "version": 1, "next": 0, "spaces": { "s1": { "order": 6 } } })
        );
    }

    #[test]
    fn cleans_names() {
        assert_eq!(clean_name("  Japanese ").unwrap(), Some("Japanese".into()));
        assert_eq!(clean_name("  ").unwrap(), None);
        assert!(clean_name("a\nb").is_err());
        assert!(clean_name(&"x".repeat(65)).is_err());
        assert_eq!(clean_name("日本語").unwrap(), Some("日本語".into()));
    }

    #[test]
    fn cleans_icons() {
        assert_eq!(clean_icon(" 🚀 ").unwrap(), Some("🚀".into()));
        assert_eq!(clean_icon("👩‍💻").unwrap(), Some("👩‍💻".into()));
        assert_eq!(clean_icon("\u{f0415}").unwrap(), Some("\u{f0415}".into()));
        assert_eq!(clean_icon("").unwrap(), None);
        assert!(clean_icon("a b").is_err());
        assert!(clean_icon("a\nb").is_err());
        assert!(clean_icon(&"x".repeat(17)).is_err());

        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("my logo.PNG");
        std::fs::write(&png, b"\x89PNG").unwrap();
        let canonical = std::fs::canonicalize(&png).unwrap();
        let expected = canonical.to_string_lossy().into_owned();
        assert_eq!(
            clean_icon(&png.to_string_lossy()).unwrap(),
            Some(expected.clone())
        );
        let uri = format!("file://{}", png.to_string_lossy().replace(' ', "%20"));
        assert_eq!(clean_icon(&uri).unwrap(), Some(expected));

        let txt = dir.path().join("notes.txt");
        std::fs::write(&txt, "hi").unwrap();
        assert!(clean_icon(&txt.to_string_lossy()).is_err());
        assert!(clean_icon(&dir.path().join("missing.png").to_string_lossy()).is_err());
        let folder = dir.path().join("dir.png");
        std::fs::create_dir(&folder).unwrap();
        assert!(clean_icon(&folder.to_string_lossy()).is_err());
    }

    #[test]
    fn cleans_metadata_and_round_trips() {
        assert_eq!(clean_meta_key(" linear.issue ").unwrap(), "linear.issue");
        assert!(clean_meta_key("").is_err());
        assert!(clean_meta_key("a b").is_err());
        assert!(clean_meta_key("a\nb").is_err());
        assert!(clean_meta_key(&"k".repeat(129)).is_err());

        assert!(validate_meta_value(&serde_json::json!({"ok": true})).is_ok());
        assert!(
            validate_meta_value(&serde_json::Value::String(
                "x".repeat(MAX_META_VALUE_BYTES + 1)
            ))
            .is_err()
        );

        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::lock(dir.path()).unwrap();
        let entry = store.entry("s1");
        entry.meta.insert("pr".into(), serde_json::json!(412));
        store.save().unwrap();
        drop(store);

        let loaded = Store::load(dir.path()).unwrap();
        assert_eq!(loaded.get("s1").unwrap().meta["pr"], serde_json::json!(412));
    }
}
