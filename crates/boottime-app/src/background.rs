use std::path::Path;

use boottime_core::{
    build_boot_notification_payload, AppIntegrationHost, BackgroundSettings, BootPhaseBreakdown,
    BootRecord, BootType, ReadStatus, StartupRegistrationState,
};
use boottime_storage::{default_notification_icon_path, HistoryStore};
use chrono::{Duration, Utc};

use crate::error::AppError;
use crate::sync::{fetch_telemetry_bundle, persist_telemetry_bundle};
use crate::types::{AppPaths, PostRunConfig, PostRunMode};
use crate::{BootTimeApp, BootTimeHost};

/// Returns `true` only when an interactive GUI launch should re-execute itself via UAC `runas`.
///
/// Explicitly skips `--post-boot`, `--post-resume`, `--register-defaults`, `--unregister-app`, and
/// the loop-guard flag `--no-auto-elevate` so background check tasks stay non-elevated and are
/// never blocked by Windows.
pub fn should_auto_elevate(always_run_as_admin: bool, is_elevated: bool, args: &[String]) -> bool {
    always_run_as_admin
        && !is_elevated
        && !args.iter().any(|a| {
            matches!(
                a.as_str(),
                "--no-auto-elevate"
                    | "--post-boot"
                    | "--post-resume"
                    | "--register-defaults"
                    | "--unregister-app"
            )
        })
}

/// Resolves whether notifications should render in Chinese based on saved preference or locale.
pub fn prefer_zh_language(store: &HistoryStore) -> bool {
    if let Ok(Some(lang)) = store.get_preferred_language() {
        return lang.to_ascii_lowercase().starts_with("zh");
    }
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(key) {
            if val.to_ascii_lowercase().starts_with("zh") {
                return true;
            }
        }
    }
    false
}

pub(crate) fn ensure_icon_png(paths: &AppPaths) -> Result<String, AppError> {
    let path = paths
        .icon_png_path
        .clone()
        .unwrap_or_else(default_notification_icon_path);
    if let Some(bytes) = paths.embedded_icon_png {
        boottime_win::helpers::materialize_icon_png(&path, bytes).map_err(AppError::Internal)?;
    }
    Ok(path.to_string_lossy().into_owned())
}

pub(crate) fn build_background_settings_with_store(
    integration: &dyn AppIntegrationHost,
    store: &HistoryStore,
) -> Result<BackgroundSettings, AppError> {
    let (startup_registration, startup_command) = integration.query_startup_registration();
    let startup_task_enabled = startup_registration == StartupRegistrationState::Enabled;
    let post_boot_notify_enabled = store.get_post_boot_notify_enabled()?;
    let hibernate_notify_enabled = store.get_hibernate_notify_enabled()?;
    let (hibernate_task_registration, hibernate_task_command) =
        integration.query_hibernate_resume_task();
    let (windows_app_identity_registered, windows_notifications_enabled) =
        integration.query_notification_integration();
    let last_notified_boot_id = store.get_last_notified_boot_id()?;
    let last_post_boot_run_utc = store.get_last_post_boot_run_utc()?;
    let is_elevated = integration.is_process_elevated();
    let always_run_as_admin = store.get_always_run_as_admin()?;

    Ok(BackgroundSettings {
        startup_task_enabled,
        startup_registration,
        startup_command,
        post_boot_notify_enabled,
        effective_post_boot_notify: startup_task_enabled && post_boot_notify_enabled,
        hibernate_notify_enabled,
        hibernate_task_registration,
        hibernate_task_command,
        effective_hibernate_notify: startup_task_enabled
            && hibernate_notify_enabled
            && hibernate_task_registration == StartupRegistrationState::Enabled,
        windows_app_identity_registered,
        windows_notifications_enabled,
        last_notified_boot_id,
        last_post_boot_run_utc,
        is_elevated,
        always_run_as_admin,
    })
}

fn remove_dir_if_empty(dir: &Path) -> std::io::Result<()> {
    if dir.read_dir()?.next().is_none() {
        std::fs::remove_dir(dir)?;
    }
    Ok(())
}

impl<H: BootTimeHost> BootTimeApp<H> {
    /// Returns live Windows startup/notification registration state combined with persisted prefs.
    pub fn get_background_settings(&self) -> Result<BackgroundSettings, AppError> {
        let store = self.lock_store()?;
        build_background_settings_with_store(&self.host, &store)
    }

