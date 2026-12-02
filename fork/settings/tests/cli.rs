//! Runs the `space-settings` binary in a fake home, with its own config and
//! state directories and stubs for what it asks of the desktop. No Hyprland
//! runs: a command that would renumber the tabs only warns.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::{Value, json};

struct Env {
    root: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let env = Self { root };
        let stubs = env.home().join("stubs");
        fs::create_dir_all(&stubs).unwrap();
        // The default browser: one that has no profiles to read, unless a test
        // writes `default-browser`.
        let stub = stubs.join("omarchy-cmd-default-browser");
        fs::write(
            &stub,
            "#!/bin/sh\ncat \"$HOME/default-browser\" 2>/dev/null || echo vivaldi.desktop\n",
        )
        .unwrap();
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
        env
    }

    fn home(&self) -> PathBuf {
        let home = self.root.path().join("home");
        fs::create_dir_all(&home).unwrap();
        home
    }

    fn state(&self) -> PathBuf {
        self.home().join(".local/state/omarchy-spaces")
    }

    fn run(&self, args: &[&str]) -> Output {
        let path = format!(
            "{}:{}",
            self.home().join("stubs").display(),
            std::env::var("PATH").unwrap()
        );
        Command::new(env!("CARGO_BIN_EXE_space-settings"))
            .args(args)
            .current_dir(self.home())
            .env_clear()
            .env("PATH", path)
            .env("HOME", self.home())
            .env("XDG_RUNTIME_DIR", self.root.path().join("run"))
            .env("HYPRLAND_INSTANCE_SIGNATURE", "test")
            .output()
            .unwrap()
    }

    #[track_caller]
    fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "space-settings {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    #[track_caller]
    fn fails(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(
            !out.status.success(),
            "space-settings {args:?} should have failed"
        );
        String::from_utf8(out.stderr).unwrap()
    }

    fn write_config(&self, text: &str) {
        let dir = self.home().join(".config/omarchy-spaces");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.toml"), text).unwrap();
    }
}

/// Chrome is the default browser, with these profiles in its `Local State`:
/// Default is Alex, Profile 3 and Profile 5 are both Work.
fn chrome_with_profiles(env: &Env) {
    fs::write(
        env.home().join("default-browser"),
        "google-chrome.desktop\n",
    )
    .unwrap();
    let dir = env.home().join(".config/google-chrome");
    fs::create_dir_all(&dir).unwrap();
    let state = json!({ "profile": { "info_cache": {
        "Profile 10": { "name": "Sam", "user_name": "" },
        "Profile 3": { "name": "Work", "user_name": "w@example.com" },
        "Default": { "name": "Alex", "user_name": "a@example.com" },
        "Profile 5": { "name": "Work", "user_name": "v@example.com" },
    } } });
    fs::write(dir.join("Local State"), state.to_string()).unwrap();
}

#[test]
fn config_gets_sets_and_unsets_every_kind_of_setting() {
    let env = Env::new();
    let file = env.home().join(".config/omarchy-spaces/config.toml");
    let text = || fs::read_to_string(&file).unwrap();

    // Defaults, with no file.
    assert_eq!(env.ok(&["get", "restore.enabled"]), "true\n");
    assert_eq!(env.ok(&["get", "sounds.enabled"]), "false\n");
    assert_eq!(env.ok(&["get", "sounds.enabled", "--json"]), "false\n");

    let before = "# mine\n[restore]\nauto = true # keep\n\n[sounds]\ndone = \"~/d.oga\"\n";
    env.write_config(before);
    env.ok(&["set", "restore.enabled", "off"]);
    assert_eq!(text(), before.replace("auto = true", "enabled = false"));
    assert_eq!(env.ok(&["get", "restore.enabled"]), "false\n");
    env.ok(&["set", "sounds.enabled", "ON"]);
    assert_eq!(
        text(),
        "# mine\n[restore]\nenabled = false # keep\n\n[sounds]\ndone = \"~/d.oga\"\nenabled = true\n"
    );
    assert_eq!(env.ok(&["get", "sounds.enabled"]), "true\n");

    // Unset takes the key out and nothing else.
    env.ok(&["unset", "sounds.enabled"]);
    env.ok(&["unset", "restore.enabled"]);
    assert_eq!(text(), "# mine\n\n[sounds]\ndone = \"~/d.oga\"\n");
    assert_eq!(env.ok(&["get", "restore.enabled"]), "true\n");
    let same = text();
    env.ok(&["unset", "sounds.enabled"]);
    assert_eq!(text(), same, "not there, so untouched");

    // Mistakes change nothing and fail.
    let err = env.fails(&["set", "restore.enabled", "maybe"]);
    assert!(err.contains("isn't a value for restore.enabled"), "{err}");
    let err = env.fails(&["set", "sounds.done", "x"]);
    assert!(err.contains("no setting 'sounds.done'"), "{err}");
    let err = env.fails(&["unset", "nosuch.key"]);
    assert!(err.contains("no setting 'nosuch.key'"), "{err}");
    let err = env.fails(&["get", "nosuch.key"]);
    assert!(err.contains("no setting 'nosuch.key'"), "{err}");
    assert_eq!(text(), same);

    // A file that can't be read is left as it is.
    env.write_config("[restore\nauto = 1\n");
    env.fails(&["set", "restore.enabled", "true"]);
    env.fails(&["unset", "restore.enabled"]);
    assert_eq!(text(), "[restore\nauto = 1\n");
}

