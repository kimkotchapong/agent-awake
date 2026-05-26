use crate::{
    DoctorReport, LidActions, SafeModeStatus, SchemeId, SchemeSnapshot, SessionSnapshot,
    SessionStore, StoreError,
};
use chrono::Utc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PowerError {
    #[error("{0}")]
    Message(String),
}

pub trait SleepInhibition {
    fn release(&mut self) -> Result<(), PowerError>;
}

pub trait PowerBackend {
    type Inhibition: SleepInhibition;

    fn supports_lid_policy(&self) -> bool {
        true
    }
    fn current_scheme(&self) -> Result<SchemeId, PowerError>;
    fn lid_actions(&self, scheme: &SchemeId) -> Result<LidActions, PowerError>;
    fn set_lid_actions(&self, scheme: &SchemeId, actions: LidActions) -> Result<(), PowerError>;
    fn inhibit_system_sleep(&self) -> Result<Self::Inhibition, PowerError>;
    fn doctor(&self, restore_state_exists: bool) -> Result<DoctorReport, PowerError>;
}

#[derive(Debug, Error)]
pub enum AgentSafeModeError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Power(#[from] PowerError),
}

pub struct AgentSafeMode<B, S>
where
    B: PowerBackend,
    S: SessionStore,
{
    backend: B,
    store: S,
    inhibition: Option<B::Inhibition>,
}

