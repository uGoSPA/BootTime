//! Shared library backing the `boottime` CLI and standalone stdio MCP server.

pub mod cli;
pub mod error;
pub mod i18n;
pub mod mcp;
pub mod render;
pub mod sync;

use std::io::{self, BufReader, Write};
use std::process::Command as ProcessCommand;

use boottime_core::privacy::PrivacyContext;
use boottime_core::{
    build_boot_notification_payload, build_phase_waterfall, build_update_apply_request,
    compare_baseline_window, compare_boots, correlate_startup_inventory,
    detect_install_edition_from_paths, diff_startup_inventories, evaluate_update_check,
    is_newer_version, rank_slowdowns, select_localized_release_notes, select_update_asset_name,
    AclManager, AclStatus, AppIntegrationHost, BackgroundSettings, BootComparison, BootRecord,
    BootTelemetryHost, ChangeBaseline, ControlCapability, CurrentBootInfo, InstallEdition,
    PhaseWaterfallEntry, ReadStatus, SlowdownItem, SlowdownRankingEntry, StartupAttribution,
    StartupInventory, StartupInventoryHost, StartupItem, StartupRegistrationState,
    StartupSourceKind, StartupState, ToggleOutcome, UpdateArch, UpdateHost,
};
use boottime_storage::{default_notification_icon_path, HistoryStats, HistoryStore};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::cli::{
    BackgroundAction, BackgroundArgs, Cli, Command, CompareArgs, SetupAclArgs, StartupArgs,
    ToggleArgs, UpdateArgs, UpdateEditionArg,
};
use crate::error::CliError;
use crate::i18n::{Lang, Text};
use crate::render::{
    render_acl_status, render_comparison, render_history, render_phases, render_root_summary,
    render_startup_inventory, render_toggle_result, SummaryRow, VerboseBootDetail,
};
use crate::sync::sync_host_to_store;

/// Dependency-injected runtime context so CLI and MCP are 100% testable offline.
pub struct AppContext<'a> {
    pub telemetry: &'a dyn BootTelemetryHost,
    pub startup: &'a dyn StartupInventoryHost,
    pub acl: &'a dyn AclManager,
    pub integration: &'a dyn AppIntegrationHost,
    pub updater: &'a dyn UpdateHost,
    pub store: &'a HistoryStore,
    pub privacy: PrivacyContext,
    pub use_color: bool,
    pub lang_override: Option<Lang>,
}

/// Overview payload returned by `get_boot_overview`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootOverview {
    pub current_boot: Option<CurrentBootInfo>,
    pub latest_boot: Option<BootRecord>,
    pub current_boot_pending: bool,
    pub boot_read_status: ReadStatus,
    pub boot_read_error: Option<String>,
    pub acl_status: Option<AclStatus>,
    pub history_stats: HistoryStats,
}

/// Detailed single-boot payload returned by `get_boot_detail` and `phases`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootDetail {
    pub record: BootRecord,
    pub phases: Vec<PhaseWaterfallEntry>,
    pub slowdowns: Vec<SlowdownItem>,
    pub attribution: Option<StartupAttribution>,
}

/// Launches the MCP server over real process `stdin` and `stdout` with zero banner noise.
pub fn run_mcp_stdio(ctx: &AppContext<'_>) -> Result<(), CliError> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let reader = BufReader::new(stdin.lock());
    let mut writer = stdout.lock();
    mcp::run_mcp_server(reader, &mut writer, ctx)
}

/// Executes a parsed `Cli` invocation, writing output to `out`.
pub fn run_cli<W: Write>(args: Cli, ctx: &AppContext<'_>, out: &mut W) -> Result<(), CliError> {
    if args.mcp {
        return Err(CliError::Usage(
            "`--mcp` must be invoked via stdio MCP runner".to_string(),
        ));
    }

    let lang = args
        .lang
        .map(Lang::from)
        .or(ctx.lang_override)
        .unwrap_or_else(Lang::detect);
    let text = Text::new(lang);

    match args.command {
        None => run_root_mode(&args, ctx, text, out),
        Some(Command::Phases(phases_args)) => {
            let detail = build_boot_detail(ctx, phases_args.boot.as_deref())?;
            if args.json {
                write_json(out, &detail)?;
            } else {
                let rendered = render_phases(text, ctx.use_color, &detail.record, &detail.phases);
                out.write_all(rendered.as_bytes())?;
            }
            Ok(())
        }
        Some(Command::Startup(startup_args)) => {
            run_startup_cmd(&startup_args, args.json, ctx, text, out)
        }
        Some(Command::Enable(toggle_args)) => {
            run_toggle_cmd(&toggle_args, true, args.json, ctx, text, out)
        }
        Some(Command::Disable(toggle_args)) => {
            run_toggle_cmd(&toggle_args, false, args.json, ctx, text, out)
        }
        Some(Command::Compare(cmp_args)) => run_compare_cmd(&cmp_args, args.json, ctx, text, out),
        Some(Command::History(hist_args)) => {
            let baselines = ctx.store.list_change_baselines(hist_args.limit)?;
            if args.json {
                write_json(out, &baselines)?;
            } else {
                out.write_all(render_history(text, &baselines).as_bytes())?;
            }
            Ok(())
        }
        Some(Command::SetupAcl(acl_args)) => {
            run_setup_acl_cmd(&acl_args, args.json, ctx, text, out)
        }
        Some(Command::Background(bg_args)) => {
            run_background_cmd(&bg_args, args.json, ctx, lang, out)
        }
        Some(Command::Update(update_args)) => {
            run_update_cmd(&update_args, args.json, ctx, lang, out)
        }
        Some(Command::Ui) => run_ui_cmd(),
    }
}

