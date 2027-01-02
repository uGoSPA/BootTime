use std::sync::Mutex;

use chrono::{DateTime, Utc};

use crate::error::CoreError;
use crate::model::{
    AclState, AclStatus, BootEventRead, BootNotificationPayload, BootRecord, ControlCapability,
    CurrentBootInfo, ShellCoreSnapshot, SlowdownItem, StartupInventory, StartupRegistrationState,
    StartupState, ToggleOutcome,
};
use crate::update::{is_allowed_external_url, ReleaseInfo, UpdateApplyOutcome, UpdateApplyRequest};

/// Host seam for reading boot timing events, current session info, slowdowns, and Shell-Core logs.
pub trait BootTelemetryHost {
    fn read_boot_events(&self, max_events: usize) -> BootEventRead<BootRecord>;
    fn current_boot_info(&self) -> Result<CurrentBootInfo, CoreError>;
    fn read_slowdown_events(&self, since_utc: DateTime<Utc>) -> BootEventRead<SlowdownItem>;
    fn read_shell_core_snapshot(&self, since_utc: DateTime<Utc>) -> ShellCoreSnapshot;
}

/// Host seam for scanning and toggling startup items across OS sources.
pub trait StartupInventoryHost {
    fn scan_startup_sources(&self, include_advanced: bool) -> Result<StartupInventory, CoreError>;
    fn set_startup_item_enabled(
        &self,
        item_id: &str,
        enabled: bool,
    ) -> Result<ToggleOutcome, CoreError>;
}

/// Host seam for checking, granting (with backup), and restoring read-only event-log ACLs.
pub trait AclManager {
    fn check_acl_status(&self) -> Result<AclStatus, CoreError>;
    fn grant_read_only_acl(&self) -> Result<AclStatus, CoreError>;
    fn restore_acl_from_backup(&self) -> Result<AclStatus, CoreError>;
}

/// Host seam for managing BootTime's own Windows startup registration, identity/icon metadata,
/// post-boot Toast notifications, and Settings deep links.
pub trait AppIntegrationHost {
    fn query_startup_registration(&self) -> (StartupRegistrationState, Option<String>);
    fn set_startup_registration(
        &self,
        exe_path: &str,
        enabled: bool,
    ) -> Result<(StartupRegistrationState, Option<String>), CoreError>;
    fn query_hibernate_resume_task(&self) -> (StartupRegistrationState, Option<String>);
    fn set_hibernate_resume_task(
        &self,
        exe_path: &str,
        enabled: bool,
    ) -> Result<(StartupRegistrationState, Option<String>), CoreError>;
    fn ensure_windows_identity(&self, exe_path: &str, icon_png_path: &str)
        -> Result<(), CoreError>;
    fn unregister_windows_integration(&self) -> Result<(), CoreError>;
    fn query_notification_integration(&self) -> (bool, Option<bool>);
    fn send_boot_notification(&self, payload: &BootNotificationPayload) -> Result<(), CoreError>;
    fn open_windows_settings(&self, uri: &str) -> Result<(), CoreError>;
    fn query_system_appearance(&self) -> crate::model::SystemAppearance;
    fn prime_windows_notification_handler(&self) -> Result<(), CoreError>;
    fn is_process_elevated(&self) -> bool;
    fn relaunch_as_admin(&self, exe_path: &str, args: &[String]) -> Result<(), CoreError>;
    fn reveal_file_in_explorer(&self, path: &std::path::Path) -> Result<(), CoreError>;
    fn pick_history_import_file(
        &self,
        owner_hwnd: Option<isize>,
        title: &str,
        filter_label: &str,
    ) -> Result<Option<std::path::PathBuf>, CoreError> {
        let _ = (owner_hwnd, title, filter_label);
        Ok(None)
    }
}

/// Host seam for fetching GitHub Releases metadata, applying verified updates, and opening
/// allowlisted external URLs.
pub trait UpdateHost {
    fn fetch_release(&self, tag: Option<&str>) -> Result<ReleaseInfo, CoreError>;
    fn fetch_release_with_options(
        &self,
        tag: Option<&str>,
        include_prereleases: bool,
    ) -> Result<ReleaseInfo, CoreError> {
        let _ = include_prereleases;
        self.fetch_release(tag)
    }
    fn apply_update(&self, request: &UpdateApplyRequest) -> Result<UpdateApplyOutcome, CoreError>;
    fn apply_update_with_progress(
        &self,
        request: &UpdateApplyRequest,
        on_progress: &mut dyn FnMut(crate::update::UpdateProgress),
    ) -> Result<UpdateApplyOutcome, CoreError> {
        let _ = on_progress;
        self.apply_update(request)
    }
    fn open_external_url(&self, url: &str) -> Result<(), CoreError>;
}

