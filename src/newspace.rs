//! What a new space opens (`[new_space] open` in the config): a terminal, Omarchy's file manager, any of Omarchy's agents, or
//! nothing. Which agents there are is Omarchy's to say, so the list is read
//! from Omarchy's own `omarchy-default-agent`, not kept here, and an agent is
//! installed when its command is on the PATH, as Omarchy decides it
//! (`omarchy-install-ai-cli --check`).

use std::fs;
use std::path::PathBuf;

use crate::config::Config;
use crate::launch;
use crate::paths;

pub const TERMINAL: &str = "terminal";
pub const FILES: &str = "files";
/// The word for nothing.
pub const NONE: &str = "none";
/// The setting, as the warnings name it.
pub const KEY: &str = "new_space.open";

/// One thing a new space opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Terminal,
    Files,
    /// Omarchy's agent of this id, in a terminal.
    Agent(String),
}

/// An agent Omarchy knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub id: String,
    pub installed: bool,
}

/// Omarchy's agents, in its order, from the script that sets the default one:
/// its usage line lists the ids. None when Omarchy
/// isn't there.
pub fn agents() -> Vec<Agent> {
    let Some(script) = default_agent_script().and_then(|path| fs::read_to_string(path).ok()) else {
        return Vec::new();
    };
    parse_agents(&script, installed)
}

/// Where Omarchy keeps its scripts when its folder isn't on the PATH.
const SHIPPED: &str = "/usr/share/omarchy/bin";

fn default_agent_script() -> Option<PathBuf> {
    let script = bin("omarchy-default-agent");
    let script = PathBuf::from(script);
    if script.is_absolute() {
        return script.is_file().then_some(script);
    }
    std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|dir| dir.join(&script))
            .find(|script| script.is_file())
    })
}

/// An Omarchy script as a command: its name if it is on the PATH, else where
/// Omarchy ships it, if it is there. The list of agents and their launch use
/// the same, so an agent that is listed is launched.
pub fn bin(name: &str) -> String {
    if launch::on_path(name) {
        return name.to_string();
    }
    let shipped = format!("{SHIPPED}/{name}");
    if PathBuf::from(&shipped).is_file() {
        shipped
    } else {
        name.to_string()
    }
}

/// The agents `omarchy-default-agent`'s text lists. `local` is a way to run
/// pi, not an agent of its own.
fn parse_agents(script: &str, installed: impl Fn(&str) -> bool) -> Vec<Agent> {
    let ids = script
        .lines()
        .find_map(|line| line.strip_prefix("# omarchy:args=["))
        .and_then(|args| args.strip_suffix(']'))
        .unwrap_or_default();
    ids.split('|')
        .map(str::trim)
        .filter(|id| !id.is_empty() && *id != "local" && is_id(id))
        .map(|id| Agent {
            id: id.to_string(),
            installed: installed(id),
        })
        .collect()
}