fn validate_range(name: &str, value: usize) -> Result<(), CliError> {
    if !(1..=1000).contains(&value) {
        return Err(CliError::Usage(format!(
            "`{name}` must be between 1 and 1000 (got {value})"
        )));
    }
    Ok(())
}

fn run_root_mode<W: Write>(
    args: &Cli,
    ctx: &AppContext<'_>,
    text: Text,
    out: &mut W,
) -> Result<(), CliError> {
    let count_provided = args.count.is_some();
    let count = args.count.unwrap_or(1);
    validate_range("--count", count)?;
    if let Some(avg) = args.average {
        validate_range("--average", avg)?;
    }

    let show_rows = args.verbose || count_provided || args.average.is_none();
    let needed = count.max(args.average.unwrap_or(0));

    let sync_report = sync_host_to_store(ctx.telemetry, ctx.store, needed)?;
    let records = ctx.store.list_boots(needed)?;

    if records.is_empty() {
        if args.json {
            let payload = serde_json::json!({
                "status": sync_report.boot_read_status,
                "error": sync_report.boot_error,
                "current_boot": sync_report.current_boot,
                "current_boot_pending": sync_report.current_boot_pending,
                "boots": [],
                "average": null,
            });
            write_json(out, &payload)?;
        } else {
            let msg = match sync_report.boot_read_status {
                ReadStatus::AccessDenied => {
                    format!("{}\n{}\n", text.no_events(), text.access_denied_hint())
                }
                ReadStatus::Empty => format!("{}\n", text.no_events()),
                ReadStatus::Error => {
                    let e = sync_report.boot_error.as_deref().unwrap_or("unknown error");
                    format!("{}\n", text.read_failed(e))
                }
                ReadStatus::Ok => format!("{}\n", text.no_events()),
            };
            out.write_all(msg.as_bytes())?;
        }
        return Ok(());
    }

    let last_boot_utc = sync_report.current_boot.as_ref().map(|c| c.last_boot_utc);
    let firmware_ms = sync_report
        .current_boot
        .as_ref()
        .and_then(|c| c.firmware_ms)
        .or_else(|| records.first().and_then(|r| r.firmware_ms));

    let shown_records: Vec<BootRecord> = if show_rows {
        records.iter().take(count).cloned().collect()
    } else {
        Vec::new()
    };

    let (too_few, avg_summary) = if let Some(avg_n) = args.average {
        let sample: Vec<&BootRecord> = records.iter().take(avg_n).collect();
        let tf = if sample.len() < avg_n {
            Some(sample.len())
        } else {
            None
        };
        let n = sample.len() as f64;
        let main_ms = (sample
            .iter()
            .map(|r| r.phases.main_path_ms as f64)
            .sum::<f64>()
            / n)
            .round() as u64;
        let post_ms = (sample
            .iter()
            .map(|r| r.phases.post_boot_ms as f64)
            .sum::<f64>()
            / n)
            .round() as u64;
        let total_ms =
            (sample.iter().map(|r| r.phases.total_ms as f64).sum::<f64>() / n).round() as u64;
        let apps = sample
            .iter()
            .map(|r| r.startup_apps_count as f64)
            .sum::<f64>()
            / n;
        (tf, Some((sample.len(), main_ms, post_ms, total_ms, apps)))
    } else {
        (None, None)
    };

    let verbose_details: Vec<VerboseBootDetail> = if args.verbose {
        let mut details = Vec::new();
        for r in &shown_records {
            let slowdowns = ctx.store.get_slowdowns(&r.boot_id)?;
            let attribution = ctx.store.get_attribution(&r.boot_id)?;
            details.push(VerboseBootDetail {
                record: r.clone(),
                attribution,
                slowdowns,
                shell_oldest_utc: sync_report.shell_oldest_utc,
            });
        }
        details
    } else {
        Vec::new()
    };

    if args.json {
        let avg_json = avg_summary.map(|(sample_count, main_ms, post_ms, total_ms, apps)| {
            serde_json::json!({
                "sample_count": sample_count,
                "main_path_ms": main_ms,
                "post_boot_ms": post_ms,
                "total_ms": total_ms,
                "startup_apps_avg": apps,
            })
        });
        let payload = serde_json::json!({
            "status": sync_report.boot_read_status,
            "current_boot": sync_report.current_boot,
            "firmware_ms": firmware_ms,
            "current_boot_pending": sync_report.current_boot_pending,
            "boots": shown_records,
            "average": avg_json,
            "details": if args.verbose {
                serde_json::Value::Array(
                    verbose_details
                        .iter()
                        .map(|d| serde_json::json!({
                            "boot_id": d.record.boot_id,
                            "slowdowns": d.slowdowns,
                            "attribution": d.attribution,
                        }))
                        .collect()
                )
            } else {
                serde_json::Value::Null
            }
        });
        write_json(out, &payload)?;
        return Ok(());
    }

    let mut rows: Vec<SummaryRow> = shown_records
        .iter()
        .map(|r| SummaryRow {
            label: render::format_dt_short(r.boot_start_utc),
            boot_type: text.boot_type_badge(r.boot_type).to_string(),
            main_ms: r.phases.main_path_ms,
            post_ms: r.phases.post_boot_ms,
            total_ms: r.phases.total_ms,
            apps: r.startup_apps_count as f64,
            is_avg: false,
        })
        .collect();

    if let Some((sample_count, main_ms, post_ms, total_ms, apps)) = avg_summary {
        rows.push(SummaryRow {
            label: text.avg_label(sample_count),
            boot_type: "-".to_string(),
            main_ms,
            post_ms,
            total_ms,
            apps,
            is_avg: true,
        });
    }

    let rendered = render_root_summary(
        text,
        ctx.use_color,
        last_boot_utc,
        firmware_ms,
        sync_report.current_boot_pending,
        too_few,
        &rows,
        &verbose_details,
    );
    out.write_all(rendered.as_bytes())?;
    Ok(())
}