#[derive(Debug)]
struct InMemoryState {
    boot_events: BootEventRead<BootRecord>,
    current_boot: Option<CurrentBootInfo>,
    slowdowns: BootEventRead<SlowdownItem>,
    shell_core: ShellCoreSnapshot,
    inventory: Option<StartupInventory>,
    acl_status: AclStatus,
    toggle_calls: Vec<(String, bool)>,
    startup_registration: StartupRegistrationState,
    startup_command: Option<String>,
    hibernate_task_registration: StartupRegistrationState,
    hibernate_task_command: Option<String>,
    windows_identity_registered: bool,
    windows_notifications_enabled: Option<bool>,
    sent_notifications: Vec<BootNotificationPayload>,
    opened_settings_uris: Vec<String>,
    unregistered: bool,
    latest_release: Option<ReleaseInfo>,
    prerelease_release: Option<ReleaseInfo>,
    apply_update_error: Option<String>,
    fetched_tags: Vec<Option<String>>,
    fetched_include_prereleases: Vec<bool>,
    applied_updates: Vec<UpdateApplyRequest>,
    opened_external_urls: Vec<String>,
    system_appearance: crate::model::SystemAppearance,
    is_elevated: bool,
    relaunch_admin_error: Option<String>,
    relaunch_admin_calls: Vec<(String, Vec<String>)>,
    revealed_files: Vec<String>,
    picked_import_file: Option<std::path::PathBuf>,
    wpn_prime_count: usize,
}

/// Deterministic in-memory implementation of all host seam traits for offline tests.
#[derive(Debug)]
pub struct InMemoryHost {
    state: Mutex<InMemoryState>,
}

