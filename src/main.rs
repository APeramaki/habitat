mod cli;
mod command;
mod config;
mod distrobox;
mod engine;
mod error;
mod launcher;
mod models;
mod present;

use std::process::ExitCode;

use clap::Parser;

use cli::{Cli, CliCommand};
use command::SystemRunner;
use error::{Error, Result};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("habitat: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let config = config::load()?;
    let runner = SystemRunner;
    match cli.command {
        None => launcher::run(&runner, &config),
        Some(CliCommand::List) => {
            let envs = distrobox::inventory(&runner, &config)?;
            print!("{}", present::format_list(&envs));
            Ok(())
        }
        Some(CliCommand::Status { name }) => {
            let envs = distrobox::inventory(&runner, &config)?;
            let shown = match name {
                Some(name) => {
                    models::validate_name(&name)?;
                    let Some(env) = envs.into_iter().find(|env| env.name == name) else {
                        return Err(Error::NotFound(name));
                    };
                    vec![env]
                }
                None => envs,
            };
            print!("{}", present::format_status(&shown));
            Ok(())
        }
        Some(CliCommand::Start { name }) => {
            println!("{}", distrobox::start(&runner, &config, &name)?);
            Ok(())
        }
        Some(CliCommand::Stop { name }) => {
            println!("{}", distrobox::stop(&runner, &config, &name)?);
            Ok(())
        }
        Some(CliCommand::Enter { name }) => distrobox::enter(&runner, &config, &name),
    }
}