fn run_startup_cmd<W: Write>(
    args: &StartupArgs,
    as_json: bool,
    ctx: &AppContext<'_>,
    text: Text,
    out: &mut W,
) -> Result<(), CliError> {
    let (inventory, items) =
        build_startup_list(ctx, args.all, args.source.as_deref(), args.state.as_deref())?;
    if as_json {
        let payload = serde_json::json!({
            "scanned_at_utc": inventory.scanned_at_utc,
            "include_advanced": inventory.include_advanced,
            "sources": inventory.sources,
            "items": items,
        });
        write_json(out, &payload)?;
    } else {
        out.write_all(render_startup_inventory(text, &inventory, &items).as_bytes())?;
    }
    Ok(())
}

fn run_toggle_cmd<W: Write>(
    args: &ToggleArgs,
    enabled: bool,
    as_json: bool,
    ctx: &AppContext<'_>,
    text: Text,
    out: &mut W,
) -> Result<(), CliError> {
    let (item, outcome, baseline) = toggle_startup_item(ctx, &args.id, enabled, args.note.clone())?;
    if as_json {
        let payload = serde_json::json!({
            "item": item,
            "outcome": outcome,
            "baseline": baseline,
        });
        write_json(out, &payload)?;
    } else {
        out.write_all(render_toggle_result(text, &item, &outcome, &baseline).as_bytes())?;
    }
    Ok(())
}

fn run_compare_cmd<W: Write>(
    args: &CompareArgs,
    as_json: bool,
    ctx: &AppContext<'_>,
    text: Text,
    out: &mut W,
) -> Result<(), CliError> {
    let cmp = build_comparison(
        ctx,
        args.before.as_deref(),
        args.after.as_deref(),
        args.baseline.as_deref(),
        args.window,
    )?;
    if as_json {
        write_json(out, &cmp)?;
    } else {
        out.write_all(render_comparison(text, &cmp).as_bytes())?;
    }
    Ok(())
}

fn run_setup_acl_cmd<W: Write>(
    args: &SetupAclArgs,
    as_json: bool,
    ctx: &AppContext<'_>,
    text: Text,
    out: &mut W,
) -> Result<(), CliError> {
    let action = if args.status {
        "status"
    } else if args.restore {
        "restore"
    } else {
        "grant"
    };
    let result = if args.status {
        ctx.acl.check_acl_status()
    } else if args.restore {
        ctx.acl.restore_acl_from_backup()
    } else {
        ctx.acl.grant_read_only_acl()
    };
    match &result {
        Ok(st) => boottime_storage::append_log(
            "info",
            "cli.acl",
            &format!(
                "setup-acl {action} -> {:?} (backup={})",
                st.state, st.backup_exists
            ),
        ),
        Err(err) => boottime_storage::append_log(
            "error",
            "cli.acl",
            &format!("setup-acl {action} failed: {err}"),
        ),
    }
    let status = result?;

    if as_json {
        write_json(out, &status)?;
    } else {
        out.write_all(render_acl_status(text, &status).as_bytes())?;
    }
    Ok(())
}

fn resolve_gui_exe_for_cli() -> String {
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(gui_path) = boottime_core::resolve_gui_exe_from_cli_path(&current_exe) {
            return gui_path.to_string_lossy().into_owned();
        }
        return current_exe.to_string_lossy().into_owned();
    }
    "BootTime.exe".to_string()
}