impl Default for InMemoryHost {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryHost {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(InMemoryState {
                boot_events: BootEventRead::empty(),
                current_boot: None,
                slowdowns: BootEventRead::empty(),
                shell_core: ShellCoreSnapshot::ok(None, Vec::new(), Vec::new()),
                inventory: None,
                acl_status: AclStatus {
                    state: AclState::NotGranted,
                    backup_exists: false,
                    message: None,
                },
                toggle_calls: Vec::new(),
                startup_registration: StartupRegistrationState::NotRegistered,
                startup_command: None,
                hibernate_task_registration: StartupRegistrationState::NotRegistered,
                hibernate_task_command: None,
                windows_identity_registered: false,
                windows_notifications_enabled: None,
                sent_notifications: Vec::new(),
                opened_settings_uris: Vec::new(),
                unregistered: false,
                latest_release: None,
                prerelease_release: None,
                apply_update_error: None,
                fetched_tags: Vec::new(),
                fetched_include_prereleases: Vec::new(),
                applied_updates: Vec::new(),
                opened_external_urls: Vec::new(),
                system_appearance: crate::model::SystemAppearance::default(),
                is_elevated: false,
                relaunch_admin_error: None,
                relaunch_admin_calls: Vec::new(),
                revealed_files: Vec::new(),
                picked_import_file: None,
                wpn_prime_count: 0,
            }),
        }
    }

    pub fn with_boot_events(self, read: BootEventRead<BootRecord>) -> Self {
        self.state.lock().expect("lock poisoned").boot_events = read;
        self
    }

    pub fn with_current_boot(self, info: CurrentBootInfo) -> Self {
        self.state.lock().expect("lock poisoned").current_boot = Some(info);
        self
    }

    pub fn with_slowdowns(self, read: BootEventRead<SlowdownItem>) -> Self {
        self.state.lock().expect("lock poisoned").slowdowns = read;
        self
    }

    pub fn with_shell_core(self, snapshot: ShellCoreSnapshot) -> Self {
        self.state.lock().expect("lock poisoned").shell_core = snapshot;
        self
    }

    pub fn with_inventory(self, inventory: StartupInventory) -> Self {
        self.state.lock().expect("lock poisoned").inventory = Some(inventory);
        self
    }

    pub fn with_acl_status(self, status: AclStatus) -> Self {
        self.state.lock().expect("lock poisoned").acl_status = status;
        self
    }

    pub fn with_startup_registration(
        self,
        reg: StartupRegistrationState,
        command: Option<String>,
    ) -> Self {
        {
            let mut state = self.state.lock().expect("lock poisoned");
            state.startup_registration = reg;
            state.startup_command = command;
        }
        self
    }

    pub fn with_hibernate_resume_task(
        self,
        reg: StartupRegistrationState,
        command: Option<String>,
    ) -> Self {
        {
            let mut state = self.state.lock().expect("lock poisoned");
            state.hibernate_task_registration = reg;
            state.hibernate_task_command = command;
        }
        self
    }

    pub fn with_windows_identity(
        self,
        registered: bool,
        notifications_enabled: Option<bool>,
    ) -> Self {
        {
            let mut state = self.state.lock().expect("lock poisoned");
            state.windows_identity_registered = registered;
            state.windows_notifications_enabled = notifications_enabled;
        }
        self
    }

    pub fn toggle_calls(&self) -> Vec<(String, bool)> {
        self.state
            .lock()
            .expect("lock poisoned")
            .toggle_calls
            .clone()
    }

    pub fn sent_notifications(&self) -> Vec<BootNotificationPayload> {
        self.state
            .lock()
            .expect("lock poisoned")
            .sent_notifications
            .clone()
    }

    pub fn opened_settings_uris(&self) -> Vec<String> {
        self.state
            .lock()
            .expect("lock poisoned")
            .opened_settings_uris
            .clone()
    }

    pub fn revealed_files(&self) -> Vec<String> {
        self.state
            .lock()
            .expect("lock poisoned")
            .revealed_files
            .clone()
    }

    pub fn with_picked_import_file(self, path: Option<std::path::PathBuf>) -> Self {
        self.state.lock().expect("lock poisoned").picked_import_file = path;
        self
    }

    pub fn was_unregistered(&self) -> bool {
        self.state.lock().expect("lock poisoned").unregistered
    }

    pub fn with_latest_release(self, release: ReleaseInfo) -> Self {
        self.state.lock().expect("lock poisoned").latest_release = Some(release);
        self
    }

    pub fn with_prerelease_release(self, release: ReleaseInfo) -> Self {
        self.state.lock().expect("lock poisoned").prerelease_release = Some(release);
        self
    }

    pub fn with_apply_update_error(self, message: impl Into<String>) -> Self {
        self.state.lock().expect("lock poisoned").apply_update_error = Some(message.into());
        self
    }

    pub fn fetched_tags(&self) -> Vec<Option<String>> {
        self.state
            .lock()
            .expect("lock poisoned")
            .fetched_tags
            .clone()
    }

    pub fn fetched_include_prereleases(&self) -> Vec<bool> {
        self.state
            .lock()
            .expect("lock poisoned")
            .fetched_include_prereleases
            .clone()
    }

    pub fn applied_updates(&self) -> Vec<UpdateApplyRequest> {
        self.state
            .lock()
            .expect("lock poisoned")
            .applied_updates
            .clone()
    }

    pub fn opened_external_urls(&self) -> Vec<String> {
        self.state
            .lock()
            .expect("lock poisoned")
            .opened_external_urls
            .clone()
    }

    pub fn with_system_appearance(self, appearance: crate::model::SystemAppearance) -> Self {
        self.state.lock().expect("lock poisoned").system_appearance = appearance;
        self
    }

    pub fn with_elevated(self, elevated: bool) -> Self {
        self.state.lock().expect("lock poisoned").is_elevated = elevated;
        self
    }

    pub fn with_relaunch_admin_error(self, message: impl Into<String>) -> Self {
        self.state
            .lock()
            .expect("lock poisoned")
            .relaunch_admin_error = Some(message.into());
        self
    }

    pub fn relaunch_admin_calls(&self) -> Vec<(String, Vec<String>)> {
        self.state
            .lock()
            .expect("lock poisoned")
            .relaunch_admin_calls
            .clone()
    }

    pub fn wpn_prime_count(&self) -> usize {
        self.state.lock().expect("lock poisoned").wpn_prime_count
    }
}

