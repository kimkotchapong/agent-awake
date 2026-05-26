use agent_awake_core::{
    DoctorReport, LidActions, PowerBackend, PowerError, SchemeId, SleepInhibition,
};
use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
};

pub const APP_DIR_NAME: &str = "agent-awake";
pub const STATE_FILE_NAME: &str = "session.json";

#[derive(Debug, Clone)]
pub struct SystemdInhibitBackend {
    state_dir: PathBuf,
}

impl SystemdInhibitBackend {
    pub fn new() -> Result<Self, PowerError> {
        let base = dirs::data_local_dir().ok_or_else(|| {
            PowerError::Message("could not locate the local application data directory".to_string())
        })?;

        Ok(Self {
            state_dir: base.join(APP_DIR_NAME),
        })
    }

    pub fn state_file(&self) -> PathBuf {
        self.state_dir.join(STATE_FILE_NAME)
    }

    pub fn log_file(&self) -> PathBuf {
        self.state_dir.join("agent-awake.log")
    }
}

impl PowerBackend for SystemdInhibitBackend {
    type Inhibition = SystemdInhibition;

    fn supports_lid_policy(&self) -> bool {
        false
    }

    fn current_scheme(&self) -> Result<SchemeId, PowerError> {
        Err(PowerError::Message(
            "Linux does not expose Windows-style power schemes".to_string(),
        ))
    }

    fn lid_actions(&self, _scheme: &SchemeId) -> Result<LidActions, PowerError> {
        Err(PowerError::Message(
            "Linux lid behavior depends on systemd-logind and desktop settings".to_string(),
        ))
    }

    fn set_lid_actions(&self, _scheme: &SchemeId, _actions: LidActions) -> Result<(), PowerError> {
        Err(PowerError::Message(
            "Agent Awake does not edit Linux logind configuration".to_string(),
        ))
    }

    fn inhibit_system_sleep(&self) -> Result<Self::Inhibition, PowerError> {
        SystemdInhibition::start()
    }

    fn doctor(&self, restore_state_exists: bool) -> Result<DoctorReport, PowerError> {
        let systemd_inhibit_available = command_available("systemd-inhibit", &["--version"]);
        let loginctl_available = command_available("loginctl", &["--version"]);
        let mut warnings = Vec::new();

        if !systemd_inhibit_available {
            warnings.push(
                "systemd-inhibit was not found. This Linux backend needs systemd.".to_string(),
            );
        }
        if !loginctl_available {
            warnings.push(
                "loginctl was not found, so systemd-logind may not be available.".to_string(),
            );
        }

        Ok(DoctorReport {
            os: std::env::consts::OS.to_string(),
            platform: "Linux".to_string(),
            active_scheme: None,
            lid_actions: None,
            system_sleep_supported: systemd_inhibit_available,
            lid_action_supported: systemd_inhibit_available,
            lid_action_hidden: false,
            restore_supported: false,
            sleep_inhibition_active: false,
            restore_state_exists,
            recommended_fix: Some(
                "Agent Awake can ask systemd-logind to block sleep and lid-switch handling while the app is running."
                    .to_string(),
            ),
            platform_notes: vec![
                "Uses systemd-inhibit with idle, sleep, and handle-lid-switch locks.".to_string(),
                "Does not edit /etc/systemd/logind.conf.".to_string(),
            ],
            warnings,
        })
    }
}

#[derive(Debug)]
pub struct SystemdInhibition {
    child: Child,
}

impl SystemdInhibition {
    fn start() -> Result<Self, PowerError> {
        let child = Command::new("systemd-inhibit")
            .args(systemd_inhibit_args())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|source| {
                PowerError::Message(format!("failed to start systemd-inhibit: {source}"))
            })?;

        Ok(Self { child })
    }
}

impl SleepInhibition for SystemdInhibition {
    fn release(&mut self) -> Result<(), PowerError> {
        if let Err(source) = self.child.kill() {
            if source.kind() != std::io::ErrorKind::InvalidInput {
                return Err(PowerError::Message(format!(
                    "failed to stop systemd-inhibit: {source}"
                )));
            }
        }

        let _ = self.child.wait();
        Ok(())
    }
}

pub fn systemd_inhibit_args() -> &'static [&'static str] {
    &[
        "--what=idle:sleep:handle-lid-switch",
        "--mode=block",
        "--who=Agent Awake",
        "--why=Keep AI agent work running",
        "sleep",
        "infinity",
    ]
}

fn command_available(command: &str, args: &[&str]) -> bool {
    Command::new(command)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systemd_inhibit_blocks_idle_sleep_and_lid_switch() {
        assert!(systemd_inhibit_args().contains(&"--what=idle:sleep:handle-lid-switch"));
        assert!(systemd_inhibit_args().contains(&"--mode=block"));
        assert!(systemd_inhibit_args().contains(&"sleep"));
        assert!(systemd_inhibit_args().contains(&"infinity"));
    }
}
