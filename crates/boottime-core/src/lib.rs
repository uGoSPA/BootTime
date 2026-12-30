//! OS-agnostic domain models, parsers, attribution, diagnostics, privacy redaction, and host seams
//! for BootTime.

pub mod attribution;
pub mod diagnostics;
pub mod error;
pub mod host;
pub mod model;
pub mod notification;
pub mod privacy;
pub mod startup;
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
};
pub use model::*;
pub use notification::{
    build_boot_notification_payload, format_toast_xml, parse_boottime_launch_uri,
};
pub use privacy::{redact_command_args, sanitize_path, PrivacyContext};
pub use startup::{
    correlate_startup_inventory, executable_basename, extract_executable_path,
    find_linked_startup_item_id, normalize_executable_key, normalize_startup_items,
    split_command_and_args,
};
pub use xml::{
    parse_boot_event_100, parse_event_data, parse_event_xml, parse_shell_core_event,
    parse_slowdown_event, EventSystemMeta, ParsedEventXml, ParsedShellEvent,
};
