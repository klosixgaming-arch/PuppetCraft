use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use puppetcraft_engine::Session;

#[derive(Debug, Parser)]
#[command(name = "puppetcraft-cli", about = "Headless CLI and MCP server for PuppetCraft")]
struct Cli {
    #[command(subcommand)]
    command: CliCommand,
}

#[derive(Debug, Subcommand)]
enum CliCommand {
    /// List registered engine commands as JSON.
    Commands,
    /// Import a layered PSD, .puppet archive, PNG, or JPEG and print the rig summary as JSON.
    Import {
        /// Path to a `.psd`, `.puppet`, `.png`, `.jpg`, or `.jpeg` file.
        path: PathBuf,
    },
    /// Import a WAV or AIFF audio clip and print the generated lip-sync track summary as JSON.
    ImportAudio {
        /// Path to a `.wav` or `.aiff` audio file.
        path: PathBuf,
    },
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
        CliCommand::Commands => match serde_json::to_string_pretty(&Session::commands()) {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("puppetcraft-cli: failed to serialize commands: {err}");
                ExitCode::FAILURE
            }
        },
        CliCommand::Import { path } => run_import("puppet.import", &path),
        CliCommand::ImportAudio { path } => run_import("audio.import", &path),
        CliCommand::Mcp { automation_read_root, automation_write_root } => {
            let (Some(read_root), Some(write_root)) = (automation_read_root, automation_write_root) else {
                eprintln!("puppetcraft-cli mcp: refusing to start without both --automation-read-root and --automation-write-root");
                return ExitCode::FAILURE;
            };
            eprintln!("puppetcraft-cli mcp: not yet implemented (read root: {}, write root: {})", read_root.display(), write_root.display());
            ExitCode::FAILURE
        }
    }
}

fn run_import(command: &str, path: &std::path::Path) -> ExitCode {
    let mut session = Session::default();
    let args = serde_json::json!({ "path": path.to_string_lossy() });
    match session.execute(command, &args) {
        Ok(result) => match serde_json::to_string_pretty(&result) {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("puppetcraft-cli: failed to serialize output: {err}");
                ExitCode::FAILURE
            }
        },
        Err(err) => {
            eprintln!("puppetcraft-cli {command}: {err}");
            ExitCode::FAILURE
        }
    }
}
