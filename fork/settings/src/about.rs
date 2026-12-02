//! `space-settings about`: the versions in play, so a half-finished install
//! (one binary updated, the other not) shows. The git facts and the workspace
//! version are baked in by build.rs.

use std::process::Command;

use serde_json::{Value as Json, json};

pub const FORK_URL: &str = "https://github.com/McoreD/omarchy-spaces";
pub const UPSTREAM_URL: &str = "https://github.com/t4t5/omarchy-spaces";

/// What build.rs baked in, as it is: "unknown" where it couldn't tell.
pub struct Built {
    pub settings: &'static str,
    pub workspace: &'static str,
    pub sha: &'static str,
    pub date: &'static str,
    pub dirty: &'static str,
    pub tag: &'static str,
    pub ahead: &'static str,
}

pub const BUILT: Built = Built {
    // The root package's version: what this tree is, not this crate's own.
    settings: env!("SPACE_WORKSPACE_VERSION"),
    workspace: env!("SPACE_WORKSPACE_VERSION"),
    sha: env!("SPACE_SETTINGS_GIT_SHA"),
    date: env!("SPACE_SETTINGS_GIT_DATE"),
    dirty: env!("SPACE_SETTINGS_GIT_DIRTY"),
    tag: env!("SPACE_SETTINGS_GIT_TAG"),
    ahead: env!("SPACE_SETTINGS_GIT_AHEAD"),
};

/// The version in `space --version`'s output (`space 0.4.0`).
pub fn parse_space_version(output: &str) -> Option<String> {
    let line = output.lines().next()?;
    let mut words = line.split_whitespace();
    let first = words.next()?;
    let version = words.next().unwrap_or(first);
    version
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_digit())
        .then(|| version.to_string())
}

/// The version of the `space` on PATH, if it runs.
fn space_version() -> Option<String> {
    let out = Command::new("space").arg("--version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    parse_space_version(&String::from_utf8_lossy(&out.stdout))
}

fn known(value: &str) -> Option<&str> {
    (value != "unknown").then_some(value)
}

pub struct About {
    pub space: Option<String>,
    pub built: &'static Built,
}

impl About {
    pub fn read() -> Self {
        Self {
            space: space_version(),
            built: &BUILT,
        }
    }

    /// Why the two binaries don't belong together, if they don't. A `space`
    /// that isn't found, or a build without the workspace version, can't be
    /// compared.
    pub fn mismatch(&self) -> Option<String> {
        let space = self.space.as_deref()?;
        let built = known(self.built.workspace)?;
        (space != built).then(|| {
            format!(
                "space is {space} but space-settings was built for {built}: reinstall both together"
            )
        })
    }

    pub fn json(&self) -> Json {
        let b = self.built;
        let mut out = json!({
            "space": self.space,
            "settings": b.settings,
            "commit": { "sha": b.sha, "date": b.date },
            "dirty": known(b.dirty).map(|d| d == "true"),
            "upstream_tag": b.tag,
            "ahead": known(b.ahead).and_then(|n| n.parse::<u64>().ok()),
            "fork": FORK_URL,
            "upstream": UPSTREAM_URL,
            "mismatch": false,
        });
        if let Some(reason) = self.mismatch() {
            out["mismatch"] = json!(true);
            out["mismatch_reason"] = json!(reason);
        }
        out
    }

    /// A few aligned lines.
    pub fn text(&self) -> String {
        let b = self.built;
        let mut rows = vec![
            ("space", self.space.clone().unwrap_or("not found".into())),
            ("settings", b.settings.to_string()),
            (
                "commit",
                format!(
                    "{} ({}){}",
                    b.sha,
                    b.date,
                    if b.dirty == "true" { ", modified" } else { "" }
                ),
            ),
            (
                "based on",
                match (known(b.tag), b.ahead.parse::<u64>()) {
                    (None, _) => "unknown".to_string(),
                    (Some(tag), Ok(0)) => tag.to_string(),
                    (Some(tag), Ok(n)) => {
                        format!("{tag} + {n} fork commit{}", if n == 1 { "" } else { "s" })
                    }
                    (Some(tag), Err(_)) => tag.to_string(),
                },
            ),
            ("fork", FORK_URL.to_string()),
            ("upstream", UPSTREAM_URL.to_string()),
        ];
        if let Some(reason) = self.mismatch() {
            rows.push(("warning", reason));
        }
        rows.iter()
            .map(|(label, value)| format!("{label:<9}{value}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version_from_space_version_output() {
        assert_eq!(
            parse_space_version("space 0.4.0\n").as_deref(),
            Some("0.4.0")
        );
        assert_eq!(parse_space_version("0.4.0").as_deref(), Some("0.4.0"));
        assert_eq!(
            parse_space_version("space 0.4.0 (abc1234)").as_deref(),
            Some("0.4.0")
        );
        assert_eq!(parse_space_version("space: command not found"), None);
        assert_eq!(parse_space_version(""), None);
    }
}
