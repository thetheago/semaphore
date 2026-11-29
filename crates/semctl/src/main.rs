use clap::{Parser, Subcommand};
use sem_core::ipc::{send_sessions, send_set_labeled, send_status};
use sem_core::state::LightState;
use semctl::doctor;
use semctl::install;

#[derive(Parser)]
#[command(name = "semctl", about = "Control Semaphore from hooks and scripts")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Set light state (green, yellow, red)
    Set {
        state: String,
        #[arg(long, default_value = "default")]
        session: String,
        #[arg(long, default_value = "hook")]
        source: String,
        #[arg(long, default_value = "")]
        reason: String,
        /// Label shown under this agent's light (e.g. project folder)
        #[arg(long, default_value = "")]
        label: String,
    },
    Green {
        #[arg(long, default_value = "default")]
        session: String,
        #[arg(long, default_value = "hook")]
        source: String,
        #[arg(long, default_value = "idle")]
        reason: String,
        /// Label shown under this agent's light (e.g. project folder)
        #[arg(long, default_value = "")]
        label: String,
    },
    Yellow {
        #[arg(long, default_value = "default")]
        session: String,
        #[arg(long, default_value = "hook")]
        source: String,
        #[arg(long, default_value = "thinking")]
        reason: String,
        /// Label shown under this agent's light (e.g. project folder)
        #[arg(long, default_value = "")]
        label: String,
    },
    Red {
        #[arg(long, default_value = "default")]
        session: String,
        #[arg(long, default_value = "hook")]
        source: String,
        #[arg(long, default_value = "writing")]
        reason: String,
        /// Label shown under this agent's light (e.g. project folder)
        #[arg(long, default_value = "")]
        label: String,
    },
    /// Query aggregated state
    Status,
    /// List every tracked agent session and its light
    Sessions {
        /// Print raw JSON
        #[arg(long)]
        json: bool,
    },
    /// Install hook adapters
    Install {
        #[arg(long)]
        all: bool,
        tool: Option<String>,
    },
    /// Remove Semaphore hook entries
    Uninstall {
        #[arg(long)]
        all: bool,
        tool: Option<String>,
    },
    /// Diagnose installation
    Doctor,
    /// Launch the Semaphore desktop app if not already running
    Launch,
    /// Generic hook entry: reads the tool's JSON payload from stdin and sets
    /// the light for that session (used by `sem-hook`)
    Hook {
        state: String,
        #[arg(default_value = "event")]
        reason: String,
        #[arg(default_value = "hook")]
        source: String,
    },
    /// Cursor beforeSubmitPrompt: cache composer mode and set yellow
    CursorPrompt,
    /// Cursor stop: idle for Ask, awaiting-input for Agent
    CursorStop,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let code = match run(cli).await {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("semctl: {err}");
            0
        }
    };
    std::process::exit(code);
}

async fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    match cli.command {
        Commands::Set {
            state,
            session,
            source,
            reason,
            label,
        } => {
            let parsed = LightState::parse(&state)
                .ok_or_else(|| format!("unknown state: {state}"))?;
            let _ = send_set_labeled(parsed, &session, &source, &reason, &label).await?;
        }
        Commands::Green {
            session,
            source,
            reason,
            label,
        } => {
            let _ =
                send_set_labeled(LightState::Green, &session, &source, &reason, &label).await?;
        }
        Commands::Yellow {
            session,
            source,
            reason,
            label,
        } => {
            let _ =
                send_set_labeled(LightState::Yellow, &session, &source, &reason, &label).await?;
        }
        Commands::Red {
            session,
            source,
            reason,
            label,
        } => {
            let _ =
                send_set_labeled(LightState::Red, &session, &source, &reason, &label).await?;
        }
        Commands::Status => {
            let response = send_status().await?;
            println!("{}", response.state);
        }
        Commands::Sessions { json } => {
            let response = send_sessions().await?;
            let sessions = response.sessions.unwrap_or_default();
            if json {
                println!("{}", serde_json::to_string_pretty(&sessions)?);
            } else if sessions.is_empty() {
                println!("no active sessions");
            } else {
                for s in sessions {
                    let state = if s.awaiting_input {
                        "awaiting-input".to_string()
                    } else {
                        format!("{:?}", s.state).to_lowercase()
                    };
                    let label = if s.label.is_empty() { "-" } else { s.label.as_str() };
                    println!("{state:<15} {:<12} {label:<20} {}", s.source, s.id);
                }
            }
        }
        Commands::Install { all, tool } => {
            install::run_install(all, tool.as_deref())?;
        }
        Commands::Uninstall { all, tool } => {
            install::run_uninstall(all, tool.as_deref())?;
        }
        Commands::Doctor => {
            doctor::run()?;
        }
        Commands::Launch => {
            semctl::launch::launch_app()?;
        }
        Commands::Hook {
            state,
            reason,
            source,
        } => {
            let input = read_stdin().unwrap_or_default();
            semctl::hook::handle_hook(&state, &reason, &source, &input).await?;
        }
        Commands::CursorPrompt => {
            let input = read_stdin()?;
            semctl::cursor_hooks::handle_cursor_prompt(&input).await?;
        }
        Commands::CursorStop => {
            let input = read_stdin()?;
            semctl::cursor_hooks::handle_cursor_stop(&input).await?;
        }
    }
    Ok(())
}

fn read_stdin() -> Result<String, Box<dyn std::error::Error>> {
    use std::io::Read;
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input)?;
    Ok(input)
}