impl BootTelemetryHost for InMemoryHost {
    fn read_boot_events(&self, max_events: usize) -> BootEventRead<BootRecord> {
        let state = self.state.lock().expect("lock poisoned");
        let mut read = state.boot_events.clone();
        if read.items.len() > max_events {
            read.items.truncate(max_events);
        }
        read
    }

    fn current_boot_info(&self) -> Result<CurrentBootInfo, CoreError> {
        self.state
            .lock()
            .expect("lock poisoned")
            .current_boot
            .clone()
            .ok_or_else(|| CoreError::NotFound("current boot info not configured".to_string()))
    }

    fn read_slowdown_events(&self, since_utc: DateTime<Utc>) -> BootEventRead<SlowdownItem> {
        let state = self.state.lock().expect("lock poisoned");
        let mut read = state.slowdowns.clone();
        read.items.retain(|item| {
            DateTime::parse_from_rfc3339(&item.boot_start_raw)
                .map(|dt| dt.with_timezone(&Utc) >= since_utc)
                .unwrap_or(true)
        });
        if read.status == crate::model::ReadStatus::Ok && read.items.is_empty() {
            read.status = crate::model::ReadStatus::Empty;
        }
        read
    }

    fn read_shell_core_snapshot(&self, since_utc: DateTime<Utc>) -> ShellCoreSnapshot {
        let state = self.state.lock().expect("lock poisoned");
        let mut snapshot = state.shell_core.clone();
        snapshot.anchors.retain(|a| a.time_utc >= since_utc);
        snapshot.run_events.retain(|e| e.time_utc >= since_utc);
        snapshot
    }
}

impl StartupInventoryHost for InMemoryHost {
    fn scan_startup_sources(&self, include_advanced: bool) -> Result<StartupInventory, CoreError> {
        let state = self.state.lock().expect("lock poisoned");
        let Some(mut inventory) = state.inventory.clone() else {
            return Err(CoreError::NotFound(
                "startup inventory not configured".to_string(),
            ));
        };
        inventory.include_advanced = include_advanced;
        if !include_advanced {
            inventory
                .sources
                .retain(|s| s.tier == crate::model::StartupTier::Default);
            inventory
                .items
                .retain(|i| i.tier == crate::model::StartupTier::Default);
        }
        Ok(inventory)
    }

    fn set_startup_item_enabled(
        &self,
        item_id: &str,
        enabled: bool,
    ) -> Result<ToggleOutcome, CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        state.toggle_calls.push((item_id.to_string(), enabled));

        let inventory = state
            .inventory
            .as_mut()
            .ok_or_else(|| CoreError::NotFound("startup inventory not configured".to_string()))?;

        let item = inventory
            .items
            .iter_mut()
            .find(|i| i.id == item_id)
            .ok_or_else(|| CoreError::NotFound(format!("startup item `{item_id}`")))?;

        match item.control_capability {
            ControlCapability::Toggleable | ControlCapability::ElevationRequired => {}
            ControlCapability::ReadOnly
            | ControlCapability::SystemProtected
            | ControlCapability::PolicyManaged => {
                return Err(CoreError::AccessDenied(format!(
                    "startup item `{item_id}` is not toggleable ({:?})",
                    item.control_capability
                )));
            }
        }

        let previous_state = item.state;
        let new_state = if enabled {
            StartupState::Enabled
        } else {
            StartupState::Disabled
        };
        item.state = new_state;

        for source in &mut inventory.sources {
            if let Some(src_item) = source.items.iter_mut().find(|i| i.id == item_id) {
                src_item.state = new_state;
            }
        }

        Ok(ToggleOutcome {
            previous_state,
            new_state,
            verified: true,
            message: None,
        })
    }
}

impl AclManager for InMemoryHost {
    fn check_acl_status(&self) -> Result<AclStatus, CoreError> {
        Ok(self.state.lock().expect("lock poisoned").acl_status.clone())
    }

    fn grant_read_only_acl(&self) -> Result<AclStatus, CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        state.acl_status = AclStatus {
            state: AclState::Granted,
            backup_exists: true,
            message: Some("read-only ACL granted in memory".to_string()),
        };
        Ok(state.acl_status.clone())
    }

    fn restore_acl_from_backup(&self) -> Result<AclStatus, CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        if !state.acl_status.backup_exists && state.acl_status.state != AclState::Granted {
            return Err(CoreError::NotFound("no ACL backup exists".to_string()));
        }
        state.acl_status = AclStatus {
            state: AclState::NotGranted,
            backup_exists: false,
            message: Some("ACL restored from in-memory backup".to_string()),
        };
        Ok(state.acl_status.clone())
    }
}

