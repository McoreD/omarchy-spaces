//! Bakes into the binary the git facts of the commit it is built from, and
//! the version of the workspace's root crate (`space`), for `space-settings
//! about`. With no git, no repository or no tags (a tarball build) a fact is
//! "unknown".

use std::path::{Path, PathBuf};
use std::process::Command;

const UNKNOWN: &str = "unknown";

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// The `version` of the `[package]` table of a Cargo.toml.
fn package_version(manifest: &str) -> Option<String> {
    let mut in_package = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package && let Some(rest) = line.strip_prefix("version") {
            let value = rest.trim_start().strip_prefix('=')?.trim();
            return Some(value.split('"').nth(1)?.to_string());
        }
    }
    None
}

/// Only a path that exists: Cargo reruns the script on every build for one
/// that doesn't.
fn rerun_if_changed(path: &Path) {
    if path.exists() {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}

fn main() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = dir.join("../..");

    // The code the build is of: a change to it can make the tree dirty.
    rerun_if_changed(&dir.join("src"));
    rerun_if_changed(&root.join("src"));
    rerun_if_changed(&root.join("Cargo.toml"));
    rerun_if_changed(&root.join("Cargo.lock"));

    let space_version = std::fs::read_to_string(root.join("Cargo.toml"))
        .ok()
        .and_then(|text| package_version(&text))
        .unwrap_or_else(|| UNKNOWN.to_string());
    println!("cargo:rustc-env=SPACE_WORKSPACE_VERSION={space_version}");

    // HEAD, the ref it points to, the packed refs and the tags.
    for name in ["HEAD", "packed-refs", "refs/tags"] {
        if let Some(path) = git(&dir, &["rev-parse", "--git-path", name]) {
            rerun_if_changed(&dir.join(path));
        }
    }
    if let Some(branch) = git(&dir, &["symbolic-ref", "-q", "HEAD"])
        && let Some(path) = git(&dir, &["rev-parse", "--git-path", &branch])
    {
        rerun_if_changed(&dir.join(path));
    }

    let (sha, date) = git(&dir, &["show", "-s", "--format=%h %cs", "HEAD"])
        .and_then(|line| {
            let mut parts = line.split_whitespace();
            Some((parts.next()?.to_string(), parts.next()?.to_string()))
        })
        .unwrap_or_else(|| (UNKNOWN.to_string(), UNKNOWN.to_string()));
    let dirty = match git(&dir, &["status", "--porcelain"]) {
        Some(_) => "true",
        // Clean, or not a repository: only a commit we found can be clean.
        None if sha != UNKNOWN => "false",
        None => UNKNOWN,
    };
    let tag = git(
        &dir,
        &["describe", "--tags", "--match", "v*", "--abbrev=0", "HEAD"],
    );
    // Fork commits only: those not in upstream's main (else not in its last
    // tag), merges left out.
    let upstream = git(
        &dir,
        &["rev-parse", "--verify", "-q", "refs/remotes/upstream/main"],
    )
    .map(|_| "refs/remotes/upstream/main".to_string());
    if let Some(path) = git(
        &dir,
        &["rev-parse", "--git-path", "refs/remotes/upstream/main"],
    ) {
        rerun_if_changed(&dir.join(path));
    }
    let ahead = upstream
        .or_else(|| tag.clone())
        .and_then(|base| {
            git(
                &dir,
                &[
                    "rev-list",
                    "--count",
                    "--no-merges",
                    &format!("{base}..HEAD"),
                ],
            )
        })
        .unwrap_or_else(|| UNKNOWN.to_string());

    println!("cargo:rustc-env=SPACE_SETTINGS_GIT_SHA={sha}");
    println!("cargo:rustc-env=SPACE_SETTINGS_GIT_DATE={date}");
    println!("cargo:rustc-env=SPACE_SETTINGS_GIT_DIRTY={dirty}");
    println!(
        "cargo:rustc-env=SPACE_SETTINGS_GIT_TAG={}",
        tag.unwrap_or_else(|| UNKNOWN.to_string())
    );
    println!("cargo:rustc-env=SPACE_SETTINGS_GIT_AHEAD={ahead}");
}