fn build_background_settings(ctx: &AppContext<'_>) -> Result<BackgroundSettings, CliError> {
    let (startup_registration, startup_command) = ctx.integration.query_startup_registration();
    let startup_task_enabled = startup_registration == StartupRegistrationState::Enabled;
    let post_boot_notify_enabled = ctx.store.get_post_boot_notify_enabled()?;
    let hibernate_notify_enabled = ctx.store.get_hibernate_notify_enabled()?;
    let (hibernate_task_registration, hibernate_task_command) =
        ctx.integration.query_hibernate_resume_task();
    let (windows_app_identity_registered, windows_notifications_enabled) =
        ctx.integration.query_notification_integration();
    let last_notified_boot_id = ctx.store.get_last_notified_boot_id()?;
    let last_post_boot_run_utc = ctx.store.get_last_post_boot_run_utc()?;
    let is_elevated = ctx.integration.is_process_elevated();
    let always_run_as_admin = ctx.store.get_always_run_as_admin()?;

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

fn run_background_cmd<W: Write>(
    args: &BackgroundArgs,
    as_json: bool,
    ctx: &AppContext<'_>,
    lang: Lang,
    out: &mut W,
) -> Result<(), CliError> {
    let action = args.action.unwrap_or(BackgroundAction::Status);
    let gui_exe = resolve_gui_exe_for_cli();
    let is_zh = matches!(lang, Lang::Zh);

    match action {
        BackgroundAction::Status => {}
        BackgroundAction::EnableStartup => {
            ctx.integration.set_startup_registration(&gui_exe, true)?;
            if ctx.store.get_hibernate_notify_enabled().unwrap_or(false) {
                let _ = ctx.integration.set_hibernate_resume_task(&gui_exe, true);
            }
        }
        BackgroundAction::DisableStartup => {
            ctx.integration.set_startup_registration(&gui_exe, false)?;
            let _ = ctx.integration.set_hibernate_resume_task(&gui_exe, false);
        }
        BackgroundAction::EnableNotify => {
            ctx.store.set_post_boot_notify_enabled(true)?;
        }
        BackgroundAction::DisableNotify => {
            ctx.store.set_post_boot_notify_enabled(false)?;
        }
        BackgroundAction::EnableHibernateNotify => {
            ctx.store.set_hibernate_notify_enabled(true)?;
            let (startup_reg, _) = ctx.integration.query_startup_registration();
            if startup_reg == StartupRegistrationState::Enabled {
                ctx.integration.set_hibernate_resume_task(&gui_exe, true)?;
            }
        }
        BackgroundAction::DisableHibernateNotify => {
            ctx.store.set_hibernate_notify_enabled(false)?;
            ctx.integration.set_hibernate_resume_task(&gui_exe, false)?;
        }
        BackgroundAction::RepairIdentity => {
            let icon_path = default_notification_icon_path();
            ctx.integration
                .ensure_windows_identity(&gui_exe, &icon_path.to_string_lossy())?;
        }
        BackgroundAction::TestNotify => {
            let _ = sync_host_to_store(ctx.telemetry, ctx.store, 10);
            let boots = ctx.store.list_boots(10)?;
            let latest = boots
                .first()
                .ok_or_else(|| CliError::NotFound("no boot records available".to_string()))?;
            let prev = boots
                .iter()
                .skip(1)
                .find(|b| b.boot_type == latest.boot_type);
            let top_slow = ctx.store.get_slowdowns(&latest.boot_id)?.into_iter().next();
            let payload = build_boot_notification_payload(latest, prev, top_slow.as_ref(), is_zh);
            ctx.integration.send_boot_notification(&payload)?;
            if as_json {
                write_json(out, &payload)?;
            } else if is_zh {
                writeln!(out, "已发送测试开机简报通知：{}", payload.title)?;
            } else {
                writeln!(
                    out,
                    "Sent test boot briefing notification: {}",
                    payload.title
                )?;
            }
            return Ok(());
        }
    }

    let settings = build_background_settings(ctx)?;
    if as_json {
        write_json(out, &settings)?;
    } else if is_zh {
        writeln!(
            out,
            "开机后台检查：{:?} ({})\n开机时长简报通知：{}（实际生效：{}）\n休眠恢复通知：{}（计划任务：{:?}，实际生效：{}）\n休眠恢复任务命令：{}\nWindows 应用身份注册：{}\nWindows 系统通知开关：{:?}\n启动命令：{}\n最近运行：{:?}",
            settings.startup_registration,
            if settings.startup_task_enabled { "已开启" } else { "已关闭" },
            if settings.post_boot_notify_enabled { "已开启" } else { "已关闭" },
            if settings.effective_post_boot_notify { "是" } else { "否" },
            if settings.hibernate_notify_enabled { "已开启" } else { "已关闭" },
            settings.hibernate_task_registration,
            if settings.effective_hibernate_notify { "是" } else { "否" },
            settings.hibernate_task_command.as_deref().unwrap_or("-"),
            if settings.windows_app_identity_registered { "已注册" } else { "未注册" },
            settings.windows_notifications_enabled,
            settings.startup_command.as_deref().unwrap_or("-"),
            settings.last_post_boot_run_utc,
        )?;
    } else {
        writeln!(
            out,
            "Startup check: {:?} ({})\nPost-boot briefing notification: {} (effective: {})\nHibernate resume notification: {} (scheduled task: {:?}, effective: {})\nHibernate task command: {}\nWindows app identity registered: {}\nWindows notification setting: {:?}\nStartup command: {}\nLast run: {:?}",
            settings.startup_registration,
            if settings.startup_task_enabled { "enabled" } else { "disabled" },
            if settings.post_boot_notify_enabled { "enabled" } else { "disabled" },
            if settings.effective_post_boot_notify { "yes" } else { "no" },
            if settings.hibernate_notify_enabled { "enabled" } else { "disabled" },
            settings.hibernate_task_registration,
            if settings.effective_hibernate_notify { "yes" } else { "no" },
            settings.hibernate_task_command.as_deref().unwrap_or("-"),
            if settings.windows_app_identity_registered { "yes" } else { "no" },
            settings.windows_notifications_enabled,
            settings.startup_command.as_deref().unwrap_or("-"),
            settings.last_post_boot_run_utc,
        )?;
    }
    Ok(())
}

fn run_update_cmd<W: Write>(
    args: &UpdateArgs,
    as_json: bool,
    ctx: &AppContext<'_>,
    lang: Lang,
    out: &mut W,
) -> Result<(), CliError> {
    let is_zh = matches!(lang, Lang::Zh);
    let current_exe =
        std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("boottime.exe"));
    let (detected_edition, detected_dir) = detect_install_edition_from_paths(&current_exe, false);
    let edition = match args.edition {
        UpdateEditionArg::Auto => detected_edition,
        UpdateEditionArg::Full => InstallEdition::FullInstalled,
        UpdateEditionArg::Portable => InstallEdition::FullPortable,
        UpdateEditionArg::Cli => InstallEdition::CliOnly,
    };
    let target_dir = if matches!(args.edition, UpdateEditionArg::Auto) {
        detected_dir
    } else if matches!(
        edition,
        InstallEdition::FullInstalled | InstallEdition::FullPortable
    ) {
        boottime_core::resolve_gui_exe_from_cli_path(&current_exe)
            .and_then(|p| p.parent().map(std::path::Path::to_path_buf))
            .unwrap_or(detected_dir)
    } else {
        current_exe
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(std::path::Path::to_path_buf)
            .unwrap_or(detected_dir)
    };

    let current_version = env!("CARGO_PKG_VERSION");
    let arch = UpdateArch::current();
    let release = ctx.updater.fetch_release(args.version.as_deref())?;
    let checked_at = Utc::now();
    let _ = ctx.store.set_last_update_check_utc(checked_at);

    let skipped_version = ctx.store.get_skipped_update_version().ok().flatten();
    let mut check = evaluate_update_check(
        current_version,
        edition,
        arch,
        Some(release.clone()),
        skipped_version.as_deref(),
        checked_at,
    );
    let target_version_requested = args.version.is_some();
    let asset_name = select_update_asset_name(&release.version, edition, arch);
    check.asset_name = Some(asset_name.clone());

    let needs_apply = if target_version_requested {
        true
    } else {
        is_newer_version(current_version, &release.version)
    };

    let localized_notes = select_localized_release_notes(&release.body, is_zh);

    if args.check || !needs_apply {
        if as_json {
            write_json(out, &check)?;
        } else if is_zh {
            writeln!(
                out,
                "当前版本：v{current_version}\n安装类型：{}\n架构：{}\n最新版本：v{}\n匹配产物：{asset_name}",
                edition.display_label(true),
                arch.as_str(),
                release.version,
            )?;
            if needs_apply {
                writeln!(
                    out,
                    "\n发现新版本：v{current_version} -> v{}",
                    release.version
                )?;
                if !localized_notes.is_empty() {
                    writeln!(out, "\n更新内容：\n{localized_notes}")?;
                }
                writeln!(out, "\n运行 `boottime update` 即可校验并更新。")?;
            } else {
                writeln!(out, "\n当前已是最新版本。")?;
            }
        } else {
            writeln!(
                out,
                "Current version: v{current_version}\nEdition: {}\nArchitecture: {}\nLatest version: v{}\nTarget artifact: {asset_name}",
                edition.display_label(false),
                arch.as_str(),
                release.version,
            )?;
            if needs_apply {
                writeln!(
                    out,
                    "\nUpdate available: v{current_version} -> v{}",
                    release.version
                )?;
                if !localized_notes.is_empty() {
                    writeln!(out, "\nWhat's New:\n{localized_notes}")?;
                }
                writeln!(
                    out,
                    "\nRun `boottime update` to download, verify SHA-256, and update."
                )?;
            } else {
                writeln!(out, "\nYou are already up to date.")?;
            }
        }
        return Ok(());
    }

    if !args.yes {
        if is_zh {
            writeln!(
                out,
                "准备更新 BootTime：v{current_version} -> v{}（{}）\n产物：{asset_name}",
                release.version,
                edition.display_label(true),
            )?;
            if !localized_notes.is_empty() {
                writeln!(out, "\n更新内容：\n{localized_notes}")?;
            }
            write!(out, "\n继续下载、校验 SHA-256 并更新吗？[y/N] ")?;
        } else {
            writeln!(
                out,
                "Update BootTime: v{current_version} -> v{} ({})\nArtifact: {asset_name}",
                release.version,
                edition.display_label(false),
            )?;
            if !localized_notes.is_empty() {
                writeln!(out, "\nWhat's New:\n{localized_notes}")?;
            }
            write!(
                out,
                "\nDownload, verify SHA-256, and apply update now? [y/N] "
            )?;
        }
        out.flush()?;
        let mut line = String::new();
        let bytes = io::stdin().read_line(&mut line).unwrap_or(0);
        let ans = line.trim().to_ascii_lowercase();
        if bytes == 0 || !matches!(ans.as_str(), "y" | "yes") {
            let msg = if is_zh {
                "已取消更新（非交互环境请附加 `--yes`）。"
            } else {
                "Update cancelled (pass `--yes` in non-interactive shells)."
            };
            writeln!(out, "{msg}")?;
            return Ok(());
        }
    }

    let request = build_update_apply_request(
        &release,
        edition,
        arch,
        &target_dir,
        std::process::id(),
        false,
    )?;
    let apply_result = ctx.updater.apply_update(&request);
    match &apply_result {
        Ok(ok_out) => boottime_storage::append_log(
            "info",
            "cli.update",
            &format!(
                "update {} -> {} ({}) launched: {}",
                current_version, ok_out.applied_version, ok_out.asset_name, ok_out.message
            ),
        ),
        Err(err) => boottime_storage::append_log(
            "error",
            "cli.update",
            &format!(
                "update {} -> {} failed: {err}",
                current_version, release.version
            ),
        ),
    }
    let outcome = apply_result?;
    if as_json {
        write_json(out, &outcome)?;
    } else if is_zh {
        writeln!(
            out,
            "已校验 SHA-256（{}）并启动更新：\n{}\n{}",
            outcome.sha256,
            outcome.asset_name,
            if matches!(edition, InstallEdition::FullInstalled) {
                "已启动一键原位更新（无向导、自动关闭），待进度窗口关闭后运行 `boottime --version` 即可验证。"
            } else {
                "已启动后台替换脚本，本进程退出后将自动完成文件更新。"
            }
        )?;
    } else {
        writeln!(
            out,
            "SHA-256 verified ({}).\n{}",
            outcome.sha256, outcome.message
        )?;
    }
    Ok(())
}

