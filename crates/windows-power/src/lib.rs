use agent_awake_core::{
    DoctorReport, LidActions, PowerBackend, PowerError, SchemeId, SleepInhibition,
};
use std::{
    path::PathBuf,
    process::{Command, Output},
    thread,
    time::Duration,
};

const SUB_BUTTONS_ALIAS: &str = "SUB_BUTTONS";
const LID_ACTION_ALIAS: &str = "LIDACTION";
const SUB_BUTTONS_GUID: &str = "4f971e89-eebd-4455-a8de-9e59040e7347";
const LID_ACTION_GUID: &str = "5ca83367-6e45-459f-a27b-476b1d01c936";

pub const APP_DIR_NAME: &str = "agent-awake";
pub const STATE_FILE_NAME: &str = "session.json";

#[derive(Debug, Clone)]
pub struct PowercfgBackend {
    state_dir: PathBuf,
}

impl PowercfgBackend {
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

    pub fn reapply_poller<F>(interval: Duration, mut reapply: F) -> thread::JoinHandle<()>
    where
        F: FnMut() + Send + 'static,
    {
        thread::spawn(move || loop {
            thread::sleep(interval);
            reapply();
        })
    }

    fn powercfg(args: &[&str]) -> Result<Output, PowerError> {
        let mut command = Command::new("powercfg");
        command.args(args);

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }

        command
            .output()
            .map_err(|source| PowerError::Message(format!("failed to run powercfg: {source}")))
    }

    fn powercfg_success(args: &[&str]) -> Result<String, PowerError> {
        let output = Self::powercfg(args)?;
        if !output.status.success() {
            return Err(PowerError::Message(format!(
                "powercfg {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

impl PowerBackend for PowercfgBackend {
    type Inhibition = PlatformSleepInhibition;

    fn current_scheme(&self) -> Result<SchemeId, PowerError> {
        let output = Self::powercfg_success(&["/getactivescheme"])?;
        parse_active_scheme(&output)
    }

    fn lid_actions(&self, scheme: &SchemeId) -> Result<LidActions, PowerError> {
        self.lid_actions_qh_alias(scheme)
            .or_else(|_| self.lid_actions_qh_guid(scheme))
            .or_else(|_| self.lid_actions_query_alias(scheme))
    }

    fn set_lid_actions(&self, scheme: &SchemeId, actions: LidActions) -> Result<(), PowerError> {
        Self::powercfg_success(&[
            "/setacvalueindex",
            &scheme.0,
            SUB_BUTTONS_GUID,
            LID_ACTION_GUID,
            &actions.ac.to_string(),
        ])?;
        Self::powercfg_success(&[
            "/setdcvalueindex",
            &scheme.0,
            SUB_BUTTONS_GUID,
            LID_ACTION_GUID,
            &actions.dc.to_string(),
        ])?;
        Ok(())
    }

    fn inhibit_system_sleep(&self) -> Result<Self::Inhibition, PowerError> {
        PlatformSleepInhibition::activate()
    }

    fn doctor(&self, restore_state_exists: bool) -> Result<DoctorReport, PowerError> {
        let active_scheme = self.current_scheme().ok();
        let visible_lid_actions = active_scheme
            .as_ref()
            .and_then(|scheme| self.lid_actions_query_alias(scheme).ok());
        let lid_actions = active_scheme
            .as_ref()
            .and_then(|scheme| self.lid_actions(scheme).ok());
        let lid_action_supported = lid_actions.is_some();
        let lid_action_hidden = lid_action_supported && visible_lid_actions.is_none();
        let mut warnings = Vec::new();

        if active_scheme.is_none() {
            warnings.push("Windows did not tell us which power plan is active.".to_string());
        }
        if lid_actions.is_none() {
            warnings.push(
                "Windows did not show the lid-close setting for this power plan.".to_string(),
            );
        }
        if lid_action_hidden {
            warnings.push(
                "Windows hides this laptop's lid setting, but Agent Awake can still read it."
                    .to_string(),
            );
        }

        let recommended_fix = lid_actions.and_then(recommended_lid_fix);

        Ok(DoctorReport {
            os: std::env::consts::OS.to_string(),
            platform: "Windows".to_string(),
            active_scheme,
            lid_actions,
            system_sleep_supported: true,
            lid_action_supported,
            lid_action_hidden,
            restore_supported: true,
            sleep_inhibition_active: false,
            restore_state_exists,
            recommended_fix,
            platform_notes: vec![
                "Windows support includes lid-close settings and system sleep protection."
                    .to_string(),
            ],
            warnings,
        })
    }
}

impl PowercfgBackend {
    fn lid_actions_qh_alias(&self, scheme: &SchemeId) -> Result<LidActions, PowerError> {
        let output =
            Self::powercfg_success(&["/qh", &scheme.0, SUB_BUTTONS_ALIAS, LID_ACTION_ALIAS])?;
        parse_lid_actions(&output)
    }

    fn lid_actions_qh_guid(&self, scheme: &SchemeId) -> Result<LidActions, PowerError> {
        let output =
            Self::powercfg_success(&["/qh", &scheme.0, SUB_BUTTONS_GUID, LID_ACTION_GUID])?;
        parse_lid_actions(&output)
    }

    fn lid_actions_query_alias(&self, scheme: &SchemeId) -> Result<LidActions, PowerError> {
        let output =
            Self::powercfg_success(&["/query", &scheme.0, SUB_BUTTONS_ALIAS, LID_ACTION_ALIAS])?;
        parse_lid_actions(&output)
    }
}

pub fn parse_active_scheme(output: &str) -> Result<SchemeId, PowerError> {
    output
        .split_whitespace()
        .find(|part| looks_like_guid(part))
        .map(|guid| SchemeId(guid.trim_matches(|c| c == '(' || c == ')').to_string()))
        .ok_or_else(|| PowerError::Message("could not parse active power scheme".to_string()))
}

pub fn parse_lid_actions(output: &str) -> Result<LidActions, PowerError> {
    let mut ac = None;
    let mut dc = None;

    for line in output.lines() {
        let line = line.trim();
        if line.starts_with("Current AC Power Setting Index:") {
            ac = parse_powercfg_u32(line);
        } else if line.starts_with("Current DC Power Setting Index:") {
            dc = parse_powercfg_u32(line);
        }
    }

    match (ac, dc) {
        (Some(ac), Some(dc)) => Ok(LidActions { ac, dc }),
        _ => Err(PowerError::Message(
            "could not parse lid action values from powercfg".to_string(),
        )),
    }
}

fn parse_powercfg_u32(line: &str) -> Option<u32> {
    let raw = line.split(':').nth(1)?.trim();
    if let Some(hex) = raw.strip_prefix("0x") {
        u32::from_str_radix(hex, 16).ok()
    } else {
        raw.parse().ok()
    }
}

fn looks_like_guid(value: &str) -> bool {
    let trimmed = value.trim_matches(|c| c == '(' || c == ')');
    trimmed.len() == 36 && trimmed.chars().filter(|c| *c == '-').count() == 4
}

pub fn recommended_lid_fix(actions: LidActions) -> Option<String> {
    match (actions.ac == LidActions::DO_NOTHING, actions.dc == LidActions::DO_NOTHING) {
        (true, true) => None,
        (false, false) => Some(
            "Closing the lid can still put this laptop to sleep. Turning Agent Safe Mode on will change that while it is running."
                .to_string(),
        ),
        (false, true) => Some(
            "When plugged in, closing the lid can still put this laptop to sleep. Agent Safe Mode will prevent that while it is on."
                .to_string(),
        ),
        (true, false) => Some(
            "On battery, closing the lid can still put this laptop to sleep. Agent Safe Mode will prevent that while it is on."
                .to_string(),
        ),
    }
}

#[cfg(windows)]
#[derive(Debug)]
pub struct PlatformSleepInhibition {
    active: bool,
}

#[cfg(windows)]
impl PlatformSleepInhibition {
    pub fn activate() -> Result<Self, PowerError> {
        use windows::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
        };

        unsafe {
            let result = SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
            if result.0 == 0 {
                return Err(PowerError::Message(
                    "SetThreadExecutionState failed while enabling sleep inhibition".to_string(),
                ));
            }
        }

        Ok(Self { active: true })
    }
}

#[cfg(windows)]
impl SleepInhibition for PlatformSleepInhibition {
    fn release(&mut self) -> Result<(), PowerError> {
        if !self.active {
            return Ok(());
        }

        use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS};
        unsafe {
            let result = SetThreadExecutionState(ES_CONTINUOUS);
            if result.0 == 0 {
                return Err(PowerError::Message(
                    "SetThreadExecutionState failed while disabling sleep inhibition".to_string(),
                ));
            }
        }
        self.active = false;
        Ok(())
    }
}

#[cfg(not(windows))]
#[derive(Debug)]
pub struct PlatformSleepInhibition;

#[cfg(not(windows))]
impl PlatformSleepInhibition {
    pub fn activate() -> Result<Self, PowerError> {
        Err(PowerError::Message(
            "agent-awake v0.1 supports sleep inhibition on Windows only".to_string(),
        ))
    }
}

#[cfg(not(windows))]
impl SleepInhibition for PlatformSleepInhibition {
    fn release(&mut self) -> Result<(), PowerError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_active_scheme_guid() {
        let output = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)";
        assert_eq!(
            parse_active_scheme(output).unwrap(),
            SchemeId("381b4222-f694-41f0-9685-ff5bb260df2e".to_string())
        );
    }

    #[test]
    fn parses_lid_actions_from_powercfg_query() {
        let output = r#"
Current AC Power Setting Index: 0x00000001
Current DC Power Setting Index: 0x00000002
"#;

        assert_eq!(
            parse_lid_actions(output).unwrap(),
            LidActions { ac: 1, dc: 2 }
        );
    }

    #[test]
    fn parses_hidden_msi_lid_actions_from_powercfg_qh_output() {
        let output = r#"
Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)
  GUID Alias: SCHEME_BALANCED
  Subgroup GUID: 4f971e89-eebd-4455-a8de-9e59040e7347  (Power buttons and lid)
    GUID Alias: SUB_BUTTONS
    Power Setting GUID: 5ca83367-6e45-459f-a27b-476b1d01c936  (Lid close action)
      GUID Alias: LIDACTION
      Possible Setting Index: 000
      Possible Setting Friendly Name: Do nothing
      Possible Setting Index: 001
      Possible Setting Friendly Name: Sleep
      Possible Setting Index: 002
      Possible Setting Friendly Name: Hibernate
      Possible Setting Index: 003
      Possible Setting Friendly Name: Shut down
    Current AC Power Setting Index: 0x00000000
    Current DC Power Setting Index: 0x00000001
"#;

        assert_eq!(
            parse_lid_actions(output).unwrap(),
            LidActions { ac: 0, dc: 1 }
        );
    }

    #[test]
    fn recommends_fix_when_dc_lid_action_would_sleep() {
        assert_eq!(
            recommended_lid_fix(LidActions { ac: 0, dc: 1 }),
            Some(
                "On battery, closing the lid can still put this laptop to sleep. Agent Safe Mode will prevent that while it is on."
                    .to_string()
            )
        );
    }
}
