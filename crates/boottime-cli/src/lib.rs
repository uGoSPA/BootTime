//! Shared library backing the `boottime` CLI and standalone stdio MCP server.

pub mod cli;
pub mod error;
pub mod i18n;
pub mod mcp;
pub mod render;

use std::io::{self, BufReader, Write};
use std::process::Command as ProcessCommand;

use boottime_app::{BootDetailData, BootOverviewData, BootTimeApp, BootTimeHost, SyncPolicy};
use boottime_core::privacy::PrivacyContext;
use boottime_core::{
    select_localized_release_notes, AclStatus, BootRecord, CurrentBootInfo, InstallEdition,
    PhaseWaterfallEntry, ReadStatus, SlowdownItem, StartupAttribution, StartupInventory,
    StartupItem, StartupSourceKind, StartupState,
};
use boottime_storage::HistoryStats;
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

/// Thin presentation context wrapping [`BootTimeApp`] for CLI and stdio MCP rendering.
pub struct AppContext<'a, H: BootTimeHost> {
    pub app: &'a BootTimeApp<H>,
    pub privacy: PrivacyContext,
    pub use_color: bool,
    pub lang_override: Option<Lang>,
}

/// Overview wire payload returned by CLI/MCP `get_boot_overview`.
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

impl From<BootOverviewData> for BootOverview {
    fn from(data: BootOverviewData) -> Self {
        Self {
            current_boot: data.current_boot,
            latest_boot: data.latest_boot,
            current_boot_pending: data.pending_current_boot,
            boot_read_status: data.boot_read_status,
            boot_read_error: data.boot_read_error,
            acl_status: data.acl,
            history_stats: data.stats,
        }
    }
}

/// Detailed single-boot wire payload returned by CLI `phases --json` and MCP `get_boot_detail`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootDetail {
    pub record: BootRecord,
    pub phases: Vec<PhaseWaterfallEntry>,
    pub slowdowns: Vec<SlowdownItem>,
    pub attribution: Option<StartupAttribution>,
}

impl From<BootDetailData> for BootDetail {
    fn from(data: BootDetailData) -> Self {
        Self {
            record: data.boot,
            phases: data.phases,
            slowdowns: data.slowdowns,
            attribution: data.attribution,
        }
    }
}

/// Resolves the companion `BootTime.exe` path when invoked from `bin/boottime.exe`.
pub fn resolve_gui_exe_for_cli() -> String {
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(gui_path) = boottime_core::resolve_gui_exe_from_cli_path(&current_exe) {
            return gui_path.to_string_lossy().into_owned();
        }
        return current_exe.to_string_lossy().into_owned();
    }
    "BootTime.exe".to_string()
}

/// Launches the MCP server over real process `stdin` and `stdout` with zero banner noise.
pub fn run_mcp_stdio<H: BootTimeHost>(ctx: &AppContext<'_, H>) -> Result<(), CliError> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let reader = BufReader::new(stdin.lock());
    let mut writer = stdout.lock();
    mcp::run_mcp_server(reader, &mut writer, ctx)
}