fn run_ui_cmd() -> Result<(), CliError> {
    let current_exe = std::env::current_exe()?;
    let gui_path = boottime_core::resolve_gui_exe_from_cli_path(&current_exe).ok_or_else(|| {
        CliError::NotFound(format!(
            "BootTime.exe was not found next to the parent directory of {} (install the full desktop package to use `boottime ui`)",
            current_exe.display()
        ))
    })?;
    ProcessCommand::new(&gui_path).spawn()?;
    Ok(())
}

/// Builds the overview payload shared by MCP `get_boot_overview`.
pub fn build_boot_overview(ctx: &AppContext<'_>) -> Result<BootOverview, CliError> {
    let sync_report = sync_host_to_store(ctx.telemetry, ctx.store, 10)?;
    let latest_boot = ctx.store.list_boots(1)?.into_iter().next();
    let acl_status = ctx.acl.check_acl_status().ok();
    let history_stats = ctx.store.stats()?;
    Ok(BootOverview {
        current_boot: sync_report.current_boot,
        latest_boot,
        current_boot_pending: sync_report.current_boot_pending,
        boot_read_status: sync_report.boot_read_status,
        boot_read_error: sync_report.boot_error,
        acl_status,
        history_stats,
    })
}

/// Builds detailed boot info including phase waterfall, slowdowns, and attribution.
pub fn build_boot_detail(
    ctx: &AppContext<'_>,
    boot_id: Option<&str>,
) -> Result<BootDetail, CliError> {
    let _ = sync_host_to_store(ctx.telemetry, ctx.store, 10)?;
    let record = match boot_id {
        Some(id) => ctx
            .store
            .get_boot(id)?
            .ok_or_else(|| CliError::NotFound(format!("boot `{id}`")))?,
        None => ctx
            .store
            .list_boots(1)?
            .into_iter()
            .next()
            .ok_or_else(|| CliError::NotFound("no boot records available".to_string()))?,
    };
    let phases = build_phase_waterfall(&record);
    let slowdowns = ctx.store.get_slowdowns(&record.boot_id)?;
    let attribution = ctx.store.get_attribution(&record.boot_id)?;
    Ok(BootDetail {
        record,
        phases,
        slowdowns,
        attribution,
    })
}

