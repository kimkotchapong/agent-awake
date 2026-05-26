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
pub struct CaffeinateBackend {
    state_dir: PathBuf,
}

impl CaffeinateBackend {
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

impl PowerBackend for CaffeinateBackend {
    type Inhibition = CaffeinateInhibition;

    fn supports_lid_policy(&self) -> bool {
        false
    }

    fn current_scheme(&self) -> Result<SchemeId, PowerError> {
        Err(PowerError::Message(
            "macOS does not expose Windows-style power schemes".to_string(),
        ))
    }

    fn lid_actions(&self, _scheme: &SchemeId) -> Result<LidActions, PowerError> {
        Err(PowerError::Message(
            "macOS lid-close behavior depends on clamshell rules and hardware state".to_string(),
        ))
    }

    fn set_lid_actions(&self, _scheme: &SchemeId, _actions: LidActions) -> Result<(), PowerError> {
        Err(PowerError::Message(
            "Agent Awake does not edit macOS lid settings".to_string(),
        ))
    }

    fn inhibit_system_sleep(&self) -> Result<Self::Inhibition, PowerError> {
        CaffeinateInhibition::start()
    }

    fn doctor(&self, restore_state_exists: bool) -> Result<DoctorReport, PowerError> {
        let caffeinate_available = command_available("caffeinate");
        let mut warnings = Vec::new();
        if !caffeinate_available {
            warnings.push("The macOS caffeinate command was not found.".to_string());
        }

        Ok(DoctorReport {
            os: std::env::consts::OS.to_string(),
            platform: "macOS".to_string(),
            active_scheme: None,
            lid_actions: None,
            system_sleep_supported: caffeinate_available,
            lid_action_supported: false,
            lid_action_hidden: false,
            restore_supported: false,
            sleep_inhibition_active: false,
            restore_state_exists,
            recommended_fix: Some(
                "Agent Awake can keep macOS awake while the app is running. Closed-lid behavior still depends on charger, external display, and macOS clamshell rules."
                    .to_string(),
            ),
            platform_notes: vec![
                "Uses caffeinate -dimsu while Agent Awake is on.".to_string(),
                "Does not edit persistent macOS power settings.".to_string(),
            ],
            warnings,
        })
    }
}

#[derive(Debug)]
pub struct CaffeinateInhibition {
    child: Child,
}

impl CaffeinateInhibition {
    fn start() -> Result<Self, PowerError> {
        let child = Command::new("caffeinate")
            .args(caffeinate_args())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|source| {
                PowerError::Message(format!("failed to start caffeinate: {source}"))
            })?;

        Ok(Self { child })
    }
}

impl SleepInhibition for CaffeinateInhibition {
    fn release(&mut self) -> Result<(), PowerError> {
        if let Err(source) = self.child.kill() {
            if source.kind() != std::io::ErrorKind::InvalidInput {
                return Err(PowerError::Message(format!(
                    "failed to stop caffeinate: {source}"
                )));
            }
        }

        let _ = self.child.wait();
        Ok(())
    }
}

pub fn caffeinate_args() -> &'static [&'static str] {
    &["-dimsu"]
}

fn command_available(command: &str) -> bool {
    Command::new(command)
        .arg("-h")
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
    fn caffeinate_uses_expected_sleep_inhibition_flags() {
        assert_eq!(caffeinate_args(), &["-dimsu"]);
    }
}
