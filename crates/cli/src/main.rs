mod mcp;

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
    /// Import a layered PSD or SVG artwork file and print the resulting rig summary as JSON.
    Import {
        /// Path to a `.psd` or `.svg` file.
        path: PathBuf,
    },
    /// Compute a Lip Sync viseme take from a WAV or AIFF audio file and print the summary as JSON.
    Lipsync {
        /// Path to a `.wav` or `.aiff` file.
        path: PathBuf,
    },
    /// Render a scene frame to PNG through the CPU oracle renderer.
    Render {
        #[arg(long, default_value_t = 0)]
        frame: u64,
        #[arg(long)]
        out: PathBuf,
    },
    /// Export a range of scene frames as a numbered PNG sequence.
    ExportSequence {
        #[arg(long, default_value_t = 0)]
        start: u64,
        #[arg(long, default_value_t = 23)]
        end: u64,
        #[arg(long)]
        out_dir: PathBuf,
    },
    /// Validate puppets in the active scene and print rig diagnostics as JSON.
    Validate,
    /// Compute Lip Sync viseme keys from an SRT or WebVTT transcript file.
    TranscriptLipsync {
        /// Path to a `.srt` or `.vtt` subtitle file.
        path: PathBuf,
    },
    /// Export a rendered frame range as a grid PNG sprite sheet + JSON atlas.
    ExportSpritesheet {
        #[arg(long, default_value_t = 0)]
        start: u64,
        #[arg(long, default_value_t = 7)]
        end: u64,
        #[arg(long, default_value_t = 4)]
        columns: u64,
        #[arg(long)]
        out: PathBuf,
    },
    /// Export a rendered frame range as an Animated PNG (APNG).
    ExportApng {
        #[arg(long, default_value_t = 0)]
        start: u64,
        #[arg(long, default_value_t = 23)]
        end: u64,
        #[arg(long)]
        out: PathBuf,
    },
    /// Export a rendered frame range as an Animated GIF89a.
    ExportGif {
        #[arg(long, default_value_t = 0)]
        start: u64,
        #[arg(long, default_value_t = 23)]
        end: u64,
        #[arg(long)]
        out: PathBuf,
    },
    /// Execute a JSON batch script of engine commands atomically.
    Batch {
        /// Path to a JSON file containing an array of `{ "command": ..., "args": ... }` steps.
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
        CliCommand::Import { path } => {
            let mut session = Session::default();
            let args = serde_json::json!({ "path": path.to_string_lossy() });
            match session.execute("puppet.import", &args) {
                Ok(result) => match serde_json::to_string_pretty(&result) {
                    Ok(json) => {
                        println!("{json}");
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("puppetcraft-cli: failed to serialize result: {err}");
                        ExitCode::FAILURE
                    }
                },
                Err(err) => {
                    eprintln!("puppetcraft-cli import: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        CliCommand::Lipsync { path } => {
            let mut session = Session::default();
            let args = serde_json::json!({ "path": path.to_string_lossy() });
            match session.execute("lipsync.compute", &args) {
                Ok(result) => match serde_json::to_string_pretty(&result) {
                    Ok(json) => {
                        println!("{json}");
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("puppetcraft-cli lipsync: failed to serialize result: {err}");
                        ExitCode::FAILURE
                    }
                },
                Err(err) => {
                    eprintln!("puppetcraft-cli lipsync: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        CliCommand::Render { frame, out } => {
            let mut session = Session::default();
            let args = serde_json::json!({ "frame": frame, "path": out.to_string_lossy() });
            match session.execute("scene.snapshot", &args) {
                Ok(result) => match serde_json::to_string_pretty(&result) {
                    Ok(json) => {
                        println!("{json}");
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("puppetcraft-cli render: failed to serialize result: {err}");
                        ExitCode::FAILURE
                    }
                },
                Err(err) => {
                    eprintln!("puppetcraft-cli render: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        CliCommand::ExportSequence { start, end, out_dir } => {
            let mut session = Session::default();
            let args = serde_json::json!({ "start_frame": start, "end_frame": end, "out_dir": out_dir.to_string_lossy() });
            match session.execute("scene.export_sequence", &args) {
                Ok(result) => match serde_json::to_string_pretty(&result) {
                    Ok(json) => {
                        println!("{json}");
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("puppetcraft-cli export-sequence: failed to serialize result: {err}");
                        ExitCode::FAILURE
                    }
                },
                Err(err) => {
                    eprintln!("puppetcraft-cli export-sequence: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        CliCommand::Validate => {
            let mut session = Session::default();
            run_and_print(&mut session, "puppet.validate", &serde_json::json!({}), "validate")
        }
        CliCommand::TranscriptLipsync { path } => {
            let mut session = Session::default();
            run_and_print(&mut session, "lipsync.from_transcript", &serde_json::json!({ "path": path.to_string_lossy() }), "transcript-lipsync")
        }
        CliCommand::ExportSpritesheet { start, end, columns, out } => {
            let mut session = Session::default();
            let args = serde_json::json!({ "start_frame": start, "end_frame": end, "columns": columns, "path": out.to_string_lossy() });
            run_and_print(&mut session, "scene.export_spritesheet", &args, "export-spritesheet")
        }
        CliCommand::ExportApng { start, end, out } => {
            let mut session = Session::default();
            let args = serde_json::json!({ "start_frame": start, "end_frame": end, "path": out.to_string_lossy() });
            run_and_print(&mut session, "scene.export_apng", &args, "export-apng")
        }
        CliCommand::ExportGif { start, end, out } => {
            let mut session = Session::default();
            let args = serde_json::json!({ "start_frame": start, "end_frame": end, "path": out.to_string_lossy() });
            run_and_print(&mut session, "scene.export_gif", &args, "export-gif")
        }
        CliCommand::Batch { path } => {
            let raw = match std::fs::read_to_string(&path) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("puppetcraft-cli batch: failed to read {}: {err}", path.display());
                    return ExitCode::FAILURE;
                }
            };
            let steps: serde_json::Value = match serde_json::from_str(&raw) {
                Ok(v) => v,
                Err(err) => {
                    eprintln!("puppetcraft-cli batch: invalid JSON: {err}");
                    return ExitCode::FAILURE;
                }
            };
            let mut session = Session::default();
            run_and_print(&mut session, "engine.run_batch", &serde_json::json!({ "steps": steps }), "batch")
        }
        CliCommand::Mcp { automation_read_root, automation_write_root } => {
            let (Some(read_root), Some(write_root)) = (automation_read_root, automation_write_root) else {
                eprintln!("puppetcraft-cli mcp: refusing to start without both --automation-read-root and --automation-write-root");
                return ExitCode::FAILURE;
            };
            match mcp::run_stdio_mcp(read_root, write_root) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("puppetcraft-cli mcp: {err}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

fn run_and_print(session: &mut Session, command: &str, args: &serde_json::Value, label: &str) -> ExitCode {
    match session.execute(command, args) {
        Ok(result) => match serde_json::to_string_pretty(&result) {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("puppetcraft-cli {label}: failed to serialize result: {err}");
                ExitCode::FAILURE
            }
        },
        Err(err) => {
            eprintln!("puppetcraft-cli {label}: {err}");
            ExitCode::FAILURE
        }
    }
}