    /// Enables or disables BootTime's own post-boot startup check and keeps the optional
    /// Hibernate Resume scheduled task synchronized with the parent state without erasing the
    /// saved `hibernate_notify_enabled` preference.
    pub fn set_startup_task_enabled(&self, enabled: bool) -> Result<BackgroundSettings, AppError> {
        let exe_path = self.paths.gui_exe_path();
        if enabled {
            if let Ok(icon_path) = ensure_icon_png(&self.paths) {
                let _ = self.host.ensure_windows_identity(exe_path, &icon_path);
            }
        }
        self.host.set_startup_registration(exe_path, enabled)?;

        let hibernate_pref = {
            let store = self.lock_store()?;
            store.get_hibernate_notify_enabled()?
        };
        if enabled {
            if hibernate_pref {
                let _ = self.host.set_hibernate_resume_task(exe_path, true);
            }
        } else {
            let _ = self.host.set_hibernate_resume_task(exe_path, false);
        }

        let store = self.lock_store()?;
        build_background_settings_with_store(&self.host, &store)
    }

    /// Enables or disables post-boot briefing notifications.
    pub fn set_post_boot_notify_enabled(
        &self,
        enabled: bool,
    ) -> Result<BackgroundSettings, AppError> {
        let store = self.lock_store()?;
        store.set_post_boot_notify_enabled(enabled)?;
        build_background_settings_with_store(&self.host, &store)
    }

    /// Enables or disables optional Hibernate Resume notifications and syncs the per-user
    /// scheduled task while honoring the parent startup check dependency.
    pub fn set_hibernate_notify_enabled(
        &self,
        enabled: bool,
    ) -> Result<BackgroundSettings, AppError> {
        let exe_path = self.paths.gui_exe_path();
        {
            let store = self.lock_store()?;
            store.set_hibernate_notify_enabled(enabled)?;
        }
        if enabled {
            if let Ok(icon_path) = ensure_icon_png(&self.paths) {
                let _ = self.host.ensure_windows_identity(exe_path, &icon_path);
            }
            let parent_enabled =
                self.host.query_startup_registration().0 == StartupRegistrationState::Enabled;
            if parent_enabled {
                self.host.set_hibernate_resume_task(exe_path, true)?;
            }
        } else {
            self.host.set_hibernate_resume_task(exe_path, false)?;
        }
        let store = self.lock_store()?;
        build_background_settings_with_store(&self.host, &store)
    }

    /// Persists the preferred UI/notification language tag.
    pub fn set_preferred_language(&self, lang: &str) -> Result<(), AppError> {
        let trimmed = lang.trim();
        if trimmed.is_empty() {
            return Err(AppError::Usage(
                "preferred language tag must not be empty".to_string(),
            ));
        }
        let store = self.lock_store()?;
        store.set_preferred_language(trimmed)?;
        Ok(())
    }

    /// Sends a test boot briefing Toast notification.
    ///
    /// When `allow_sample_fallback` is `true` (GUI), falls back to a realistic sample Boot Record
    /// when local history is empty; when `false` (CLI), returns `AppError::NotFound`.
    pub fn send_test_boot_notification(
        &self,
        lang: Option<&str>,
        allow_sample_fallback: bool,
    ) -> Result<boottime_core::BootNotificationPayload, AppError> {
        if let Ok(icon_path) = ensure_icon_png(&self.paths) {
            let _ = self
                .host
                .ensure_windows_identity(self.paths.gui_exe_path(), &icon_path);
        }
        let _ = self.sync_telemetry(10);

        let (is_zh, boots, top_slowdown) = {
            let store = self.lock_store()?;
            let is_zh = lang
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_ascii_lowercase().starts_with("zh"))
                .unwrap_or_else(|| prefer_zh_language(&store));
            let boots = store.list_boots(10)?;
            let top = if let Some(latest) = boots.first() {
                store.get_slowdowns(&latest.boot_id)?.into_iter().next()
            } else {
                None
            };
            (is_zh, boots, top)
        };

