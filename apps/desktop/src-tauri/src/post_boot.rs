//! Post-boot silent runner, default Windows registration, and clean self-unregistration.

use std::path::Path;
use std::time::Duration;

use boottime_core::{
    build_boot_notification_payload, AppIntegrationHost, BackgroundSettings, BootTelemetryHost,
    ReadStatus, StartupRegistrationState,
};
use boottime_storage::{default_notification_icon_path, HistoryStore};
use boottime_win::helpers::materialize_icon_png;
use chrono::Utc;

use crate::commands::sync_telemetry_into_store;
use crate::error::CommandError;

pub const EMBEDDED_ICON_PNG: &[u8] = include_bytes!("../icons/icon.png");

/// Materializes the transparent 256×256 PNG icon next to `history.db` (`icons/boottime.png`)
/// so Windows Settings and Toast notifications always load a crisp icon with no blank tile.
pub fn ensure_installed_icon_png() -> Result<String, CommandError> {
    let path = default_notification_icon_path();
    materialize_icon_png(&path, EMBEDDED_ICON_PNG).map_err(CommandError::Internal)?;
    Ok(path.to_string_lossy().into_owned())
}

/// Resolves the running `BootTime.exe` path for startup registration and protocol activation.
pub fn resolve_gui_exe_path() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "BootTime.exe".to_string())
}

