//! `space-settings`: read and change Spaces' settings in
//! `~/.config/omarchy-spaces/config.toml` without touching the rest of the
//! file. It is the Settings screen's backend, and it is fork-only: upstream
//! keeps its configuration in the file, with no settings registry in `space`.
//! See fork/README.md.

mod about;
mod profiles;
// The registry keeps kinds (a list, `parse`) that no setting uses yet, for the
// next one to need.
#[allow(dead_code)]
mod settings;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Read or change Spaces' settings in ~/.config/omarchy-spaces/config.toml
/// without touching the rest of the file.
#[derive(Parser)]
#[command(name = "space-settings", version)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Print a setting's value, as Spaces has it: the config's, else the
    /// default (all the defaults when the config can't be used as a whole).
    /// With no setting, every one, as `key = value` lines.
    Get {
        /// The setting, as `section.name` in the config; `space-settings
        /// schema` lists them.
        #[arg(value_parser = config_key)]
        key: Option<String>,
        /// Print it as JSON (an object of every setting, with no key).
        #[arg(long)]
        json: bool,
    },
    /// Set a setting: true or false (or on, off) for a switch, or one of its
    /// choices.
    Set {
        #[arg(value_parser = config_key)]
        key: String,
        #[arg(value_name = "VALUE", allow_hyphen_values = true)]
        value: String,
    },
    /// Take a setting out of the config, so it is the default again.
    Unset {
        #[arg(value_parser = config_key)]
        key: String,
    },
    /// Print every setting, with its options, default and current value, as
    /// JSON: what the settings panel is drawn from.
    Schema {
        /// Print JSON (it always is).
        #[arg(long)]
        json: bool,
    },
    /// Print the versions in play: `space` on the PATH, this binary, and the
    /// fork commit it was built from.
    About {
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
}

fn config_key(raw: &str) -> Result<String, String> {
    settings::find(raw)
        .map(|setting| setting.key.to_string())
        .map_err(|e| e.to_string())
}

fn run(command: Cmd) -> anyhow::Result<()> {
    match command {
        Cmd::Get { key, json } => println!("{}", settings::get(key.as_deref(), json)?),
        Cmd::Set { key, value } => settings::set(&key, &value)?,
        Cmd::Unset { key } => settings::unset(&key)?,
        Cmd::Schema { .. } => println!("{}", settings::schema_json()?),
        Cmd::About { json } => {
            let about = about::About::read();
            if json {
                println!("{}", about.json());
            } else {
                println!("{}", about.text());
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        // `space-settings get | head` closing the pipe early isn't an error.
        Err(e)
            if e.chain().any(|cause| {
                cause
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|io| io.kind() == std::io::ErrorKind::BrokenPipe)
            }) =>
        {
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("space-settings: {e:#}");
            ExitCode::FAILURE
        }
    }
}
