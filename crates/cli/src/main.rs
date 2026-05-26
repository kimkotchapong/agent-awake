use agent_awake_core::{AgentSafeMode, JsonSessionStore, SafeModeStatus};
#[cfg(target_os = "linux")]
use agent_awake_linux_power::SystemdInhibitBackend as PlatformBackend;
#[cfg(target_os = "macos")]
use agent_awake_macos_power::CaffeinateBackend as PlatformBackend;
#[cfg(target_os = "windows")]
use agent_awake_windows_power::PowercfgBackend as PlatformBackend;
use anyhow::Context;
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "agent-awake")]
#[command(about = "Keep AI agents running when your laptop would normally sleep")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Turn Agent Safe Mode on for the active Windows power scheme.
    On,
    /// Turn Agent Safe Mode off and restore touched power settings.
    Off,
    /// Show current Agent Safe Mode state.
    Status,
    /// Restore settings from the previous session snapshot.
    Restore,
    /// Print diagnostics for power settings and restore state.
    Doctor,
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("agent_awake=info")
        .with_target(false)
        .without_time()
        .init();

    let cli = Cli::parse();
    let backend = PlatformBackend::new().context("failed to initialize platform power backend")?;
    let store = JsonSessionStore::new(backend.state_file());
    let mut service = AgentSafeMode::new(backend, store);

    match cli.command {
        Command::On => {
            let status = service.enable()?;
            print_status(&status);
            println!("Agent Safe Mode is on.");
            println!(
                "Note: CLI sleep inhibition lasts only while this process runs. Use the desktop app for long-running protection."
            );
        }
        Command::Off => {
            service.disable()?;
            println!("Agent Safe Mode is off. Restored touched power settings.");
        }
        Command::Status => {
            let status = service.status()?;
            print_status(&status);
        }
        Command::Restore => {
            service.restore()?;
            println!("Restored previous settings and cleared session state.");
        }
        Command::Doctor => {
            let report = service.doctor()?;
            println!("OS: {}", report.os);
            println!("Platform: {}", report.platform);
            println!(
                "Active scheme: {}",
                report
                    .active_scheme
                    .map(|scheme| scheme.to_string())
                    .unwrap_or_else(|| "unknown".to_string())
            );
            println!(
                "Lid actions: {}",
                report
                    .lid_actions
                    .map(|actions| format!("AC={}, DC={}", actions.ac, actions.dc))
                    .unwrap_or_else(|| "unknown".to_string())
            );
            println!("Can keep system awake: {}", report.system_sleep_supported);
            println!("Can control lid close: {}", report.lid_action_supported);
            println!("Windows hides lid setting: {}", report.lid_action_hidden);
            println!("Can restore changed settings: {}", report.restore_supported);
            println!(
                "Saved settings waiting to restore: {}",
                report.restore_state_exists
            );
            println!(
                "What this means: {}",
                report.recommended_fix.unwrap_or_else(|| "none".to_string())
            );
            if report.warnings.is_empty() {
                println!("Warnings: none");
            } else {
                println!("Warnings:");
                for warning in report.warnings {
                    println!("- {warning}");
                }
            }
            if !report.platform_notes.is_empty() {
                println!("Notes:");
                for note in report.platform_notes {
                    println!("- {note}");
                }
            }
        }
    }

    Ok(())
}

fn print_status(status: &SafeModeStatus) {
    match status {
        SafeModeStatus::Off => println!("Status: OFF"),
        SafeModeStatus::On {
            started_at,
            touched_scheme_count,
        } => {
            println!("Status: ON");
            println!("Started at: {started_at}");
            println!("Touched schemes: {touched_scheme_count}");
        }
        SafeModeStatus::RestoreNeeded {
            started_at,
            touched_scheme_count,
        } => {
            println!("Status: RESTORE NEEDED");
            println!("Started at: {started_at}");
            println!("Touched schemes: {touched_scheme_count}");
        }
    }
}