impl<B, S> AgentSafeMode<B, S>
where
    B: PowerBackend,
    S: SessionStore,
{
    pub fn new(backend: B, store: S) -> Self {
        Self {
            backend,
            store,
            inhibition: None,
        }
    }

    pub fn enable(&mut self) -> Result<SafeModeStatus, AgentSafeModeError> {
        let mut snapshot = self
            .store
            .load()?
            .unwrap_or_else(|| SessionSnapshot::new(Utc::now()));

        self.apply_current_scheme(&mut snapshot)?;
        self.inhibition = Some(self.backend.inhibit_system_sleep()?);
        self.store.save(&snapshot)?;
        Ok(Self::status_from_snapshot(snapshot))
    }

    pub fn disable(&mut self) -> Result<SafeModeStatus, AgentSafeModeError> {
        if let Some(snapshot) = self.store.load()? {
            self.restore_snapshot(&snapshot)?;
        }

        self.release_inhibition()?;
        self.store.clear()?;
        Ok(SafeModeStatus::Off)
    }

    pub fn restore(&mut self) -> Result<SafeModeStatus, AgentSafeModeError> {
        self.disable()
    }

    pub fn reapply(&mut self) -> Result<SafeModeStatus, AgentSafeModeError> {
        let Some(mut snapshot) = self.store.load()? else {
            return Ok(SafeModeStatus::Off);
        };

        self.apply_current_scheme(&mut snapshot)?;
        self.store.save(&snapshot)?;
        Ok(Self::status_from_snapshot(snapshot))
    }

    pub fn status(&self) -> Result<SafeModeStatus, AgentSafeModeError> {
        Ok(match self.store.load()? {
            Some(snapshot) if snapshot.active => Self::status_from_snapshot(snapshot),
            Some(snapshot) => SafeModeStatus::RestoreNeeded {
                started_at: snapshot.started_at,
                touched_scheme_count: snapshot.touched_schemes.len(),
            },
            None => SafeModeStatus::Off,
        })
    }

    pub fn doctor(&self) -> Result<DoctorReport, AgentSafeModeError> {
        let restore_state_exists = self.store.load()?.is_some();
        self.backend
            .doctor(restore_state_exists)
            .map_err(AgentSafeModeError::Power)
    }

    fn apply_current_scheme(
        &self,
        snapshot: &mut SessionSnapshot,
    ) -> Result<(), AgentSafeModeError> {
        if !self.backend.supports_lid_policy() {
            return Ok(());
        }

        let scheme = self.backend.current_scheme()?;
        if snapshot.snapshot_for(&scheme).is_none() {
            let original_actions = self.backend.lid_actions(&scheme)?;
            snapshot.push_if_missing(SchemeSnapshot {
                scheme_guid: scheme.clone(),
                lid_actions: original_actions,
            });
        }

        self.backend
            .set_lid_actions(&scheme, LidActions::do_nothing())?;
        Ok(())
    }

    fn restore_snapshot(&self, snapshot: &SessionSnapshot) -> Result<(), AgentSafeModeError> {
        if !self.backend.supports_lid_policy() {
            return Ok(());
        }

        for scheme_snapshot in &snapshot.touched_schemes {
            self.backend
                .set_lid_actions(&scheme_snapshot.scheme_guid, scheme_snapshot.lid_actions)?;
        }

        Ok(())
    }

    fn release_inhibition(&mut self) -> Result<(), AgentSafeModeError> {
        if let Some(inhibition) = self.inhibition.as_mut() {
            inhibition.release()?;
        }

        self.inhibition = None;
        Ok(())
    }

    fn status_from_snapshot(snapshot: SessionSnapshot) -> SafeModeStatus {
        SafeModeStatus::On {
            started_at: snapshot.started_at,
            touched_scheme_count: snapshot.touched_schemes.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::HashMap, path::Path};

    #[derive(Default)]
    struct MemoryStore {
        snapshot: RefCell<Option<SessionSnapshot>>,
    }

    impl SessionStore for MemoryStore {
        fn load(&self) -> Result<Option<SessionSnapshot>, StoreError> {
            Ok(self.snapshot.borrow().clone())
        }

        fn save(&self, snapshot: &SessionSnapshot) -> Result<(), StoreError> {
            *self.snapshot.borrow_mut() = Some(snapshot.clone());
            Ok(())
        }

        fn clear(&self) -> Result<(), StoreError> {
            *self.snapshot.borrow_mut() = None;
            Ok(())
        }

        fn path(&self) -> &Path {
            Path::new("memory")
        }
    }

    struct NoopInhibition;

    impl SleepInhibition for NoopInhibition {
        fn release(&mut self) -> Result<(), PowerError> {
            Ok(())
        }
    }

    struct FakeBackend {
        current_scheme: RefCell<SchemeId>,
        lid_actions: RefCell<HashMap<String, LidActions>>,
    }

    impl FakeBackend {
        fn new() -> Self {
            let mut actions = HashMap::new();
            actions.insert("balanced".to_string(), LidActions { ac: 1, dc: 1 });
            actions.insert("battery".to_string(), LidActions { ac: 1, dc: 2 });

            Self {
                current_scheme: RefCell::new(SchemeId("balanced".to_string())),
                lid_actions: RefCell::new(actions),
            }
        }
    }

    impl PowerBackend for FakeBackend {
        type Inhibition = NoopInhibition;

        fn current_scheme(&self) -> Result<SchemeId, PowerError> {
            Ok(self.current_scheme.borrow().clone())
        }

        fn lid_actions(&self, scheme: &SchemeId) -> Result<LidActions, PowerError> {
            self.lid_actions
                .borrow()
                .get(&scheme.0)
                .copied()
                .ok_or_else(|| PowerError::Message("missing scheme".to_string()))
        }

        fn set_lid_actions(
            &self,
            scheme: &SchemeId,
            actions: LidActions,
        ) -> Result<(), PowerError> {
            self.lid_actions
                .borrow_mut()
                .insert(scheme.0.clone(), actions);
            Ok(())
        }

        fn inhibit_system_sleep(&self) -> Result<Self::Inhibition, PowerError> {
            Ok(NoopInhibition)
        }

        fn doctor(&self, restore_state_exists: bool) -> Result<DoctorReport, PowerError> {
            Ok(DoctorReport {
                os: "test".to_string(),
                platform: "test".to_string(),
                active_scheme: Some(self.current_scheme()?),
                lid_actions: Some(self.lid_actions(&self.current_scheme()?)?),
                system_sleep_supported: true,
                lid_action_supported: true,
                lid_action_hidden: false,
                restore_supported: true,
                sleep_inhibition_active: false,
                restore_state_exists,
                recommended_fix: None,
                platform_notes: Vec::new(),
                warnings: Vec::new(),
            })
        }
    }

    #[test]
    fn enable_snapshots_original_lid_actions_and_sets_do_nothing() {
        let backend = FakeBackend::new();
        let store = MemoryStore::default();
        let mut service = AgentSafeMode::new(backend, store);

        service.enable().unwrap();

        let status = service.status().unwrap();
        assert!(matches!(
            status,
            SafeModeStatus::On {
                touched_scheme_count: 1,
                ..
            }
        ));
        assert_eq!(
            service
                .backend
                .lid_actions(&SchemeId("balanced".into()))
                .unwrap(),
            LidActions::do_nothing()
        );
    }

    #[test]
    fn disable_restores_only_touched_schemes() {
        let backend = FakeBackend::new();
        let store = MemoryStore::default();
        let mut service = AgentSafeMode::new(backend, store);

        service.enable().unwrap();
        *service.backend.current_scheme.borrow_mut() = SchemeId("battery".to_string());
        service.reapply().unwrap();
        service.disable().unwrap();

        assert_eq!(
            service
                .backend
                .lid_actions(&SchemeId("balanced".into()))
                .unwrap(),
            LidActions { ac: 1, dc: 1 }
        );
        assert_eq!(
            service
                .backend
                .lid_actions(&SchemeId("battery".into()))
                .unwrap(),
            LidActions { ac: 1, dc: 2 }
        );
    }

    struct NoLidBackend;

    impl PowerBackend for NoLidBackend {
        type Inhibition = NoopInhibition;

        fn supports_lid_policy(&self) -> bool {
            false
        }

        fn current_scheme(&self) -> Result<SchemeId, PowerError> {
            Err(PowerError::Message("no lid policy".to_string()))
        }

        fn lid_actions(&self, _scheme: &SchemeId) -> Result<LidActions, PowerError> {
            Err(PowerError::Message("no lid policy".to_string()))
        }

        fn set_lid_actions(
            &self,
            _scheme: &SchemeId,
            _actions: LidActions,
        ) -> Result<(), PowerError> {
            Err(PowerError::Message("no lid policy".to_string()))
        }

        fn inhibit_system_sleep(&self) -> Result<Self::Inhibition, PowerError> {
            Ok(NoopInhibition)
        }

        fn doctor(&self, restore_state_exists: bool) -> Result<DoctorReport, PowerError> {
            Ok(DoctorReport {
                os: "test".to_string(),
                platform: "test".to_string(),
                active_scheme: None,
                lid_actions: None,
                system_sleep_supported: true,
                lid_action_supported: false,
                lid_action_hidden: false,
                restore_supported: false,
                sleep_inhibition_active: false,
                restore_state_exists,
                recommended_fix: Some("Sleep protection is available.".to_string()),
                platform_notes: Vec::new(),
                warnings: Vec::new(),
            })
        }
    }

    #[test]
    fn enable_works_for_platforms_without_lid_policy() {
        let backend = NoLidBackend;
        let store = MemoryStore::default();
        let mut service = AgentSafeMode::new(backend, store);

        let status = service.enable().unwrap();

        assert!(matches!(
            status,
            SafeModeStatus::On {
                touched_scheme_count: 0,
                ..
            }
        ));
    }
}