impl AppIntegrationHost for InMemoryHost {
    fn query_startup_registration(&self) -> (StartupRegistrationState, Option<String>) {
        let state = self.state.lock().expect("lock poisoned");
        (state.startup_registration, state.startup_command.clone())
    }

    fn set_startup_registration(
        &self,
        exe_path: &str,
        enabled: bool,
    ) -> Result<(StartupRegistrationState, Option<String>), CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        let cmd = format!("\"{exe_path}\" --post-boot");
        let reg = if enabled {
            StartupRegistrationState::Enabled
        } else {
            StartupRegistrationState::Disabled
        };
        state.startup_registration = reg;
        state.startup_command = Some(cmd.clone());
        Ok((reg, Some(cmd)))
    }

    fn query_hibernate_resume_task(&self) -> (StartupRegistrationState, Option<String>) {
        let state = self.state.lock().expect("lock poisoned");
        (
            state.hibernate_task_registration,
            state.hibernate_task_command.clone(),
        )
    }

    fn set_hibernate_resume_task(
        &self,
        exe_path: &str,
        enabled: bool,
    ) -> Result<(StartupRegistrationState, Option<String>), CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        if enabled {
            let cmd = format!("\"{exe_path}\" --post-resume");
            state.hibernate_task_registration = StartupRegistrationState::Enabled;
            state.hibernate_task_command = Some(cmd.clone());
            Ok((StartupRegistrationState::Enabled, Some(cmd)))
        } else {
            state.hibernate_task_registration = StartupRegistrationState::NotRegistered;
            state.hibernate_task_command = None;
            Ok((StartupRegistrationState::NotRegistered, None))
        }
    }

    fn ensure_windows_identity(
        &self,
        _exe_path: &str,
        _icon_png_path: &str,
    ) -> Result<(), CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        state.windows_identity_registered = true;
        if state.windows_notifications_enabled.is_none() {
            state.windows_notifications_enabled = Some(true);
        }
        Ok(())
    }

    fn unregister_windows_integration(&self) -> Result<(), CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        state.startup_registration = StartupRegistrationState::NotRegistered;
        state.startup_command = None;
        state.hibernate_task_registration = StartupRegistrationState::NotRegistered;
        state.hibernate_task_command = None;
        state.windows_identity_registered = false;
        state.unregistered = true;
        Ok(())
    }

    fn query_notification_integration(&self) -> (bool, Option<bool>) {
        let state = self.state.lock().expect("lock poisoned");
        (
            state.windows_identity_registered,
            state.windows_notifications_enabled,
        )
    }

    fn send_boot_notification(&self, payload: &BootNotificationPayload) -> Result<(), CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        state.sent_notifications.push(payload.clone());
        Ok(())
    }

    fn open_windows_settings(&self, uri: &str) -> Result<(), CoreError> {
        if !uri.starts_with("ms-settings:") {
            return Err(CoreError::InvalidField {
                field: "uri".to_string(),
                value: uri.to_string(),
            });
        }
        let mut state = self.state.lock().expect("lock poisoned");
        state.opened_settings_uris.push(uri.to_string());
        Ok(())
    }

    fn query_system_appearance(&self) -> crate::model::SystemAppearance {
        self.state
            .lock()
            .expect("lock poisoned")
            .system_appearance
            .clone()
    }

    fn prime_windows_notification_handler(&self) -> Result<(), CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        state.wpn_prime_count += 1;
        Ok(())
    }

    fn is_process_elevated(&self) -> bool {
        self.state.lock().expect("lock poisoned").is_elevated
    }

    fn relaunch_as_admin(&self, exe_path: &str, args: &[String]) -> Result<(), CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        state
            .relaunch_admin_calls
            .push((exe_path.to_string(), args.to_vec()));
        if let Some(err) = &state.relaunch_admin_error {
            return Err(CoreError::Host(err.clone()));
        }
        Ok(())
    }

    fn reveal_file_in_explorer(&self, path: &std::path::Path) -> Result<(), CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        state
            .revealed_files
            .push(path.to_string_lossy().into_owned());
        Ok(())
    }

    fn pick_history_import_file(
        &self,
        _owner_hwnd: Option<isize>,
        _title: &str,
        _filter_label: &str,
    ) -> Result<Option<std::path::PathBuf>, CoreError> {
        Ok(self
            .state
            .lock()
            .expect("lock poisoned")
            .picked_import_file
            .clone())
    }
}