fn is_id(id: &str) -> bool {
    id.bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Whether the agent is installed, as Omarchy decides it
/// (`omarchy-install-ai-cli --check`): its command is on the PATH, not
/// counting the account dispatchers Omarchy puts in front of it, which aren't
/// the agent itself. The folders where an agent's own installer puts it are
/// looked in too, as the PATH of the sidebar, which runs `space new`, may not
/// have them. OpenClaw counts when its package is, as `omarchy-agent` has it.
fn installed(id: &str) -> bool {
    let home = paths::home();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let usual = [".local/bin", ".bun/bin", ".local/share/mise/shims"].map(|dir| home.join(dir));
    let found = std::env::split_paths(&path)
        .chain(usual)
        .filter(|dir| !dir.ends_with(".local/share/omarchy/agent-accounts/bin"))
        .any(|dir| is_executable(&dir.join(id)));
    found
        || (id == "openclaw"
            && std::process::Command::new("pacman")
                .args(["-Q", "openclaw"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|status| status.success()))
}

fn is_executable(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// What `values` mean, as items. A value Spaces doesn't know, or an agent or
/// Files that isn't installed, has its say in `problems`, and isn't opened.
/// One listed twice opens twice.
pub fn resolve(
    values: &[String],
    agents: &[Agent],
    files_installed: bool,
) -> (Vec<Item>, Vec<Problem>) {
    let mut items: Vec<Item> = Vec::new();
    let mut problems = Vec::new();
    for value in values {
        let word = value.trim().to_lowercase();
        let item = match word.as_str() {
            TERMINAL => Some(Item::Terminal),
            FILES if files_installed => Some(Item::Files),
            FILES => {
                problems.push(Problem::NotInstalled(value.clone()));
                None
            }
            _ => match agents.iter().find(|agent| agent.id == word) {
                Some(agent) if agent.installed => Some(Item::Agent(agent.id.clone())),
                Some(_) => {
                    problems.push(Problem::NotInstalled(value.clone()));
                    None
                }
                None => {
                    problems.push(Problem::Unknown(value.clone()));
                    None
                }
            },
        };
        if let Some(item) = item {
            items.push(item);
        }
    }
    (items, problems)
}

/// Why a value isn't opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// `none` among other things.
    NoneWithOthers,
    Unknown(String),
    NotInstalled(String),
}

impl Problem {
    pub fn said(&self) -> String {
        match self {
            Problem::NoneWithOthers => {
                format!(
                    "'none' can't go with anything else to open in {KEY}, so a new space skips it"
                )
            }
            Problem::Unknown(value) => format!(
                "there's no '{value}' to open in {KEY}: use terminal, files or an Omarchy agent's id"
            ),
            Problem::NotInstalled(value) => {
                format!("'{value}' in {KEY} isn't installed, so a new space skips it")
            }
        }
    }
}

/// What `space new` opens: the config's setting, which is for a space you
/// open yourself (the `+`, a key): a script's `--silent` or `-- <cmd>` gets
/// just a terminal, as it always has. A setting with items of which none could
/// be opened gives a terminal rather than an empty space, which only `open =
/// []` (or `open = ["none"]`) asks for.
pub fn for_new_space(command: bool, silent: bool) -> Vec<Item> {
    if command || silent {
        return vec![Item::Terminal];
    }
    items_for(&Config::load_or_default().new_space.open)
}

/// What `values` open, as `[new_space] open` says them, warning about each
/// that isn't opened.
fn items_for(values: &[String]) -> Vec<Item> {
    let (values, mixed) = without_none(values);
    let (mut items, mut problems) = resolve(&values, &agents(), launch::on_path("folio"));
    if mixed {
        problems.insert(0, Problem::NoneWithOthers);
    }
    for problem in &problems {
        eprintln!(
            "space: warning: {}, in {}",
            problem.said(),
            paths::tilde(&paths::config_file())
        );
    }
    if items.is_empty() && !values.is_empty() {
        items.push(Item::Terminal);
    }
    items
}

/// `none` is the word for an empty space, and goes with nothing else. Alone it
/// is no values, so nothing opens; with others it is dropped (and a mistake),
/// so the rest open.
fn without_none(values: &[String]) -> (Vec<String>, bool) {
    let is_none = |value: &String| value.trim().eq_ignore_ascii_case(NONE);
    let rest: Vec<String> = values.iter().filter(|v| !is_none(v)).cloned().collect();
    if rest.is_empty() {
        // Only `none`, however many.
        return (rest, false);
    }
    let mixed = rest.len() != values.len();
    (rest, mixed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "#!/bin/bash\n\n# omarchy:summary=Set\n\
        # omarchy:args=[local|pi|claude|agy|hermes]\n\
        case \"$1\" in\n\
        local) agent=\"local\"; name=\"Local model\" ;;\n\
        claude | claude-code) agent=\"claude\"; name=\"Claude Code\" ;;\n\
        esac\n";

    fn agents_here() -> Vec<Agent> {
        parse_agents(SCRIPT, |id| id != "agy")
    }

    fn words(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }

    #[test]
    fn reads_omarchys_agents_from_its_script() {
        let agents = agents_here();
        let ids: Vec<&str> = agents.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["pi", "claude", "agy", "hermes"], "local isn't one");
        assert!(agents[1].installed && !agents[2].installed);
        assert!(parse_agents("nothing here", |_| true).is_empty());
    }

    #[test]
    fn none_is_an_empty_space_and_goes_with_nothing_else() {
        assert_eq!(without_none(&words(&["none"])), (Vec::new(), false));
        assert_eq!(without_none(&words(&[" None "])), (Vec::new(), false));
        assert_eq!(without_none(&[]), (Vec::new(), false));
        assert_eq!(
            without_none(&words(&["files", "none", "claude"])),
            (words(&["files", "claude"]), true)
        );
        assert_eq!(without_none(&words(&["none", "none"])), (Vec::new(), false));
        assert_eq!(items_for(&words(&["none"])), []);
    }

    #[test]
    fn says_what_a_new_space_opens() {
        let agents = agents_here();
        let (items, problems) = resolve(
            &words(&["Terminal", "files", "claude", "claude", "claud", "agy"]),
            &agents,
            true,
        );
        assert_eq!(
            items,
            [
                Item::Terminal,
                Item::Files,
                Item::Agent("claude".into()),
                Item::Agent("claude".into())
            ]
        );
        assert_eq!(
            problems,
            [
                Problem::Unknown("claud".into()),
                Problem::NotInstalled("agy".into())
            ]
        );
        assert!(problems[0].said().contains("no 'claud' to open"));

        let (items, problems) = resolve(&words(&["files"]), &agents, false);
        assert!(items.is_empty());
        assert_eq!(problems, [Problem::NotInstalled("files".into())]);
        assert_eq!(resolve(&[], &agents, true), (Vec::new(), Vec::new()));
    }
}