        let payload = if let Some(latest) = boots.first() {
            let prev = boots
                .iter()
                .skip(1)
                .find(|b| b.boot_type == latest.boot_type);
            build_boot_notification_payload(latest, prev, top_slowdown.as_ref(), is_zh)
        } else if allow_sample_fallback {
            let now = Utc::now();
            let start = now - Duration::seconds(32);
            let sample_boot = BootRecord {
                boot_id: "sample-boot-preview".to_string(),
                boot_start_utc: start,
                recorded_at_utc: now,
                start_known: true,
                boot_start_raw: Some(start.to_rfc3339()),
                boot_type: BootType::Cold,
                is_degraded: false,
                degradation: None,
                firmware_ms: Some(4_800),
                phases: BootPhaseBreakdown {
                    firmware_ms: Some(4_800),
                    hiber_read_ms: None,
                    kernel_init_ms: Some(1_100),
                    driver_init_ms: Some(2_400),
                    devices_init_ms: Some(900),
                    prefetch_init_ms: Some(500),
                    smss_init_ms: Some(700),
                    winlogon_init_ms: Some(1_200),
                    explorer_init_ms: Some(2_100),
                    shell_startup_ms: Some(1_600),
                    main_path_ms: 11_800,
                    post_boot_ms: 7_400,
                    total_ms: 19_200,
                    user_logon_wait_ms: 0,
                },
                startup_apps_count: 6,
            };
            let prev_boot = BootRecord {
                boot_id: "sample-boot-prev".to_string(),
                phases: BootPhaseBreakdown {
                    total_ms: 21_600,
                    ..sample_boot.phases.clone()
                },
                ..sample_boot.clone()
            };
            build_boot_notification_payload(&sample_boot, Some(&prev_boot), None, is_zh)
        } else {
            return Err(AppError::NotFound("no boot records available".to_string()));
        };