/// Combines live Windows registration state with persisted user preferences.
pub fn build_background_settings(
    integration: &dyn AppIntegrationHost,
    store: &HistoryStore,
) -> Result<BackgroundSettings, CommandError> {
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

/// Registers Windows app identity (`AppUserModelId`, icon, `boottime://` scheme) and enables
/// BootTime's own post-boot startup check on fresh install without overwriting a user-disabled
/// state on upgrade.
pub fn run_register_defaults(
    integration: &dyn AppIntegrationHost,
    exe_path: &str,
    icon_png_path: &str,
) -> Result<(), CommandError> {
    let _ = integration.ensure_windows_identity(exe_path, icon_png_path);
    let _ = integration.prime_windows_notification_handler();
    let (current_state, _) = integration.query_startup_registration();
    if current_state == StartupRegistrationState::NotRegistered {
        integration.set_startup_registration(exe_path, true)?;
    } else if current_state == StartupRegistrationState::Enabled {
        // Refresh path in case install location changed while staying enabled.
        let _ = integration.set_startup_registration(exe_path, true);
    }
    // Optional Hibernate Resume scheduled task stays opt-in; only refresh its exe path if already enabled.
    if integration.query_hibernate_resume_task().0 == StartupRegistrationState::Enabled {
        let _ = integration.set_hibernate_resume_task(exe_path, true);
    }
    Ok(())
}

/// Removes ONLY BootTime's own Windows startup, identity, notification, and URI scheme entries.
/// Never modifies or re-enables third-party startup items that the user previously disabled.
pub fn run_unregister_app(integration: &dyn AppIntegrationHost) -> Result<(), CommandError> {
    integration.unregister_windows_integration()?;
    let icon_path = default_notification_icon_path();
    let _ = std::fs::remove_file(&icon_path);
    if let Some(parent) = icon_path.parent() {
        let _ = remove_dir_if_empty(parent);
    }
    Ok(())
}

fn remove_dir_if_empty(dir: &Path) -> std::io::Result<()> {
    if dir.read_dir()?.next().is_none() {
        std::fs::remove_dir(dir)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub struct PostBootConfig {
    pub initial_delay: Duration,
    pub poll_interval: Duration,
    pub max_attempts: usize,
    pub settle_duration: Duration,
}

impl Default for PostBootConfig {
    fn default() -> Self {
        Self {
            initial_delay: Duration::from_secs(15),
            poll_interval: Duration::from_secs(20),
            max_attempts: 9,
            settle_duration: Duration::from_secs(3),
        }
    }
}

impl PostBootConfig {
    /// Shorter polling profile for `--post-resume` because `Power-Troubleshooter` Event 1 has
    /// already been written to the `System` log by the time Task Scheduler fires the trigger.
    pub fn hibernate_resume() -> Self {
        Self {
            initial_delay: Duration::from_secs(2),
            poll_interval: Duration::from_secs(3),
            max_attempts: 5,
            settle_duration: Duration::from_secs(3),
        }
    }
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

/// Silent `--post-boot` worker: waits for Event 100 to finalize, syncs SQLite history, and
/// dispatches a single native Toast briefing if notifications are enabled and not yet sent for
/// this `boot_id`. Returns `Ok(true)` if a notification was sent.
pub fn run_post_boot_worker(
    telemetry: &dyn BootTelemetryHost,
    integration: &dyn AppIntegrationHost,
    store: &HistoryStore,
    exe_path: &str,
    icon_png_path: &str,
    config: PostBootConfig,
) -> Result<bool, CommandError> {
    let _ = store.set_last_post_boot_run_utc(Utc::now());
    let _ = integration.ensure_windows_identity(exe_path, icon_png_path);

    if !config.initial_delay.is_zero() {
        std::thread::sleep(config.initial_delay);
    }

    let mut finalized_ready = false;
    for attempt in 0..config.max_attempts.max(1) {
        let probe = telemetry.read_boot_events(5);
        if probe.status == ReadStatus::AccessDenied {
            return Ok(false);
        }

        let (_, pending) = sync_telemetry_into_store(telemetry, store, 10)?;
        if !pending && !store.list_boots(1)?.is_empty() {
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

    let boots = store.list_boots(10)?;
    let Some(latest) = boots.first() else {
        return Ok(false);
    };

    if store.get_last_notified_boot_id()?.as_deref() == Some(latest.boot_id.as_str()) {
        return Ok(false);
    }

    if !store.get_post_boot_notify_enabled()? {
        return Ok(false);
    }

    let prev_same_type = boots
        .iter()
        .skip(1)
        .find(|b| b.boot_type == latest.boot_type);
    let top_slowdown = store.get_slowdowns(&latest.boot_id)?.into_iter().next();
    let is_zh = prefer_zh_language(store);
    let payload =
        build_boot_notification_payload(latest, prev_same_type, top_slowdown.as_ref(), is_zh);

    integration.send_boot_notification(&payload)?;
    store.set_last_notified_boot_id(&latest.boot_id)?;

    if !config.settle_duration.is_zero() {
        std::thread::sleep(config.settle_duration);
    }

    Ok(true)
}

/// Silent `--post-resume` worker invoked by the optional Windows Scheduled Task when resuming from
/// hibernation. Respects both the parent startup-check state and `hibernate_notify_enabled`, syncs
/// telemetry, deduplicates by `last_notified_boot_id`, dispatches a single native Toast briefing,
/// and exits immediately.
pub fn run_post_resume_worker(
    telemetry: &dyn BootTelemetryHost,
    integration: &dyn AppIntegrationHost,
    store: &HistoryStore,
    exe_path: &str,
    icon_png_path: &str,
    config: PostBootConfig,
) -> Result<bool, CommandError> {
    let _ = store.set_last_post_boot_run_utc(Utc::now());
    let _ = integration.ensure_windows_identity(exe_path, icon_png_path);

    if !store.get_hibernate_notify_enabled()? {
        return Ok(false);
    }
    if integration.query_startup_registration().0 != StartupRegistrationState::Enabled {
        return Ok(false);
    }

    if !config.initial_delay.is_zero() {
        std::thread::sleep(config.initial_delay);
    }

    let mut finalized_ready = false;
    for attempt in 0..config.max_attempts.max(1) {
        let probe = telemetry.read_boot_events(5);
        if probe.status == ReadStatus::AccessDenied {
            return Ok(false);
        }

        let (_, pending) = sync_telemetry_into_store(telemetry, store, 10)?;
        if !pending && !store.list_boots(1)?.is_empty() {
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

    let boots = store.list_boots(10)?;
    let Some(latest) = boots.first() else {
        return Ok(false);
    };

    if store.get_last_notified_boot_id()?.as_deref() == Some(latest.boot_id.as_str()) {
        return Ok(false);
    }

    let prev_same_type = boots
        .iter()
        .skip(1)
        .find(|b| b.boot_type == latest.boot_type);
    let top_slowdown = store.get_slowdowns(&latest.boot_id)?.into_iter().next();
    let is_zh = prefer_zh_language(store);
    let payload =
        build_boot_notification_payload(latest, prev_same_type, top_slowdown.as_ref(), is_zh);

    integration.send_boot_notification(&payload)?;
    store.set_last_notified_boot_id(&latest.boot_id)?;

    if !config.settle_duration.is_zero() {
        std::thread::sleep(config.settle_duration);
    }

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use boottime_core::{
        BootEventRead, BootPhaseBreakdown, BootRecord, BootType, CurrentBootInfo, InMemoryHost,
    };
    use chrono::TimeZone;

    fn sample_boot(hour: u32, total_ms: u64) -> BootRecord {
        let start = Utc.with_ymd_and_hms(2026, 12, 29, hour, 0, 0).unwrap();
        let rec = start + chrono::Duration::milliseconds(total_ms as i64);
        BootRecord {
            boot_id: BootRecord::deterministic_id(true, start, rec),
            boot_start_utc: start,
            recorded_at_utc: rec,
            start_known: true,
            boot_start_raw: Some(start.to_rfc3339()),
            boot_type: BootType::Cold,
            is_degraded: false,
            degradation: None,
            firmware_ms: Some(4_000),
            phases: BootPhaseBreakdown {
                firmware_ms: Some(4_000),
                hiber_read_ms: None,
                kernel_init_ms: Some(1_000),
                driver_init_ms: Some(2_000),
                devices_init_ms: Some(800),
                prefetch_init_ms: Some(500),
                smss_init_ms: Some(600),
                winlogon_init_ms: Some(1_000),
                explorer_init_ms: Some(1_800),
                shell_startup_ms: Some(1_200),
                main_path_ms: total_ms.saturating_sub(5_000),
                post_boot_ms: 5_000,
                total_ms,
                user_logon_wait_ms: 0,
            },
            startup_apps_count: 3,
        }
    }

    fn fast_config() -> PostBootConfig {
        PostBootConfig {
            initial_delay: Duration::ZERO,
            poll_interval: Duration::ZERO,
            max_attempts: 2,
            settle_duration: Duration::ZERO,
        }
    }

    #[test]
    fn register_defaults_enables_fresh_and_preserves_disabled_on_upgrade() {
        let fresh = InMemoryHost::new();
        run_register_defaults(&fresh, r"C:\Apps\BootTime.exe", r"C:\Apps\boottime.png").unwrap();
        assert_eq!(
            fresh.query_startup_registration().0,
            StartupRegistrationState::Enabled
        );
        assert!(fresh.query_notification_integration().0);

        let disabled = InMemoryHost::new().with_startup_registration(
            StartupRegistrationState::Disabled,
            Some(r#""C:\Old\BootTime.exe" --post-boot"#.to_string()),
        );
        run_register_defaults(&disabled, r"C:\New\BootTime.exe", r"C:\New\boottime.png").unwrap();
        assert_eq!(
            disabled.query_startup_registration().0,
            StartupRegistrationState::Disabled
        );
        assert!(disabled.query_notification_integration().0);
    }

    #[test]
    fn post_boot_worker_sends_once_deduplicates_and_respects_preferences() {
        let b1 = sample_boot(8, 20_000);
        let b2 = sample_boot(10, 16_000);
        let host = InMemoryHost::new()
            .with_boot_events(BootEventRead::ok(vec![b1, b2.clone()]))
            .with_current_boot(CurrentBootInfo {
                last_boot_utc: b2.boot_start_utc,
                firmware_ms: Some(4_000),
                current_user_sid: "S-1-5-21-1".to_string(),
            });
        let store = HistoryStore::open_in_memory().unwrap();
        store.set_preferred_language("zh-CN").unwrap();

        let sent = run_post_boot_worker(
            &host,
            &host,
            &store,
            r"C:\Apps\BootTime.exe",
            r"C:\Apps\boottime.png",
            fast_config(),
        )
        .unwrap();
        assert!(sent);
        assert_eq!(host.sent_notifications().len(), 1);
        assert!(host.sent_notifications()[0].title.contains("开机完成"));
        assert_eq!(
            store.get_last_notified_boot_id().unwrap().as_deref(),
            Some(b2.boot_id.as_str())
        );

        // Second run for the same boot_id must NOT re-send.
        let sent_again = run_post_boot_worker(
            &host,
            &host,
            &store,
            r"C:\Apps\BootTime.exe",
            r"C:\Apps\boottime.png",
            fast_config(),
        )
        .unwrap();
        assert!(!sent_again);
        assert_eq!(host.sent_notifications().len(), 1);

        // When notify preference is disabled, new boot records are synced but not toasted.
        let b3 = sample_boot(12, 15_000);
        let host_b3 = InMemoryHost::new()
            .with_boot_events(BootEventRead::ok(vec![b3.clone()]))
            .with_current_boot(CurrentBootInfo {
                last_boot_utc: b3.boot_start_utc,
                firmware_ms: Some(4_000),
                current_user_sid: "S-1-5-21-1".to_string(),
            });
        store.set_post_boot_notify_enabled(false).unwrap();
        let sent_b3 = run_post_boot_worker(
            &host_b3,
            &host_b3,
            &store,
            r"C:\Apps\BootTime.exe",
            r"C:\Apps\boottime.png",
            fast_config(),
        )
        .unwrap();
        assert!(!sent_b3);
        assert!(host_b3.sent_notifications().is_empty());
    }

    #[test]
    fn post_boot_worker_exits_early_on_access_denied() {
        let host = InMemoryHost::new().with_boot_events(BootEventRead::access_denied("denied"));
        let store = HistoryStore::open_in_memory().unwrap();
        let sent = run_post_boot_worker(
            &host,
            &host,
            &store,
            r"C:\Apps\BootTime.exe",
            r"C:\Apps\boottime.png",
            fast_config(),
        )
        .unwrap();
        assert!(!sent);
        assert!(store.get_last_post_boot_run_utc().unwrap().is_some());
    }

    #[test]
    fn should_auto_elevate_respects_flags_and_elevation_state() {
        assert!(should_auto_elevate(true, false, &[]));
        assert!(should_auto_elevate(
            true,
            false,
            &["boottime://boot/latest".to_string()]
        ));
        assert!(!should_auto_elevate(false, false, &[]));
        assert!(!should_auto_elevate(true, true, &[]));
        assert!(!should_auto_elevate(
            true,
            false,
            &["--no-auto-elevate".to_string()]
        ));
        assert!(!should_auto_elevate(
            true,
            false,
            &["--post-boot".to_string()]
        ));
        assert!(!should_auto_elevate(
            true,
            false,
            &["--post-resume".to_string()]
        ));
        assert!(!should_auto_elevate(
            true,
            false,
            &["--register-defaults".to_string()]
        ));
        assert!(!should_auto_elevate(
            true,
            false,
            &["--unregister-app".to_string()]
        ));
    }

    #[test]
    fn post_resume_worker_notifies_hibernate_and_respects_parent_and_opt_in() {
        let mut hib = sample_boot(14, 5_300);
        hib.boot_type = BootType::Hibernate;
        hib.phases.hiber_read_ms = Some(2_600);
        hib.phases.main_path_ms = 5_300;
        hib.phases.post_boot_ms = 0;

        let host = InMemoryHost::new()
            .with_startup_registration(
                StartupRegistrationState::Enabled,
                Some(r#""C:\Apps\BootTime.exe" --post-boot"#.to_string()),
            )
            .with_boot_events(BootEventRead::ok(vec![hib.clone()]))
            .with_current_boot(CurrentBootInfo {
                last_boot_utc: hib.boot_start_utc + chrono::Duration::seconds(2),
                firmware_ms: Some(2_880),
                current_user_sid: "S-1-5-21-1".to_string(),
            });
        let store = HistoryStore::open_in_memory().unwrap();
        store.set_preferred_language("zh-CN").unwrap();

        // Opt-in is false by default -> does not send.
        assert!(!run_post_resume_worker(
            &host,
            &host,
            &store,
            r"C:\Apps\BootTime.exe",
            r"C:\Apps\boottime.png",
            fast_config(),
        )
        .unwrap());
        assert!(host.sent_notifications().is_empty());

        // Enable opt-in -> sends Hibernate resume Toast once, then deduplicates.
        store.set_hibernate_notify_enabled(true).unwrap();
        assert!(run_post_resume_worker(
            &host,
            &host,
            &store,
            r"C:\Apps\BootTime.exe",
            r"C:\Apps\boottime.png",
            fast_config(),
        )
        .unwrap());
        assert_eq!(host.sent_notifications().len(), 1);
        assert!(host.sent_notifications()[0].title.contains("休眠恢复完成"));
        assert!(host.sent_notifications()[0]
            .summary_line
            .contains("休眠读取"));

        // Second invocation deduplicates.
        assert!(!run_post_resume_worker(
            &host,
            &host,
            &store,
            r"C:\Apps\BootTime.exe",
            r"C:\Apps\boottime.png",
            fast_config(),
        )
        .unwrap());
        assert_eq!(host.sent_notifications().len(), 1);

        // Parent disabled -> exits early even if opt-in is true.
        let paused_host = InMemoryHost::new()
            .with_startup_registration(StartupRegistrationState::Disabled, None)
            .with_boot_events(BootEventRead::ok(vec![sample_boot(15, 4_800)]));
        assert!(!run_post_resume_worker(
            &paused_host,
            &paused_host,
            &store,
            r"C:\Apps\BootTime.exe",
            r"C:\Apps\boottime.png",
            fast_config(),
        )
        .unwrap());
        assert!(paused_host.sent_notifications().is_empty());
    }

    #[test]
    fn register_defaults_primes_wpn_and_build_settings_includes_elevation() {
        let host = InMemoryHost::new().with_elevated(true);
        let store = HistoryStore::open_in_memory().unwrap();
        store.set_always_run_as_admin(true).unwrap();

        run_register_defaults(&host, r"C:\Apps\BootTime.exe", r"C:\Apps\boottime.png").unwrap();
        assert_eq!(host.wpn_prime_count(), 1);

        let settings = build_background_settings(&host, &store).unwrap();
        assert!(settings.is_elevated);
        assert!(settings.always_run_as_admin);
    }
}