/// Builds a filtered, telemetry-correlated startup inventory list.
pub fn build_startup_list(
    ctx: &AppContext<'_>,
    include_advanced: bool,
    source_filter: Option<&str>,
    state_filter: Option<&str>,
) -> Result<(StartupInventory, Vec<StartupItem>), CliError> {
    // Gracefully sync telemetry so observed slowdown/launch delays can be correlated.
    let _ = sync_host_to_store(ctx.telemetry, ctx.store, 10);

    let mut inventory = ctx.startup.scan_startup_sources(include_advanced)?;

    // Correlate against the latest recorded boot's attribution and slowdowns if available.
    let (attributed_commands, slowdowns) = if let Ok(boots) = ctx.store.list_boots(1) {
        if let Some(latest) = boots.first() {
            let slow = ctx.store.get_slowdowns(&latest.boot_id).unwrap_or_default();
            let cmds = ctx
                .store
                .get_attribution(&latest.boot_id)
                .ok()
                .flatten()
                .map(|attr| {
                    let mut all = attr.pre_desktop.commands;
                    all.extend(attr.post_desktop.commands);
                    all
                })
                .unwrap_or_default();
            (cmds, slow)
        } else {
            (Vec::new(), Vec::new())
        }
    } else {
        (Vec::new(), Vec::new())
    };
    correlate_startup_inventory(&mut inventory, &attributed_commands, &slowdowns);

    let parsed_source = match source_filter {
        Some(raw) => Some(parse_source_kind(raw)?),
        None => None,
    };
    let parsed_state = match state_filter {
        Some(raw) => Some(parse_startup_state(raw)?),
        None => None,
    };

    let items: Vec<StartupItem> = inventory
        .items
        .iter()
        .filter(|i| parsed_source.is_none_or(|s| i.source_kind == s))
        .filter(|i| parsed_state.is_none_or(|s| i.state == s))
        .cloned()
        .collect();

    Ok((inventory, items))
}

