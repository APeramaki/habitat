use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "habitat", version, about = "A small Distrobox launcher")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<CliCommand>,
}

#[derive(Debug, Subcommand)]
pub enum CliCommand {
    /// List discovered and configured environments
    List,
    /// Show status for one environment, or all
    Status { name: Option<String> },
    /// Start an environment without entering it
    Start { name: String },
    /// Stop an environment
    Stop { name: String },
    /// Enter an environment, starting it first if needed
    Enter { name: String },
}
