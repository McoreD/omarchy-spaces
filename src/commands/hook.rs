//! `space browser --hook`: has links from other apps open in the space you are
//! in, by taking the place of Omarchy's `omarchy-browser.desktop`.
//!
//! Omarchy lists that entry as the handler of web links
//! (`~/.config/hyprland-mimeapps.list`), and it runs `omarchy-launch-browser`.
//! A copy of it in your own data folder runs `space browser` instead. Omarchy
//! never takes it for the default browser (`omarchy-cmd-default-browser` skips
//! it), so the real browser stays the default, Super+B and web apps are as they
//! were, and `omarchy-launch-browser`, which `space browser` falls back to,
//! can't lead back here. No setting of yours (`mimeapps.list`) is touched.
//!
//! What was there goes to `<state>/omarchy-browser.desktop.orig` (or a note
//! that there was nothing), for `--unhook` to put back exactly.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::browser::desktop;
use crate::paths;
use crate::state;

const ENTRY: &str = "omarchy-browser.desktop";

/// A line that says the entry is ours, as opposed to Omarchy's own.
const MARK: &str = "X-Omarchy-Spaces-Hook=true";

/// Where the entry that was there is kept, and the note that there was none.
const KEPT: &str = "omarchy-browser.desktop.orig";
const NONE: &str = "omarchy-browser.desktop.none";

pub fn hook() -> Result<()> {
    let entry = desktop::data_home().join("applications").join(ENTRY);
    let program = std::env::current_exe().ok();
    let says = hook_in(&entry, &paths::state_dir(), program.as_deref())?;
    println!("{says}");
    Ok(())
}

pub fn unhook() -> Result<()> {
    let entry = desktop::data_home().join("applications").join(ENTRY);
    println!("{}", unhook_in(&entry, &paths::state_dir())?);
    Ok(())
}

/// What the entry runs: this program by its path, as apps that open links
/// needn't have `~/.local/bin` on their path.
fn exec(program: Option<&Path>) -> String {
    let program = program
        .and_then(Path::to_str)
        .filter(|p| {
            p.starts_with('/')
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"/._-+".contains(&b))
        })
        .unwrap_or("space");
    format!("{program} browser %U")
}

fn content(program: Option<&Path>) -> String {
    format!(
        "[Desktop Entry]\nVersion=1.0\nName=Browser\n\
         Comment=Open links in the browser window of the space you are in\n\
         Exec={}\nIcon=omarchy-browser\nTerminal=false\nType=Application\n\
         Categories=Network;WebBrowser;\n\
         MimeType=x-scheme-handler/http;x-scheme-handler/https;\n{MARK}\n",
        exec(program)
    )
}

fn is_ours(entry: &Path) -> bool {
    fs::read_to_string(entry).is_ok_and(|text| text.lines().any(|line| line == MARK))
}

fn hook_in(entry: &Path, state_dir: &Path, program: Option<&Path>) -> Result<String> {
    let (kept, none): (PathBuf, PathBuf) = (state_dir.join(KEPT), state_dir.join(NONE));
    if !is_ours(entry) {
        // Whatever is there now is what to put back: Omarchy may have written
        // its own again since.
        let _ = fs::remove_file(&kept);
        let _ = fs::remove_file(&none);
        if entry.exists() {
            fs::create_dir_all(state_dir)?;
            fs::copy(entry, &kept)
                .with_context(|| format!("can't keep {} for later", entry.display()))?;
        } else {
            state::write_atomic(&none, "")?;
        }
    }
    state::write_atomic(entry, &content(program))?;
    Ok(format!(
        "Links from other apps now open in the space you are in, through {}.\n\
         Undo it with `space browser --unhook`. An Omarchy update may put its own entry back: \
         run `space browser --hook` again then.",
        entry.display()
    ))
}

fn unhook_in(entry: &Path, state_dir: &Path) -> Result<String> {
    let (kept, none) = (state_dir.join(KEPT), state_dir.join(NONE));
    if !is_ours(entry) {
        // Not ours: Omarchy's own is back, or was never replaced. What was kept
        // is of no use to it.
        let _ = fs::remove_file(&kept);
        let _ = fs::remove_file(&none);
        return Ok(format!("{} isn't Spaces', so it stays.", entry.display()));
    }
    if kept.exists() {
        fs::rename(&kept, entry).or_else(|_| {
            fs::copy(&kept, entry)?;
            fs::remove_file(&kept)
        })?;
    } else {
        fs::remove_file(entry)?;
    }
    let _ = fs::remove_file(&none);
    Ok(format!("{} is as it was.", entry.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OMARCHY: &str = "[Desktop Entry]\nExec=omarchy-launch-browser %U\n";

    fn dirs() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let entry = tmp.path().join("data/applications").join(ENTRY);
        fs::create_dir_all(entry.parent().unwrap()).unwrap();
        let state = tmp.path().join("state");
        (tmp, entry, state)
    }

    #[test]
    fn takes_the_place_of_the_entry_and_puts_it_back_exactly() {
        let (_tmp, entry, state) = dirs();
        fs::write(&entry, OMARCHY).unwrap();
        hook_in(&entry, &state, Some(Path::new("/h/.local/bin/space"))).unwrap();
        let text = fs::read_to_string(&entry).unwrap();
        assert!(
            text.contains("Exec=/h/.local/bin/space browser %U\n"),
            "{text}"
        );
        assert!(text.contains("x-scheme-handler/https"));
        // Again: what was kept stays Omarchy's, not ours.
        hook_in(&entry, &state, None).unwrap();
        assert!(
            fs::read_to_string(&entry)
                .unwrap()
                .contains("Exec=space browser %U")
        );
        unhook_in(&entry, &state).unwrap();
        assert_eq!(fs::read_to_string(&entry).unwrap(), OMARCHY);
        assert!(!state.join(KEPT).exists());
    }

    #[test]
    fn with_no_entry_before_there_is_none_after() {
        let (_tmp, entry, state) = dirs();
        hook_in(&entry, &state, None).unwrap();
        assert!(entry.exists());
        unhook_in(&entry, &state).unwrap();
        assert!(!entry.exists());
        assert!(!state.join(NONE).exists());
    }

    #[test]
    fn leaves_an_entry_that_is_not_ours() {
        let (_tmp, entry, state) = dirs();
        fs::write(&entry, OMARCHY).unwrap();
        hook_in(&entry, &state, None).unwrap();
        // An Omarchy update wrote its own over it.
        fs::write(
            &entry,
            "[Desktop Entry]\nExec=omarchy-launch-browser --new %U\n",
        )
        .unwrap();
        unhook_in(&entry, &state).unwrap();
        assert!(fs::read_to_string(&entry).unwrap().contains("--new"));
        assert!(!state.join(KEPT).exists());
        // Hooking again keeps that one.
        hook_in(&entry, &state, None).unwrap();
        unhook_in(&entry, &state).unwrap();
        assert!(fs::read_to_string(&entry).unwrap().contains("--new"));
    }

    #[test]
    fn runs_space_by_a_path_only_when_it_is_plain() {
        assert_eq!(exec(Some(Path::new("/a/b c/space"))), "space browser %U");
        assert_eq!(exec(Some(Path::new("rel/space"))), "space browser %U");
        assert_eq!(exec(None), "space browser %U");
    }
}