impl UpdateHost for InMemoryHost {
    fn fetch_release(&self, tag: Option<&str>) -> Result<ReleaseInfo, CoreError> {
        self.fetch_release_with_options(tag, false)
    }

    fn fetch_release_with_options(
        &self,
        tag: Option<&str>,
        include_prereleases: bool,
    ) -> Result<ReleaseInfo, CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        state.fetched_tags.push(tag.map(str::to_string));
        state.fetched_include_prereleases.push(include_prereleases);
        let selected = if include_prereleases && tag.is_none() {
            match (
                state.latest_release.as_ref(),
                state.prerelease_release.as_ref(),
            ) {
                (Some(stable), Some(pre)) => {
                    if crate::update::is_newer_version(&stable.version, &pre.version) {
                        Some(pre.clone())
                    } else {
                        Some(stable.clone())
                    }
                }
                (Some(stable), None) => Some(stable.clone()),
                (None, Some(pre)) => Some(pre.clone()),
                (None, None) => None,
            }
        } else {
            state.latest_release.clone()
        };
        selected.ok_or_else(|| CoreError::NotFound("latest release not configured".to_string()))
    }

    fn apply_update(&self, request: &UpdateApplyRequest) -> Result<UpdateApplyOutcome, CoreError> {
        let mut state = self.state.lock().expect("lock poisoned");
        state.applied_updates.push(request.clone());
        if let Some(err) = &state.apply_update_error {
            return Err(CoreError::Host(err.clone()));
        }
        Ok(UpdateApplyOutcome {
            applied_version: request.release.version.clone(),
            edition: request.edition,
            asset_name: request.asset_name.clone(),
            sha256: "0".repeat(64),
            requires_restart: true,
            message: format!(
                "Verified {} and scheduled update to v{}.",
                request.asset_name, request.release.version
            ),
        })
    }

    fn apply_update_with_progress(
        &self,
        request: &UpdateApplyRequest,
        on_progress: &mut dyn FnMut(crate::update::UpdateProgress),
    ) -> Result<UpdateApplyOutcome, CoreError> {
        use crate::update::{UpdateProgress, UpdateProgressStage};
        let total = request
            .release
            .assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(&request.asset_name))
            .map(|a| a.size)
            .filter(|&s| s > 0);
        let emit = |cb: &mut dyn FnMut(UpdateProgress),
                    stage: UpdateProgressStage,
                    percent: u8,
                    downloaded_bytes: u64| {
            cb(UpdateProgress {
                stage,
                percent: Some(percent),
                downloaded_bytes,
                total_bytes: total,
                asset_name: request.asset_name.clone(),
            });
        };
        emit(on_progress, UpdateProgressStage::Preparing, 5, 0);
        emit(
            on_progress,
            UpdateProgressStage::DownloadingChecksums,
            10,
            0,
        );
        emit(
            on_progress,
            UpdateProgressStage::DownloadingAsset,
            50,
            total.map(|t| t / 2).unwrap_or(0),
        );
        emit(
            on_progress,
            UpdateProgressStage::VerifyingChecksum,
            90,
            total.unwrap_or(0),
        );
        emit(
            on_progress,
            UpdateProgressStage::Launching,
            97,
            total.unwrap_or(0),
        );
        let outcome = self.apply_update(request)?;
        emit(
            on_progress,
            UpdateProgressStage::Completed,
            100,
            total.unwrap_or(0),
        );
        Ok(outcome)
    }

    fn open_external_url(&self, url: &str) -> Result<(), CoreError> {
        if !is_allowed_external_url(url) {
            return Err(CoreError::InvalidField {
                field: "url".to_string(),
                value: url.to_string(),
            });
        }
        let mut state = self.state.lock().expect("lock poisoned");
        state.opened_external_urls.push(url.to_string());
        Ok(())
    }
}