        self.host.send_boot_notification(&payload)?;
        Ok(payload)
    }

    /// Re-applies Windows app identity, icon registration, and WPN notification handler priming.
    pub fn repair_windows_identity(&self) -> Result<BackgroundSettings, AppError> {
        let icon_path = ensure_icon_png(&self.paths)?;
        self.host
            .ensure_windows_identity(self.paths.gui_exe_path(), &icon_path)?;
        let primed = self.host.prime_windows_notification_handler().is_ok();
        let store = self.lock_store()?;
        if primed {
            let _ = store.set_wpn_handler_primed(true);
        }
        build_background_settings_with_store(&self.host, &store)
    }

    /// Sets whether interactive GUI launches automatically request UAC elevation.
    pub fn set_always_run_as_admin(&self, enabled: bool) -> Result<BackgroundSettings, AppError> {
        let store = self.lock_store()?;
        store.set_always_run_as_admin(enabled)?;
        build_background_settings_with_store(&self.host, &store)
    }

    /// Relaunches BootTime elevated via UAC, returning `Ok(false)` if already elevated.
    pub fn relaunch_as_admin(&self) -> Result<bool, AppError> {
        if self.host.is_process_elevated() {
            return Ok(false);
        }
        self.host
            .relaunch_as_admin(self.paths.gui_exe_path(), &[])?;
        Ok(true)
    }

    /// Opens an allowlisted `ms-settings:` Windows Settings URI.
    pub fn open_windows_settings(&self, uri: &str) -> Result<(), AppError> {
        if !boottime_win::helpers::is_allowed_windows_settings_uri(uri) {
            return Err(AppError::Usage(format!(
                "unsupported Windows Settings URI: {uri}"
            )));
        }
        self.host.open_windows_settings(uri)?;
        Ok(())
    }

    /// Returns Windows accent/appearance metadata.
    pub fn get_system_appearance(&self) -> boottime_core::SystemAppearance {
        self.host.query_system_appearance()
    }

    /// Registers Windows identity, notification handler, and default post-boot startup check
    /// without overwriting a user-disabled state on upgrade (`--register-defaults`).
    pub fn register_defaults(&self) -> Result<(), AppError> {
        let exe_path = self.paths.gui_exe_path();
        let icon_path = ensure_icon_png(&self.paths)?;
        let _ = self.host.ensure_windows_identity(exe_path, &icon_path);
        let _ = self.host.prime_windows_notification_handler();
        let (current_state, _) = self.host.query_startup_registration();
        if current_state == StartupRegistrationState::NotRegistered {
            self.host.set_startup_registration(exe_path, true)?;
        } else if current_state == StartupRegistrationState::Enabled {
            let _ = self.host.set_startup_registration(exe_path, true);
        }
        if self.host.query_hibernate_resume_task().0 == StartupRegistrationState::Enabled {
            let _ = self.host.set_hibernate_resume_task(exe_path, true);
        }
        Ok(())
    }

    /// Removes ONLY BootTime's own Windows integration entries and notification icon
    /// (`--unregister-app`). Never modifies third-party startup items.
    pub fn unregister_app(&self) -> Result<(), AppError> {
        self.host.unregister_windows_integration()?;
        let icon_path = self
            .paths
            .icon_png_path
            .clone()
            .unwrap_or_else(default_notification_icon_path);
        let _ = std::fs::remove_file(&icon_path);
        if let Some(parent) = icon_path.parent() {
            let _ = remove_dir_if_empty(parent);
        }
        Ok(())
    }

    /// Unified one-shot silent worker for `--post-boot` and `--post-resume`.
    ///
    /// Waits for the Current Boot to settle into a finalized Boot Record, archives telemetry into
    /// SQLite, deduplicates by `last_notified_boot_id`, and dispatches a single native Toast
    /// briefing if enabled. Returns `Ok(true)` when a notification was sent.
    pub fn run_post_run_worker(
        &self,
        mode: PostRunMode,
        config: PostRunConfig,
    ) -> Result<bool, AppError> {
        {
            let store = self.lock_store()?;
            let _ = store.set_last_post_boot_run_utc(Utc::now());
        }
        if let Ok(icon_path) = ensure_icon_png(&self.paths) {
            let _ = self
                .host
                .ensure_windows_identity(self.paths.gui_exe_path(), &icon_path);
        }

        if mode == PostRunMode::HibernateResume {
            let hibernate_enabled = {
                let store = self.lock_store()?;
                store.get_hibernate_notify_enabled()?
            };
            if !hibernate_enabled {
                return Ok(false);
            }
            if self.host.query_startup_registration().0 != StartupRegistrationState::Enabled {
                return Ok(false);
            }
        }

        if !config.initial_delay.is_zero() {
            std::thread::sleep(config.initial_delay);
        }

        let mut finalized_ready = false;
        for attempt in 0..config.max_attempts.max(1) {
            let probe = self.host.read_boot_events(5);
            if probe.status == ReadStatus::AccessDenied {
                return Ok(false);
            }

            let bundle = fetch_telemetry_bundle(&self.host, 10);
            let (pending, has_boot) = {
                let store = self.lock_store()?;
                let report = persist_telemetry_bundle(bundle, &store)?;
                (
                    report.current_boot_pending,
                    !store.list_boots(1)?.is_empty(),
                )
            };

            if !pending && has_boot {
                finalized_ready = true;
                break;
            }
            if attempt + 1 < config.max_attempts.max(1) && !config.poll_interval.is_zero() {
                std::thread::sleep(config.poll_interval);
            }
        }

        if !finalized_ready {
            return Ok(false);
        }

        let maybe_payload = {
            let store = self.lock_store()?;
            let boots = store.list_boots(10)?;
            let Some(latest) = boots.first() else {
                return Ok(false);
            };
            if store.get_last_notified_boot_id()?.as_deref() == Some(latest.boot_id.as_str()) {
                return Ok(false);
            }
            if mode == PostRunMode::Boot && !store.get_post_boot_notify_enabled()? {
                return Ok(false);
            }
            let prev_same_type = boots
                .iter()
                .skip(1)
                .find(|b| b.boot_type == latest.boot_type);
            let top_slowdown = store.get_slowdowns(&latest.boot_id)?.into_iter().next();
            let is_zh = prefer_zh_language(&store);
            Some((
                latest.boot_id.clone(),
                build_boot_notification_payload(
                    latest,
                    prev_same_type,
                    top_slowdown.as_ref(),
                    is_zh,
                ),
            ))
        };

        let Some((boot_id, payload)) = maybe_payload else {
            return Ok(false);
        };

        self.host.send_boot_notification(&payload)?;
        {
            let store = self.lock_store()?;
            store.set_last_notified_boot_id(&boot_id)?;
        }

        if !config.settle_duration.is_zero() {
            std::thread::sleep(config.settle_duration);
        }

        Ok(true)
    }
}
