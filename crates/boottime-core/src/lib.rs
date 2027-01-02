//! OS-agnostic domain models, parsers, attribution, diagnostics, privacy redaction, and host seams
//! for BootTime.

pub mod attribution;
pub mod diagnostics;
pub mod error;
pub mod host;
pub mod locale;
pub mod model;
pub mod notification;
pub mod paths;
pub mod privacy;
pub mod sha256;
pub mod startup;
pub mod update;
pub mod update_runner;
pub mod xml;

pub use attribution::{
    collect_run_commands, resolve_boot_startup, resolve_boot_startup_default, AttributionConfig,
};
pub use diagnostics::{
    build_phase_waterfall, compare_baseline_window, compare_boots, diff_startup_inventories,
    rank_slowdowns,
};
pub use error::CoreError;
pub use host::{
    AclManager, AppIntegrationHost, BootTelemetryHost, InMemoryHost, StartupInventoryHost,
    UpdateHost,
};
pub use locale::{Locale, LocaleMeta, TextDirection, SUPPORTED_LOCALES};
pub use model::*;
pub use notification::{
    build_boot_notification_payload, format_toast_xml, parse_boottime_launch_uri,
};
pub use paths::{default_app_data_dir, resolve_app_data_dir};
pub use privacy::{redact_command_args, sanitize_path, PrivacyContext};
pub use sha256::{sha256_bytes, sha256_file, sha256_reader, Sha256};
pub use startup::{
    correlate_startup_inventory, executable_basename, extract_executable_path,
    find_linked_startup_item_id, normalize_executable_key, normalize_startup_items,
    split_command_and_args,
};
pub use update::{
    build_update_apply_request, detect_install_edition_from_paths, evaluate_update_check,
    extract_localized_release_notes, is_allowed_external_url, is_newer_version, normalize_version,
    parse_github_release_json, parse_github_releases_list_json, parse_semver,
    parse_sha256_sums_for_asset, resolve_gui_exe_from_cli_path, select_localized_release_notes,
    select_update_asset_name, InstallEdition, ReleaseAsset, ReleaseInfo, UpdateApplyOutcome,
    UpdateApplyRequest, UpdateArch, UpdateCheckResult, UpdateProgress, UpdateProgressStage,
    UpdateSettings, GITHUB_DOWNLOAD_PREFIX, GITHUB_RELEASES_API_LATEST, GITHUB_RELEASES_API_LIST,
    GITHUB_RELEASES_URL, GITHUB_REPO, GITHUB_REPO_URL,
};
pub use update_runner::{compute_download_stage_percent, UpdateRunner, UpdateTransport};
pub use xml::{
    apply_kernel_boot_types, parse_boot_event_100, parse_event_data, parse_event_xml,
    parse_kernel_boot_firmware_event, parse_kernel_boot_type_event,
    parse_power_troubleshooter_event, parse_shell_core_event, parse_slowdown_event,
    parse_standby_resume_event_300, synthesize_resume_boot_records, EventSystemMeta,
    KernelBootFirmwareEvent, KernelBootTypeEvent, ParsedEventXml, ParsedShellEvent,
    PowerTroubleshooterEvent, StandbyResumeEvent300, KERNEL_BOOT_TYPE_CORRELATION_WINDOW_SECS,
    RESUME_EVENT100_DEDUP_WINDOW_SECS,
};