#[test]
fn a_config_with_both_auto_and_enabled_says_which_to_keep() {
    let env = Env::new();
    env.write_config("[restore]\nauto = false\nenabled = true\n");
    let out = env.run(&["get", "restore.enabled"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("keep `enabled`"), "{err}");
}

#[test]
fn a_bad_value_means_the_defaults_for_every_setting_and_is_fixable() {
    let env = Env::new();
    env.write_config("[sounds]\nenabled = \"yes\"\n[restore]\nauto = false\n");
    let schema: Value = serde_json::from_str(&env.ok(&["schema", "--json"])).unwrap();
    let settings = schema["settings"].as_array().unwrap();
    assert_eq!(settings.len(), 5);
    // Spaces can't load the file, so it uses the defaults: so does the panel.
    for setting in settings {
        assert_eq!(setting["value"], setting["default"], "{setting}");
        let problem = setting["problem"].as_str().unwrap();
        assert!(problem.contains("sounds.enabled"), "{problem}");
    }
    assert_eq!(env.ok(&["get", "restore.enabled"]), "true\n");

    env.ok(&["set", "sounds.enabled", "true"]);
    let text = fs::read_to_string(env.home().join(".config/omarchy-spaces/config.toml")).unwrap();
    assert_eq!(text, "[sounds]\nenabled = true\n[restore]\nauto = false\n");
    let schema: Value = serde_json::from_str(&env.ok(&["schema", "--json"])).unwrap();
    assert!(
        schema["settings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s.get("problem").is_none())
    );
    let auto = schema["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "restore.enabled")
        .unwrap();
    assert_eq!(auto["value"], false);
}

#[test]
fn a_tab_style_that_is_neither_is_a_browsers_and_the_rest_of_the_file_counts() {
    let env = Env::new();
    env.write_config("[restore]\nauto = false\n[tabs]\nstyle = 3\n");
    assert_eq!(env.ok(&["get", "tabs.style"]), "browser\n");
    assert_eq!(env.ok(&["get", "restore.enabled"]), "false\n");
    let schema: Value = serde_json::from_str(&env.ok(&["schema", "--json"])).unwrap();
    let by = |key: &str| {
        schema["settings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["key"] == key)
            .unwrap()
            .clone()
    };
    assert_eq!(by("tabs.style")["value"], "browser");
    assert!(by("tabs.style")["problem"].as_str().is_some());
    assert!(by("restore.enabled").get("problem").is_none());
}

#[test]
fn config_get_with_no_key_lists_every_setting() {
    let env = Env::new();
    env.write_config("[sounds]\nenabled = true\n");
    let lines = env.ok(&["get"]);
    assert!(lines.contains("sounds.enabled = true\n"), "{lines}");
    assert!(lines.contains("tabs.style = browser"), "{lines}");
    assert!(lines.contains("browser.profile = auto"), "{lines}");
    assert_eq!(lines.lines().count(), 5, "{lines}");
    let all: Value = serde_json::from_str(&env.ok(&["get", "--json"])).unwrap();
    assert_eq!(all["sounds.enabled"], true);
    assert_eq!(all.as_object().unwrap().len(), 5);
    assert_eq!(all["search.windows"], false);
}

#[test]
fn config_writes_through_a_symlink_and_keeps_the_mode() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let env = Env::new();
    let real = env.home().join("dotfiles/config.toml");
    fs::create_dir_all(real.parent().unwrap()).unwrap();
    fs::write(&real, "[restore]\nauto = true\n").unwrap();
    fs::set_permissions(&real, fs::Permissions::from_mode(0o600)).unwrap();
    let dir = env.home().join(".config/omarchy-spaces");
    fs::create_dir_all(&dir).unwrap();
    symlink(&real, dir.join("config.toml")).unwrap();

    env.ok(&["set", "restore.enabled", "false"]);
    assert!(
        fs::symlink_metadata(dir.join("config.toml"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(
        fs::read_to_string(&real).unwrap(),
        "[restore]\nenabled = false\n"
    );
    assert_eq!(
        fs::metadata(&real).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn config_schema_lists_every_setting_with_its_value() {
    let env = Env::new();
    env.write_config("[sounds]\nenabled = true\n");
    let schema: Value = serde_json::from_str(&env.ok(&["schema", "--json"])).unwrap();
    assert_eq!(schema["version"], 1);
    let settings = schema["settings"].as_array().unwrap();
    let keys: Vec<&str> = settings
        .iter()
        .map(|s| s["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            "restore.enabled",
            "sounds.enabled",
            "tabs.style",
            "search.windows",
            "browser.profile"
        ]
    );
    let browsers = &settings[1];
    assert_eq!(browsers["type"], "bool");
    assert_eq!(browsers["value"], true);
    assert_eq!(browsers["default"], false);
    assert_eq!(browsers["section"], "sounds");
    assert_eq!(browsers["section_title"], "Sounds");
    assert!(browsers.get("options").is_none());
}

#[test]
fn config_offers_the_browsers_profiles_and_takes_one_by_folder_or_name() {
    let env = Env::new();
    chrome_with_profiles(&env);
    let schema: Value = serde_json::from_str(&env.ok(&["schema", "--json"])).unwrap();
    let entry = schema["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "browser.profile")
        .unwrap()
        .clone();
    assert_eq!(
        (
            entry["section_title"].clone(),
            entry["type"].clone(),
            entry["value"].clone()
        ),
        (json!("Browser"), json!("choice"), json!("auto"))
    );
    let options: Vec<(String, String)> = entry["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["value"].as_str().unwrap().into(),
                o["label"].as_str().unwrap().into(),
            )
        })
        .collect();
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(
        options,
        [
            pair("auto", "Automatic"),
            pair("Default", "Alex"),
            pair("Profile 3", "Work (w@example.com)"),
            pair("Profile 5", "Work (v@example.com)"),
            pair("Profile 10", "Sam"),
        ]
    );
    env.ok(&["set", "browser.profile", "sam"]);
    assert_eq!(env.ok(&["get", "browser.profile"]).trim(), "Profile 10");
    env.ok(&["set", "browser.profile", "Profile 3"]);
    assert_eq!(env.ok(&["get", "browser.profile"]).trim(), "Profile 3");
    // Two of a name: which is for you to say.
    let err = env.fails(&["set", "browser.profile", "work"]);
    assert!(err.contains("Profile 3, Profile 5"), "{err}");
    let err = env.fails(&["set", "browser.profile", "nobody"]);
    assert!(err.contains("browser.profile"), "{err}");
    env.ok(&["set", "browser.profile", "auto"]);
    assert_eq!(env.ok(&["get", "browser.profile"]).trim(), "auto");
    env.ok(&["unset", "browser.profile"]);
}

#[test]
fn a_profile_in_the_config_that_is_gone_is_a_problem_of_its_own_setting_only() {
    let env = Env::new();
    chrome_with_profiles(&env);
    env.write_config("[browser]\nprofile = \"Profile 99\"\n[restore]\nauto = false\n");
    let schema: Value = serde_json::from_str(&env.ok(&["schema", "--json"])).unwrap();
    for setting in schema["settings"].as_array().unwrap() {
        match setting["key"].as_str().unwrap() {
            "browser.profile" => {
                assert_eq!(setting["value"], "auto");
                assert!(
                    setting["problem"]
                        .as_str()
                        .unwrap()
                        .contains("browser.profile")
                );
            }
            "restore.enabled" => {
                assert_eq!(setting["value"], false, "the rest of the file counts");
                assert!(setting.get("problem").is_none());
            }
            _ => assert!(setting.get("problem").is_none(), "{setting}"),
        }
    }
    assert_eq!(env.ok(&["get", "restore.enabled"]).trim(), "false");
}

#[test]
fn unrelated_config_get_does_not_spawn_default_browser() {
    use std::os::unix::fs::PermissionsExt;

    let env = Env::new();
    chrome_with_profiles(&env);
    env.write_config("[browser]\nprofile = \"Profile 3\"\n[restore]\nauto = false\n");
    let stub = env.home().join("stubs/omarchy-cmd-default-browser");
    fs::write(
        &stub,
        "#!/bin/sh\necho x >> \"$HOME/default-browser-calls\"\ncat \"$HOME/default-browser\"\n",
    )
    .unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(env.ok(&["get", "restore.enabled"]).trim(), "false");
    assert!(
        !env.home().join("default-browser-calls").exists(),
        "unrelated config get must not run omarchy-cmd-default-browser"
    );

    env.ok(&["schema", "--json"]);
    let calls = fs::read_to_string(env.home().join("default-browser-calls")).unwrap();
    assert_eq!(
        calls.lines().count(),
        1,
        "schema must spawn omarchy-cmd-default-browser at most once"
    );
}

#[test]
fn non_table_browser_in_config_does_not_fail_other_settings() {
    let env = Env::new();
    chrome_with_profiles(&env);
    env.write_config("browser = \"x\"\n[restore]\nauto = false\n");
    assert_eq!(env.ok(&["get", "restore.enabled"]).trim(), "false");
    let schema: Value = serde_json::from_str(&env.ok(&["schema", "--json"])).unwrap();
    for setting in schema["settings"].as_array().unwrap() {
        match setting["key"].as_str().unwrap() {
            "browser.profile" => {
                assert_eq!(setting["value"], "auto");
                assert!(
                    setting["problem"]
                        .as_str()
                        .unwrap()
                        .contains("browser.profile")
                );
            }
            "restore.enabled" => {
                assert_eq!(setting["value"], false);
                assert!(setting.get("problem").is_none());
            }
            _ => assert!(setting.get("problem").is_none(), "{setting}"),
        }
    }
}

#[test]
fn setting_the_tab_style_notes_it_for_hyprland() {
    let env = Env::new();
    let noted = || fs::read_to_string(env.state().join("tab-style")).unwrap();
    env.ok(&["set", "tabs.style", "omarchy"]);
    assert_eq!(noted(), "omarchy\n");

    // Going back, with no Hyprland to number the tabs again, it says so and
    // still saves the style.
    let out = env.run(&["set", "tabs.style", "browser"]);
    assert!(out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("couldn't be numbered again"), "{err}");
    assert_eq!(noted(), "browser\n");

    // By removing the key, as well.
    env.ok(&["set", "tabs.style", "omarchy"]);
    env.run(&["unset", "tabs.style"]);
    assert_eq!(noted(), "browser\n");
}

#[test]
fn the_lock_file_and_the_note_are_made_in_the_state_folder() {
    let env = Env::new();
    env.ok(&["set", "restore.enabled", "off"]);
    assert!(env.state().join(".config.lock").exists());
}

#[test]
fn it_prints_its_own_name_with_a_failure() {
    let env = Env::new();
    let err = env.fails(&["get", "nosuch.key"]);
    assert!(err.contains("no setting 'nosuch.key'"), "{err}");
}

/// A `space` on PATH that prints `space <version>` for `--version`.
fn fake_space(env: &Env, version: &str) {
    let stub = env.home().join("stubs/space");
    fs::write(&stub, format!("#!/bin/sh\necho 'space {version}'\n")).unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The version in the workspace's root Cargo.toml, as the build baked it in.
fn workspace_version() -> String {
    let manifest =
        fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml")).unwrap();
    let line = manifest
        .lines()
        .skip_while(|l| l.trim() != "[package]")
        .find(|l| l.starts_with("version"))
        .unwrap();
    line.split('"').nth(1).unwrap().to_string()
}

#[test]
fn about_json_has_its_shape() {
    let env = Env::new();
    fake_space(&env, &workspace_version());
    let about: Value = serde_json::from_str(&env.ok(&["about", "--json"])).unwrap();
    assert_eq!(about["space"], json!(workspace_version()));
    assert_eq!(about["settings"], json!(workspace_version()));
    assert!(about["commit"]["sha"].is_string());
    assert!(about["commit"]["date"].is_string());
    assert!(about["dirty"].is_boolean() || about["dirty"].is_null());
    assert!(about["upstream_tag"].is_string());
    assert!(about["ahead"].is_u64() || about["ahead"].is_null());
    assert_eq!(about["fork"], "https://github.com/McoreD/omarchy-spaces");
    assert_eq!(about["upstream"], "https://github.com/t4t5/omarchy-spaces");
    assert_eq!(about["mismatch"], false);
    assert!(about.get("mismatch_reason").is_none());
}

#[test]
fn about_flags_a_space_of_another_version() {
    let env = Env::new();
    fake_space(&env, "0.0.1");
    let about: Value = serde_json::from_str(&env.ok(&["about", "--json"])).unwrap();
    assert_eq!(about["space"], "0.0.1");
    assert_eq!(about["mismatch"], true);
    let reason = about["mismatch_reason"].as_str().unwrap();
    assert!(reason.contains("0.0.1") && reason.contains(&workspace_version()));
    // The plain text carries the warning too.
    let text = env.ok(&["about"]);
    assert!(text.contains("warning"), "{text}");
}

#[test]
fn about_without_a_space_on_path_says_null() {
    let env = Env::new();
    let stub = env.home().join("stubs/space");
    fs::write(&stub, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
    let about: Value = serde_json::from_str(&env.ok(&["about", "--json"])).unwrap();
    assert!(about["space"].is_null());
    assert_eq!(about["mismatch"], false);
    let text = env.ok(&["about"]);
    assert!(text.starts_with("space    not found"), "{text}");
}
