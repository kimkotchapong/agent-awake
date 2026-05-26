use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemeId(pub String);

impl fmt::Display for SchemeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LidActions {
    pub ac: u32,
    pub dc: u32,
}

impl LidActions {
    pub const DO_NOTHING: u32 = 0;

    pub fn do_nothing() -> Self {
        Self {
            ac: Self::DO_NOTHING,
            dc: Self::DO_NOTHING,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemeSnapshot {
    pub scheme_guid: SchemeId,
    pub lid_actions: LidActions,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSnapshot {
    pub active: bool,
    pub started_at: DateTime<Utc>,
    pub touched_schemes: Vec<SchemeSnapshot>,
}

impl SessionSnapshot {
    pub fn new(started_at: DateTime<Utc>) -> Self {
        Self {
            active: true,
            started_at,
            touched_schemes: Vec::new(),
        }
    }

    pub fn snapshot_for(&self, scheme: &SchemeId) -> Option<&SchemeSnapshot> {
        self.touched_schemes
            .iter()
            .find(|snapshot| snapshot.scheme_guid == *scheme)
    }

    pub fn push_if_missing(&mut self, snapshot: SchemeSnapshot) {
        if self.snapshot_for(&snapshot.scheme_guid).is_none() {
            self.touched_schemes.push(snapshot);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SafeModeStatus {
    Off,
    On {
        started_at: DateTime<Utc>,
        touched_scheme_count: usize,
    },
    RestoreNeeded {
        started_at: DateTime<Utc>,
        touched_scheme_count: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorReport {
    pub os: String,
    pub platform: String,
    pub active_scheme: Option<SchemeId>,
    pub lid_actions: Option<LidActions>,
    pub system_sleep_supported: bool,
    pub lid_action_supported: bool,
    pub lid_action_hidden: bool,
    pub restore_supported: bool,
    pub sleep_inhibition_active: bool,
    pub restore_state_exists: bool,
    pub recommended_fix: Option<String>,
    pub platform_notes: Vec<String>,
    pub warnings: Vec<String>,
}