/// Executes a parsed `Cli` invocation, writing output to `out`.
pub fn run_cli<H: BootTimeHost, W: Write>(
    args: Cli,
    ctx: &AppContext<'_, H>,
    out: &mut W,
) -> Result<(), CliError> {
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
            let detail: BootDetail = ctx
                .app
                .get_boot_detail(phases_args.boot.as_deref(), SyncPolicy::SyncBeforeRead)?
                .into();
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
            let baselines = ctx.app.list_change_history(Some(hist_args.limit))?;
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

fn run_root_mode<H: BootTimeHost, W: Write>(
    args: &Cli,
    ctx: &AppContext<'_, H>,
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

    let (sync_report, records) = ctx.app.list_boots_with_sync(Some(needed))?;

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
            let (slowdowns, attribution) = ctx.app.get_stored_boot_extras(&r.boot_id)?;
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

pub(crate) fn filter_startup_inventory(
    inventory: &StartupInventory,
    source_filter: Option<&str>,
    state_filter: Option<&str>,
) -> Result<Vec<StartupItem>, CliError> {
    let parsed_source = match source_filter {
        Some(raw) => Some(parse_source_kind(raw)?),
        None => None,
    };
    let parsed_state = match state_filter {
        Some(raw) => Some(parse_startup_state(raw)?),
        None => None,
    };

    Ok(inventory
        .items
        .iter()
        .filter(|i| parsed_source.is_none_or(|s| i.source_kind == s))
        .filter(|i| parsed_state.is_none_or(|s| i.state == s))
        .cloned()
        .collect())
}

fn run_startup_cmd<H: BootTimeHost, W: Write>(
    args: &StartupArgs,
    as_json: bool,
    ctx: &AppContext<'_, H>,
    text: Text,
    out: &mut W,
) -> Result<(), CliError> {
    let inventory = ctx.app.list_startup_items(args.all)?;
    let items =
        filter_startup_inventory(&inventory, args.source.as_deref(), args.state.as_deref())?;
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

fn run_toggle_cmd<H: BootTimeHost, W: Write>(
    args: &ToggleArgs,
    enabled: bool,
    as_json: bool,
    ctx: &AppContext<'_, H>,
    text: Text,
    out: &mut W,
) -> Result<(), CliError> {
    let res = ctx
        .app
        .toggle_startup_item(&args.id, enabled, args.note.clone())?;
    if as_json {
        let payload = serde_json::json!({
            "item": res.item,
            "outcome": res.outcome,
            "baseline": res.baseline,
        });
        write_json(out, &payload)?;
    } else {
        out.write_all(
            render_toggle_result(text, &res.item, &res.outcome, &res.baseline).as_bytes(),
        )?;
    }
    Ok(())
}

fn run_compare_cmd<H: BootTimeHost, W: Write>(
    args: &CompareArgs,
    as_json: bool,
    ctx: &AppContext<'_, H>,
    text: Text,
    out: &mut W,
) -> Result<(), CliError> {
    let cmp = ctx.app.compare_boots(
        args.before.as_deref(),
        args.after.as_deref(),
        args.baseline.as_deref(),
        args.window,
        SyncPolicy::SyncBeforeRead,
    )?;
    if as_json {
        write_json(out, &cmp)?;
    } else {
        out.write_all(render_comparison(text, &cmp).as_bytes())?;
    }
    Ok(())
}

fn run_setup_acl_cmd<H: BootTimeHost, W: Write>(
    args: &SetupAclArgs,
    as_json: bool,
    ctx: &AppContext<'_, H>,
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
        ctx.app.get_acl_status()
    } else if args.restore {
        ctx.app.restore_acl()
    } else {
        ctx.app.grant_acl()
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

fn run_background_cmd<H: BootTimeHost, W: Write>(
    args: &BackgroundArgs,
    as_json: bool,
    ctx: &AppContext<'_, H>,
    lang: Lang,
    out: &mut W,
) -> Result<(), CliError> {
    let action = args.action.unwrap_or(BackgroundAction::Status);
    let is_zh = matches!(lang, Lang::Zh);

    let settings = match action {
        BackgroundAction::Status => ctx.app.get_background_settings()?,
        BackgroundAction::EnableStartup => ctx.app.set_startup_task_enabled(true)?,
        BackgroundAction::DisableStartup => ctx.app.set_startup_task_enabled(false)?,
        BackgroundAction::EnableNotify => ctx.app.set_post_boot_notify_enabled(true)?,
        BackgroundAction::DisableNotify => ctx.app.set_post_boot_notify_enabled(false)?,
        BackgroundAction::EnableHibernateNotify => ctx.app.set_hibernate_notify_enabled(true)?,
        BackgroundAction::DisableHibernateNotify => ctx.app.set_hibernate_notify_enabled(false)?,
        BackgroundAction::RepairIdentity => ctx.app.repair_windows_identity()?,
        BackgroundAction::TestNotify => {
            let lang_tag = if is_zh { "zh-CN" } else { "en-US" };
            let payload = ctx.app.send_test_boot_notification(Some(lang_tag), false)?;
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
    };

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

fn run_update_cmd<H: BootTimeHost, W: Write>(
    args: &UpdateArgs,
    as_json: bool,
    ctx: &AppContext<'_, H>,
    lang: Lang,
    out: &mut W,
) -> Result<(), CliError> {
    let is_zh = matches!(lang, Lang::Zh);
    let edition_override = match args.edition {
        UpdateEditionArg::Auto => None,
        UpdateEditionArg::Full => Some(InstallEdition::FullInstalled),
        UpdateEditionArg::Portable => Some(InstallEdition::FullPortable),
        UpdateEditionArg::Cli => Some(InstallEdition::CliOnly),
    };

    let check = ctx
        .app
        .check_for_updates(false, args.version.as_deref(), edition_override)?;
    let release = check
        .latest
        .clone()
        .ok_or_else(|| CliError::NotFound("no release metadata returned".to_string()))?;
    let current_version = &check.current_version;
    let edition = check.edition;
    let arch = check.arch;
    let asset_name = check.asset_name.clone().unwrap_or_default();
    let needs_apply = args.version.is_some() || check.update_available;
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

    let apply_result =
        ctx.app
            .apply_update_with_progress(false, &release, edition_override, &mut |_| {});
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