/// Safely validates capability, toggles a startup item, saves before/after snapshots, and records
/// a `ChangeBaseline` in `HistoryStore`.
pub fn toggle_startup_item(
    ctx: &AppContext<'_>,
    item_id: &str,
    enabled: bool,
    note: Option<String>,
) -> Result<(StartupItem, ToggleOutcome, ChangeBaseline), CliError> {
    let mut before_inventory = ctx.startup.scan_startup_sources(true)?;
    let item = before_inventory
        .items
        .iter()
        .find(|i| i.id == item_id)
        .cloned()
        .ok_or_else(|| CliError::NotFound(format!("startup item `{item_id}`")))?;

    match item.control_capability {
        ControlCapability::Toggleable | ControlCapability::ElevationRequired => {}
        ControlCapability::ReadOnly
        | ControlCapability::SystemProtected
        | ControlCapability::PolicyManaged => {
            return Err(CliError::Refused(format!(
                "startup item `{}` ({}) cannot be modified ({:?})",
                item.name, item.id, item.control_capability
            )));
        }
    }

    let mut before_ts = Utc::now();
    if let Ok(Some(latest_snap)) = ctx.store.latest_startup_snapshot() {
        if before_ts <= latest_snap.scanned_at_utc {
            before_ts = latest_snap.scanned_at_utc + Duration::milliseconds(1);
        }
    }
    if let Ok(baselines) = ctx.store.list_change_baselines(1) {
        if let Some(latest_base) = baselines.first() {
            if before_ts <= latest_base.changed_at_utc {
                before_ts = latest_base.changed_at_utc + Duration::milliseconds(1);
            }
        }
    }
    before_inventory.scanned_at_utc = before_ts;
    ctx.store.save_startup_snapshot(&before_inventory)?;

    let outcome = ctx.startup.set_startup_item_enabled(item_id, enabled)?;

    let changed_at_utc = before_ts + Duration::milliseconds(1);
    let seq = {
        use std::sync::atomic::{AtomicU64, Ordering};
        static BASELINE_SEQ: AtomicU64 = AtomicU64::new(1);
        BASELINE_SEQ.fetch_add(1, Ordering::Relaxed)
    };
    let baseline = ChangeBaseline {
        id: format!("chg-{}-{seq}", changed_at_utc.format("%Y%m%dT%H%M%S%.9fZ")),
        changed_at_utc,
        startup_item_id: item.id.clone(),
        startup_item_name: item.name.clone(),
        source_kind: item.source_kind,
        previous_state: outcome.previous_state,
        new_state: outcome.new_state,
        note,
    };
    ctx.store.record_change_baseline(&baseline)?;

    if let Ok(mut after_inventory) = ctx.startup.scan_startup_sources(true) {
        after_inventory.scanned_at_utc = changed_at_utc + Duration::milliseconds(1);
        let _ = ctx.store.save_startup_snapshot(&after_inventory);
    }

    Ok((item, outcome, baseline))
}

