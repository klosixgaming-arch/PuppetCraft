use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use puppetcraft_engine::Session;

#[derive(Debug, Parser)]
#[command(name = "puppetcraft-cli", about = "Headless CLI and MCP server for PuppetCraft")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// List registered engine commands as JSON.
    Commands,
    /// Start the MCP automation entry point (requires explicit read and write roots).
    Mcp {
        #[arg(long)]
        automation_read_root: Option<PathBuf>,
        #[arg(long)]
        automation_write_root: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::Commands => match serde_json::to_string_pretty(&Session::commands()) {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("puppetcraft-cli: failed to serialize commands: {err}");
                ExitCode::FAILURE
            }
        },
        Commands::Mcp { automation_read_root, automation_write_root } => {
            let (Some(read_root), Some(write_root)) = (automation_read_root, automation_write_root) else {
                eprintln!("puppetcraft-cli mcp: refusing to start without both --automation-read-root and --automation-write-root");
                return ExitCode::FAILURE;
            };
            eprintln!(
                "puppetcraft-cli mcp: not yet implemented (read root: {}, write root: {})",
                read_root.display(),
                write_root.display()
            );
            ExitCode::FAILURE
        }
    }
}
