use agent_awake_core::{AgentSafeMode, DoctorReport, JsonSessionStore, LidActions, SafeModeStatus};
#[cfg(target_os = "linux")]
use agent_awake_linux_power::SystemdInhibitBackend as PlatformBackend;
#[cfg(target_os = "macos")]
use agent_awake_macos_power::CaffeinateBackend as PlatformBackend;
#[cfg(target_os = "windows")]
use agent_awake_windows_power::PowercfgBackend as PlatformBackend;
use serde::Serialize;
use std::{
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, State, WindowEvent,
};

type Service = AgentSafeMode<PlatformBackend, JsonSessionStore>;

struct AppState {
    service: Arc<Mutex<Service>>,
    log_file: std::path::PathBuf,
}

#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum StatusDto {
    Off,
    On {
        started_at: String,
        touched_scheme_count: usize,
    },
    RestoreNeeded {
        started_at: String,
        touched_scheme_count: usize,
    },
}

#[derive(Debug, Serialize)]
struct DoctorDto {
    os: String,
    platform: String,
    active_scheme: Option<String>,
    lid_actions: Option<LidActions>,
    system_sleep_supported: bool,
    lid_action_supported: bool,
    lid_action_hidden: bool,
    restore_supported: bool,
    restore_state_exists: bool,
    recommended_fix: Option<String>,
    platform_notes: Vec<String>,
    warnings: Vec<String>,
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter("agent_awake=info")
        .with_target(false)
        .init();

    tauri::Builder::default()
        .setup(|app| {
            let backend = PlatformBackend::new().map_err(|error| error.to_string())?;
            let log_file = backend.log_file();
            let store = JsonSessionStore::new(backend.state_file());
            let service = Arc::new(Mutex::new(AgentSafeMode::new(backend, store)));

            app.manage(AppState {
                service: Arc::clone(&service),
                log_file,
            });

            build_tray(app.handle())?;
            start_reapply_poller(app.handle().clone());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            turn_on, turn_off, status, restore, doctor, open_logs
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to run Agent Awake");
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle", "Toggle Agent Safe Mode", true, None::<&str>)?;
    let status = MenuItem::with_id(app, "status", "Show Status", true, None::<&str>)?;
    let doctor = MenuItem::with_id(app, "doctor", "Doctor", true, None::<&str>)?;
    let restore = MenuItem::with_id(
        app,
        "restore",
        "Restore Previous Settings",
        true,
        None::<&str>,
    )?;
    let logs = MenuItem::with_id(app, "logs", "Open Logs", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &status, &doctor, &restore, &logs, &quit])?;

    TrayIconBuilder::with_id("agent-awake")
        .tooltip("Agent Awake")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle" => {
                let _ = toggle_from_tray(app);
            }
            "status" | "doctor" => {
                let _ = show_main_window(app);
            }
            "restore" => {
                let _ = restore_from_tray(app);
            }
            "logs" => {
                let _ = open_logs_from_tray(app);
            }
            "quit" => {
                let _ = restore_from_tray(app);
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;

    Ok(())
}

fn start_reapply_poller(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(15));
        let Some(state) = app.try_state::<AppState>() else {
            continue;
        };
        {
            if let Ok(mut service) = state.service.lock() {
                let _ = service.reapply();
            };
        }
    });
}

#[tauri::command]
fn turn_on(state: State<'_, AppState>) -> Result<StatusDto, String> {
    let mut service = state.service.lock().map_err(|error| error.to_string())?;
    service
        .enable()
        .map(status_to_dto)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn turn_off(state: State<'_, AppState>) -> Result<StatusDto, String> {
    let mut service = state.service.lock().map_err(|error| error.to_string())?;
    service
        .disable()
        .map(status_to_dto)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn status(state: State<'_, AppState>) -> Result<StatusDto, String> {
    let service = state.service.lock().map_err(|error| error.to_string())?;
    service
        .status()
        .map(status_to_dto)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn restore(state: State<'_, AppState>) -> Result<StatusDto, String> {
    let mut service = state.service.lock().map_err(|error| error.to_string())?;
    service
        .restore()
        .map(status_to_dto)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn doctor(state: State<'_, AppState>) -> Result<DoctorDto, String> {
    let service = state.service.lock().map_err(|error| error.to_string())?;
    service
        .doctor()
        .map(doctor_to_dto)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn open_logs(state: State<'_, AppState>) -> Result<(), String> {
    open_path(&state.log_file)
}

fn toggle_from_tray(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut service = state.service.lock().map_err(|error| error.to_string())?;
    match service.status().map_err(|error| error.to_string())? {
        SafeModeStatus::On { .. } => {
            service.disable().map_err(|error| error.to_string())?;
        }
        SafeModeStatus::Off | SafeModeStatus::RestoreNeeded { .. } => {
            service.enable().map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn restore_from_tray(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut service = state.service.lock().map_err(|error| error.to_string())?;
    service.restore().map_err(|error| error.to_string())?;
    Ok(())
}

fn open_logs_from_tray(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    open_path(&state.log_file)
}

fn show_main_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("main") {
        window.show()?;
        window.set_focus()?;
    }
    Ok(())
}

fn open_path(path: &std::path::Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(|error| format!("failed to open {}: {error}", path.display()))?;
    }

    #[cfg(not(windows))]
    {
        let _ = path;
        return Err("opening logs is currently implemented on Windows only".to_string());
    }

    Ok(())
}

fn status_to_dto(status: SafeModeStatus) -> StatusDto {
    match status {
        SafeModeStatus::Off => StatusDto::Off,
        SafeModeStatus::On {
            started_at,
            touched_scheme_count,
        } => StatusDto::On {
            started_at: started_at.to_rfc3339(),
            touched_scheme_count,
        },
        SafeModeStatus::RestoreNeeded {
            started_at,
            touched_scheme_count,
        } => StatusDto::RestoreNeeded {
            started_at: started_at.to_rfc3339(),
            touched_scheme_count,
        },
    }
}

fn doctor_to_dto(report: DoctorReport) -> DoctorDto {
    DoctorDto {
        os: report.os,
        platform: report.platform,
        active_scheme: report.active_scheme.map(|scheme| scheme.to_string()),
        lid_actions: report.lid_actions,
        system_sleep_supported: report.system_sleep_supported,
        lid_action_supported: report.lid_action_supported,
        lid_action_hidden: report.lid_action_hidden,
        restore_supported: report.restore_supported,
        restore_state_exists: report.restore_state_exists,
        recommended_fix: report.recommended_fix,
        platform_notes: report.platform_notes,
        warnings: report.warnings,
    }
}