/// Builds a 1-vs-1 or baseline-window `BootComparison`.
pub fn build_comparison(
    ctx: &AppContext<'_>,
    before_boot_id: Option<&str>,
    after_boot_id: Option<&str>,
    baseline_id: Option<&str>,
    window: Option<usize>,
) -> Result<BootComparison, CliError> {
    let _ = sync_host_to_store(ctx.telemetry, ctx.store, 100);

    match (baseline_id, before_boot_id, after_boot_id) {
        (Some(base_id), None, None) => {
            let baseline = ctx
                .store
                .get_change_baseline(base_id)?
                .ok_or_else(|| CliError::NotFound(format!("change baseline `{base_id}`")))?;
            let all_boots = ctx.store.list_boots(1000)?;
            let selected_boots = if let Some(w) = window {
                // `list_boots` returns newest-first.
                let mut before: Vec<BootRecord> = all_boots
                    .iter()
                    .filter(|b| b.boot_start_utc < baseline.changed_at_utc)
                    .take(w)
                    .cloned()
                    .collect();
                let mut after: Vec<BootRecord> = all_boots
                    .iter()
                    .filter(|b| b.boot_start_utc >= baseline.changed_at_utc)
                    .rev()
                    .take(w)
                    .cloned()
                    .collect();
                before.append(&mut after);
                before
            } else {
                all_boots
            };

            let startup_diff = match (
                ctx.store.startup_snapshot_before(baseline.changed_at_utc)?,
                ctx.store.startup_snapshot_after(baseline.changed_at_utc)?,
            ) {
                (Some(before_snap), Some(after_snap)) => {
                    Some(diff_startup_inventories(&before_snap, &after_snap))
                }
                _ => None,
            };

            Ok(compare_baseline_window(
                &baseline,
                &selected_boots,
                startup_diff,
            ))
        }
        (None, Some(before_id), Some(after_id)) => {
            let before = ctx
                .store
                .get_boot(before_id)?
                .ok_or_else(|| CliError::NotFound(format!("boot `{before_id}`")))?;
            let after = ctx
                .store
                .get_boot(after_id)?
                .ok_or_else(|| CliError::NotFound(format!("boot `{after_id}`")))?;
            let startup_diff = match (
                ctx.store.startup_snapshot_before(before.boot_start_utc)?,
                ctx.store.startup_snapshot_after(after.boot_start_utc)?,
            ) {
                (Some(b), Some(a)) => Some(diff_startup_inventories(&b, &a)),
                _ => None,
            };
            Ok(compare_boots(
                before.boot_id.clone(),
                &[before],
                after.boot_id.clone(),
                &[after],
                startup_diff,
            ))
        }
        _ => Err(CliError::Usage(
            "provide either `--before <id> --after <id>` or `--baseline <id>`".to_string(),
        )),
    }
}

/// Computes cross-boot slowdown rankings linked against the latest startup inventory.
pub fn build_slowdown_ranking(
    ctx: &AppContext<'_>,
    limit_boots: usize,
    top: usize,
) -> Result<Vec<SlowdownRankingEntry>, CliError> {
    let _ = sync_host_to_store(ctx.telemetry, ctx.store, limit_boots);
    let boots = ctx.store.list_boots(limit_boots)?;
    let mut all_slowdowns = Vec::new();
    for boot in &boots {
        all_slowdowns.extend(ctx.store.get_slowdowns(&boot.boot_id)?);
    }

    let startup_items = ctx
        .startup
        .scan_startup_sources(true)
        .map(|inv| inv.items)
        .or_else(|_| {
            ctx.store
                .latest_startup_snapshot()
                .map(|opt| opt.map(|inv| inv.items).unwrap_or_default())
        })
        .unwrap_or_default();

    let mut ranked = rank_slowdowns(&all_slowdowns, boots.len(), &startup_items);
    ranked.truncate(top);
    Ok(ranked)
}

fn parse_source_kind(raw: &str) -> Result<StartupSourceKind, CliError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "registry_run" | "run" => Ok(StartupSourceKind::RegistryRun),
        "registry_run_once" | "runonce" | "run_once" => Ok(StartupSourceKind::RegistryRunOnce),
        "registry_policy_run" | "policy_run" | "policy" => Ok(StartupSourceKind::RegistryPolicyRun),
        "startup_folder" | "folder" => Ok(StartupSourceKind::StartupFolder),
        "msix_startup_task" | "msix" | "store" => Ok(StartupSourceKind::MsixStartupTask),
        "scheduled_task" | "task" => Ok(StartupSourceKind::ScheduledTask),
        "windows_service" | "service" => Ok(StartupSourceKind::WindowsService),
        "advanced_autorun" | "advanced" => Ok(StartupSourceKind::AdvancedAutorun),
        other => Err(CliError::Usage(format!(
            "unknown startup source kind `{other}`"
        ))),
    }
}

fn parse_startup_state(raw: &str) -> Result<StartupState, CliError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "enabled" | "on" => Ok(StartupState::Enabled),
        "disabled" | "off" => Ok(StartupState::Disabled),
        "unknown" => Ok(StartupState::Unknown),
        other => Err(CliError::Usage(format!("unknown startup state `{other}`"))),
    }
}

fn write_json<W: Write, T: Serialize>(out: &mut W, value: &T) -> Result<(), CliError> {
    let encoded = serde_json::to_string_pretty(value)?;
    out.write_all(encoded.as_bytes())?;
    out.write_all(b"\n")?;
    Ok(())
}
