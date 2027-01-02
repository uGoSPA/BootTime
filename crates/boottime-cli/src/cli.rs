use std::path::PathBuf;

use boottime_core::Locale;
use clap::{Args, Parser, Subcommand, ValueEnum};

/// BootTime CLI and read-only stdio MCP server.
#[derive(Debug, Parser)]
#[command(
    name = "boottime",
    version,
    about = "Analyze Windows boot latency, phases, slowdowns, and startup items."
)]
pub struct Cli {
    /// Start the standalone read-only stdio JSON-RPC 2.0 MCP server.
    #[arg(long)]
    pub mcp: bool,

    /// List the last N boots (1-1000, default 1).
    #[arg(short = 'c', long = "count", value_parser = clap::value_parser!(usize))]
    pub count: Option<usize>,

    /// Add an average row over the last N boots (1-1000); without -c only the average is shown.
    #[arg(short = 'a', long = "average", value_parser = clap::value_parser!(usize))]
    pub average: Option<usize>,

    /// Show per-boot startup attribution and slowdown details.
    #[arg(short = 'v', long = "verbose")]
    pub verbose: bool,

    /// Output clean JSON instead of human-readable tables.
    #[arg(long, global = true)]
    pub json: bool,

    /// Override display language (`en`, `zh`, or BCP-47 tag like `en-US` / `zh-CN`).
    #[arg(long, global = true)]
    pub lang: Option<Locale>,

    /// Override local SQLite history database path.
    #[arg(long, global = true)]
    pub db: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Show the ordered boot phase waterfall for a boot record.
    Phases(PhasesArgs),

    /// List tiered startup inventory correlated with observed launches and slowdown delays.
    Startup(StartupArgs),

    /// Safely enable a startup item and record a Change Baseline.
    Enable(ToggleArgs),

    /// Safely disable a startup item and record a Change Baseline.
    Disable(ToggleArgs),

    /// Compare two boots or a Change Baseline before/after window.
    Compare(CompareArgs),

    /// List recorded Change Baselines.
    History(HistoryArgs),

    /// Import a BootTime History Archive JSON file with conflict detection and resolution.
    Import(ImportArgs),

    /// Inspect, grant (with SDDL backup), or restore read-only Event Log ACL access.
    #[command(name = "setup-acl")]
    SetupAcl(SetupAclArgs),

    /// Inspect or configure BootTime's own startup check, post-boot notification, and Windows identity.
    Background(BackgroundArgs),

    /// Check for or apply BootTime updates matching the installed edition (Full Desktop or CLI+MCP).
    Update(UpdateArgs),

    /// Launch the sibling BootTime.exe desktop GUI.
    Ui,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum UpdateEditionArg {
    Auto,
    Full,
    Portable,
    Cli,
}

#[derive(Debug, Args)]
pub struct UpdateArgs {
    /// Only check for updates and show release notes without downloading or installing.
    #[arg(long)]
    pub check: bool,

    /// Skip the interactive confirmation prompt before applying an update.
    #[arg(short = 'y', long = "yes")]
    pub yes: bool,

    /// Target a specific GitHub release tag (e.g. v3.4.0).
    #[arg(long)]
    pub version: Option<String>,

    /// Override automatic install-edition detection (`auto`, `full`, `portable`, or `cli`).
    #[arg(long, value_enum, default_value_t = UpdateEditionArg::Auto)]
    pub edition: UpdateEditionArg,

    /// Include GitHub pre-release / beta builds when checking for updates.
    #[arg(long)]
    pub prerelease: bool,
}

#[derive(Debug, Args)]
pub struct BackgroundArgs {
    #[command(subcommand)]
    pub action: Option<BackgroundAction>,
}

#[derive(Debug, Subcommand, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundAction {
    /// Show current startup registration, notification toggle, and Windows integration status.
    Status,
    /// Enable BootTime's post-boot startup check (and Windows Startup entry).
    EnableStartup,
    /// Disable BootTime's post-boot startup check via Windows StartupApproved.
    DisableStartup,
    /// Enable post-boot duration briefing notifications.
    EnableNotify,
    /// Disable post-boot duration briefing notifications.
    DisableNotify,
    /// Enable optional Hibernate Resume notification via Windows Scheduled Task.
    EnableHibernateNotify,
    /// Disable optional Hibernate Resume notification and remove its Scheduled Task.
    DisableHibernateNotify,
    /// Send a test post-boot duration briefing Toast notification.
    TestNotify,
    /// Repair Windows AppUserModelID, icon, and protocol handler registration.
    RepairIdentity,
}

#[derive(Debug, Args)]
pub struct PhasesArgs {
    /// Boot ID to inspect (defaults to the latest recorded boot).
    #[arg(long)]
    pub boot: Option<String>,
}

#[derive(Debug, Args)]
pub struct StartupArgs {
    /// Include advanced/system startup sources.
    #[arg(long, alias = "advanced")]
    pub all: bool,

    /// Filter by source kind (e.g. registry_run, startup_folder, msix_startup_task, scheduled_task, windows_service, advanced_autorun).
    #[arg(long)]
    pub source: Option<String>,

    /// Filter by state (`enabled`, `disabled`, or `unknown`).
    #[arg(long)]
    pub state: Option<String>,
}

#[derive(Debug, Args)]
pub struct ToggleArgs {
    /// Startup item ID to toggle.
    pub id: String,

    /// Optional note saved with the Change Baseline.
    #[arg(long)]
    pub note: Option<String>,
}

#[derive(Debug, Args)]
pub struct CompareArgs {
    /// Before boot ID (pair with `--after`).
    #[arg(long)]
    pub before: Option<String>,

    /// After boot ID (pair with `--before`).
    #[arg(long)]
    pub after: Option<String>,

    /// Change Baseline ID to compare before vs after.
    #[arg(long)]
    pub baseline: Option<String>,

    /// Optional maximum number of boots on each side of `--baseline`.
    #[arg(long)]
    pub window: Option<usize>,
}

#[derive(Debug, Args)]
pub struct HistoryArgs {
    /// Maximum number of Change Baselines to display.
    #[arg(long, default_value_t = 20)]
    pub limit: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ConflictPolicyArg {
    /// Keep existing local records on conflict and insert only non-conflicting records.
    Keep,
    /// Overwrite conflicting local records with records from the imported archive.
    Overwrite,
}

#[derive(Debug, Args)]
pub struct ImportArgs {
    /// Path to a BootTime History Archive JSON file.
    pub file: PathBuf,

    /// How to resolve records that conflict with local history (`keep` or `overwrite`).
    #[arg(long = "on-conflict", value_enum)]
    pub on_conflict: Option<ConflictPolicyArg>,

    /// Preview new, identical, and conflicting records without modifying the local database.
    #[arg(long = "dry-run")]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct SetupAclArgs {
    /// Only inspect current Event Log ACL status without making changes.
    #[arg(long, conflicts_with = "restore")]
    pub status: bool,

    /// Restore the original Event Log SDDL from backup.
    #[arg(long, conflicts_with = "status")]
    pub restore: bool,
}
