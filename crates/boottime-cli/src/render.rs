use boottime_core::{
    AclStatus, AttributionPart, AttributionState, BootComparison, BootRecord, ChangeBaseline,
    PhaseWaterfallEntry, SlowdownItem, SlowdownPlacement, StartupAttribution, StartupInventory,
    StartupItem, ToggleOutcome,
};
use chrono::{DateTime, Utc};

use crate::i18n::Text;

/// Computes terminal display width of a single Unicode character, counting CJK/fullwidth glyphs as
/// width 2.
pub fn char_display_width(c: char) -> usize {
    if c.is_ascii() {
        return if c.is_control() { 0 } else { 1 };
    }
    let cp = c as u32;
    if is_wide_codepoint(cp) {
        2
    } else if is_zero_width_codepoint(cp) {
        0
    } else {
        1
    }
}

/// Computes terminal display width of a string, stripping simple ANSI CSI escape sequences.
pub fn display_width(s: &str) -> usize {
    let mut width = 0;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for esc in chars.by_ref() {
                if ('@'..='~').contains(&esc) {
                    break;
                }
            }
            continue;
        }
        width += char_display_width(c);
    }
    width
}

fn is_zero_width_codepoint(cp: u32) -> bool {
    matches!(
        cp,
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200B..=0x200F
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
    )
}

fn is_wide_codepoint(cp: u32) -> bool {
    matches!(
        cp,
        0x1100..=0x115F
            | 0x2329..=0x232A
            | 0x25B6 // ▶ in many CJK terminals renders wide? Keep standard width=1 unless fullwidth.
            | 0x2E80..=0x303E
            | 0x3040..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1F64F
            | 0x1F900..=0x1F9FF
            | 0x20000..=0x2FFFD
            | 0x30000..=0x3FFFD
    ) && cp != 0x25B6
}

fn pad_left(s: &str, target: usize) -> String {
    let w = display_width(s);
    if w >= target {
        s.to_string()
    } else {
        format!("{}{s}", " ".repeat(target - w))
    }
}

fn pad_right(s: &str, target: usize) -> String {
    let w = display_width(s);
    if w >= target {
        s.to_string()
    } else {
        format!("{s}{}", " ".repeat(target - w))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
}

/// Renders a CJK-width-aware table with header, underline separator, and aligned rows.
pub fn render_table(headers: &[String], alignments: &[Align], rows: &[Vec<String>]) -> String {
    let cols = headers.len();
    let mut widths: Vec<usize> = headers.iter().map(|h| display_width(h)).collect();
    for row in rows {
        for (i, cell) in row.iter().enumerate().take(cols) {
            widths[i] = widths[i].max(display_width(cell));
        }
    }

    let mut out = String::new();
    for (i, h) in headers.iter().enumerate() {
        if i > 0 {
            out.push_str("  ");
        }
        let align = alignments.get(i).copied().unwrap_or(Align::Left);
        let cell = match align {
            Align::Left => pad_right(h, widths[i]),
            Align::Right => pad_left(h, widths[i]),
        };
        out.push_str(&cell);
    }
    out.push('\n');

    for (i, w) in widths.iter().enumerate() {
        if i > 0 {
            out.push_str("  ");
        }
        out.push_str(&"-".repeat(*w));
    }
    out.push('\n');

    for row in rows {
        for (i, cell) in row.iter().enumerate().take(cols) {
            if i > 0 {
                out.push_str("  ");
            }
            let align = alignments.get(i).copied().unwrap_or(Align::Left);
            let formatted = match align {
                Align::Left => pad_right(cell, widths[i]),
                Align::Right => pad_left(cell, widths[i]),
            };
            out.push_str(&formatted);
        }
        out.push('\n');
    }

    out.trim_end_matches('\n').to_string()
}

pub fn format_secs(ms: u64) -> String {
    format!("{:.1}", ms as f64 / 1000.0)
}

pub fn format_secs_signed(ms: i64) -> String {
    format!("{:+.1}", ms as f64 / 1000.0)
}

pub fn format_secs_opt(ms: Option<u64>) -> String {
    ms.map(format_secs).unwrap_or_else(|| "-".to_string())
}

pub fn format_dt_short(dt: DateTime<Utc>) -> String {
    dt.format("%Y-%m-%d %H:%M").to_string()
}

pub fn format_dt_full(dt: DateTime<Utc>) -> String {
    dt.format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn format_hms(dt: DateTime<Utc>) -> String {
    dt.format("%H:%M:%S").to_string()
}

fn colorize(s: &str, code: &str, use_color: bool) -> String {
    if use_color {
        format!("\x1b[{code}m{s}\x1b[0m")
    } else {
        s.to_string()
    }
}

pub fn color_enabled() -> bool {
    std::env::var_os("NO_COLOR").is_none()
}

/// Summary row for the legacy root CLI table.
pub struct SummaryRow {
    pub label: String,
    pub boot_type: String,
    pub main_ms: u64,
    pub post_ms: u64,
    pub total_ms: u64,
    pub apps: f64,
    pub is_avg: bool,
}

/// Verbose per-boot details rendered under `-v`.
pub struct VerboseBootDetail {
    pub record: BootRecord,
    pub attribution: Option<StartupAttribution>,
    pub slowdowns: Vec<SlowdownItem>,
    pub shell_oldest_utc: Option<DateTime<Utc>>,
}

#[allow(clippy::too_many_arguments)]
pub fn render_root_summary(
    text: Text,
    use_color: bool,
    last_boot_utc: Option<DateTime<Utc>>,
    firmware_ms: Option<u64>,
    pending: bool,
    too_few: Option<usize>,
    rows: &[SummaryRow],
    verbose_boots: &[VerboseBootDetail],
) -> String {
    let mut lines: Vec<String> = Vec::new();

    if let Some(lb) = last_boot_utc {
        lines.push(text.last_boot(&format_dt_full(lb)));
    }
    if let Some(fw) = firmware_ms {
        lines.push(text.bios_time(fw as f64 / 1000.0));
    }
    if pending {
        lines.push(colorize(text.pending(), "33", use_color));
    }
    if let Some(actual) = too_few {
        lines.push(colorize(&text.too_few(actual), "33", use_color));
    }

    let headers = vec![
        text.col_start().to_string(),
        text.col_type().to_string(),
        text.col_main().to_string(),
        text.col_post().to_string(),
        text.col_total().to_string(),
        text.col_apps().to_string(),
    ];
    let alignments = vec![
        Align::Left,
        Align::Left,
        Align::Right,
        Align::Right,
        Align::Right,
        Align::Right,
    ];
    let table_rows: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            let apps = if r.is_avg {
                format!("{:.1}", r.apps)
            } else {
                format!("{:.0}", r.apps)
            };
            vec![
                r.label.clone(),
                r.boot_type.clone(),
                format_secs(r.main_ms),
                format_secs(r.post_ms),
                format_secs(r.total_ms),
                apps,
            ]
        })
        .collect();

    if !table_rows.is_empty() {
        lines.push(render_table(&headers, &alignments, &table_rows));
    }

    if !verbose_boots.is_empty() {
        for detail in verbose_boots {
            lines.push(String::new());
            let r = &detail.record;
            let header = if r.start_known {
                text.v_header_at(
                    &format_dt_short(r.boot_start_utc),
                    &format_hms(r.desktop_utc()),
                )
            } else {
                text.v_header(&format_dt_short(r.boot_start_utc))
            };
            let badge = text.boot_type_badge(r.boot_type);
            lines.push(colorize(&format!("{header} [{badge}]"), "36", use_color));
            if r.is_degraded {
                lines.push(colorize(
                    &text.degradation_note(r.degradation.as_ref()),
                    "33",
                    use_color,
                ));
            }

            lines.push(colorize(text.pre_title(), "32", use_color));
            lines.push(text.run_title().to_string());
            if let Some(attr) = &detail.attribution {
                render_run_section(
                    &mut lines,
                    text,
                    &attr.pre_desktop,
                    false,
                    detail.shell_oldest_utc,
                );
            } else {
                lines.push(text.no_run_log().to_string());
            }

            let placed_slow: Vec<&SlowdownItem> = detail
                .slowdowns
                .iter()
                .filter(|s| s.placement == SlowdownPlacement::BeforeDesktop)
                .collect();
            lines.push(text.slow_title().to_string());
            render_slow_section(&mut lines, text, &placed_slow);

            lines.push(String::new());
            lines.push(colorize(text.post_title(), "32", use_color));
            if let Some(attr) = &detail.attribution {
                if attr.post_desktop.state == AttributionState::Ok {
                    if let Some(logon) = attr.post_desktop.logon_at_utc {
                        lines.push(text.run_title_at(&format_hms(logon)));
                    } else {
                        lines.push(text.run_title().to_string());
                    }
                } else {
                    lines.push(text.run_title().to_string());
                }
                render_run_section(
                    &mut lines,
                    text,
                    &attr.post_desktop,
                    true,
                    detail.shell_oldest_utc,
                );
            } else {
                lines.push(text.run_title().to_string());
                lines.push(text.no_run_log().to_string());
            }

            let unk_slow: Vec<&SlowdownItem> = detail
                .slowdowns
                .iter()
                .filter(|s| s.placement == SlowdownPlacement::Unknown)
                .collect();
            lines.push(String::new());
            lines.push(colorize(text.unk_title(), "32", use_color));
            lines.push(text.slow_app().to_string());
            render_slow_section(&mut lines, text, &unk_slow);
        }

        lines.push(String::new());
        lines.push(colorize(text.footnote(), "90", use_color));
    }

    lines.join("\n") + "\n"
}

fn render_run_section(
    lines: &mut Vec<String>,
    text: Text,
    part: &AttributionPart,
    after: bool,
    shell_oldest_utc: Option<DateTime<Utc>>,
) {
    match part.state {
        AttributionState::Ok => {
            if part.commands.is_empty() {
                lines.push(if after {
                    text.no_run_post().to_string()
                } else {
                    text.no_run_pre().to_string()
                });
            } else {
                let headers = vec![
                    text.col_cmd().to_string(),
                    text.col_after().to_string(),
                    text.col_took().to_string(),
                ];
                let alignments = vec![Align::Left, Align::Right, Align::Right];
                let rows: Vec<Vec<String>> = part
                    .commands
                    .iter()
                    .map(|c| {
                        vec![
                            c.command.clone(),
                            format_secs_signed(c.after_desktop_ms),
                            format_secs_opt(c.launch_duration_ms),
                        ]
                    })
                    .collect();
                lines.push(render_table(&headers, &alignments, &rows));
            }
            if after && part.later_logon_count > 0 {
                lines.push(text.later_logons(part.later_logon_count));
            }
        }
        AttributionState::LogUnreadable => lines.push(text.no_run_log().to_string()),
        AttributionState::NoBootStart => lines.push(text.no_boot_start().to_string()),
        AttributionState::OutOfRange => {
            if let Some(oldest) = shell_oldest_utc {
                lines.push(text.no_run_old(&format_dt_short(oldest)));
            } else {
                lines.push(text.no_run_log().to_string());
            }
        }
        AttributionState::NoSession => lines.push(text.no_session().to_string()),
        AttributionState::LateOnly => {
            let t = part
                .logon_at_utc
                .map(format_hms)
                .unwrap_or_else(|| "?".to_string());
            lines.push(text.late_only(&t));
        }
        AttributionState::Ambiguous => {
            let times = part
                .ambiguous_times
                .iter()
                .map(|dt| format_hms(*dt))
                .collect::<Vec<_>>()
                .join(text.list_separator());
            lines.push(text.ambiguous(part.ambiguous_times.len(), &times));
        }
        AttributionState::OtherUser => {
            let t = part
                .logon_at_utc
                .map(format_hms)
                .unwrap_or_else(|| "?".to_string());
            lines.push(text.other_user(&t));
        }
    }
}

fn render_slow_section(lines: &mut Vec<String>, text: Text, items: &[&SlowdownItem]) {
    if items.is_empty() {
        lines.push(text.no_slow().to_string());
        return;
    }
    let headers = vec![
        text.col_kind().to_string(),
        text.col_name().to_string(),
        text.col_slow_total().to_string(),
        text.col_delay().to_string(),
    ];
    let alignments = vec![Align::Left, Align::Left, Align::Right, Align::Right];
    let rows: Vec<Vec<String>> = items
        .iter()
        .map(|s| {
            vec![
                text.slowdown_kind(s.kind).to_string(),
                s.display_name.clone(),
                format_secs(s.total_ms),
                format_secs(s.degradation_ms),
            ]
        })
        .collect();
    lines.push(render_table(&headers, &alignments, &rows));
}

pub fn render_phases(
    text: Text,
    use_color: bool,
    record: &BootRecord,
    waterfall: &[PhaseWaterfallEntry],
) -> String {
    let badge = text.boot_type_badge(record.boot_type);
    let header = format!(
        "{} [{}] ({})",
        format_dt_full(record.boot_start_utc),
        badge,
        record.boot_id
    );
    let mut lines = vec![colorize(&header, "36", use_color)];
    if record.is_degraded {
        lines.push(colorize(
            &text.degradation_note(record.degradation.as_ref()),
            "33",
            use_color,
        ));
    }
    let headers = vec![
        "Phase".to_string(),
        "Start (s)".to_string(),
        "Duration (s)".to_string(),
    ];
    let alignments = vec![Align::Left, Align::Right, Align::Right];
    let rows: Vec<Vec<String>> = waterfall
        .iter()
        .map(|entry| {
            let label = text.phase_label(&entry.phase, &entry.label);
            let display = if entry.is_summary {
                format!("= {label}")
            } else if entry.is_firmware {
                format!("* {label}")
            } else {
                format!("  {label}")
            };
            vec![
                display,
                format_secs_opt(entry.start_offset_ms),
                format_secs_opt(entry.duration_ms),
            ]
        })
        .collect();
    lines.push(render_table(&headers, &alignments, &rows));
    lines.join("\n") + "\n"
}

pub fn render_startup_inventory(
    text: Text,
    inventory: &StartupInventory,
    items: &[StartupItem],
) -> String {
    if items.is_empty() {
        return format!("{}\n", text.no_startup_items());
    }
    let headers = vec![
        "ID".to_string(),
        "Name".to_string(),
        "Source".to_string(),
        "State".to_string(),
        "Control".to_string(),
        "Delay (s)".to_string(),
        "Launch (s)".to_string(),
    ];
    let alignments = vec![
        Align::Left,
        Align::Left,
        Align::Left,
        Align::Left,
        Align::Left,
        Align::Right,
        Align::Right,
    ];
    let rows: Vec<Vec<String>> = items
        .iter()
        .map(|item| {
            vec![
                item.id.clone(),
                item.name.clone(),
                text.source_kind(item.source_kind).to_string(),
                text.startup_state(item.state).to_string(),
                text.capability(item.control_capability).to_string(),
                format_secs_opt(item.observed_delay_ms),
                format_secs_opt(item.observed_launch_ms),
            ]
        })
        .collect();
    let mut out = render_table(&headers, &alignments, &rows);
    if !inventory.sources.is_empty() {
        let degraded: Vec<String> = inventory
            .sources
            .iter()
            .filter(|s| s.status != boottime_core::CoverageStatus::Complete)
            .map(|s| format!("{}:{:?}", s.source_id, s.status))
            .collect();
        if !degraded.is_empty() {
            out.push_str(&format!("\nSource coverage notes: {}", degraded.join(", ")));
        }
    }
    format!("{out}\n")
}

pub fn render_toggle_result(
    text: Text,
    item: &StartupItem,
    outcome: &ToggleOutcome,
    baseline: &ChangeBaseline,
) -> String {
    format!(
        "{}: {} -> {} (verified: {})\nBaseline recorded: {}\n",
        item.name,
        text.startup_state(outcome.previous_state),
        text.startup_state(outcome.new_state),
        outcome.verified,
        baseline.id
    )
}

pub fn render_comparison(text: Text, cmp: &BootComparison) -> String {
    let mut lines = vec![format!(
        "{} (n={}) vs {} (n={})",
        cmp.before_label, cmp.before_boot_count, cmp.after_label, cmp.after_boot_count
    )];
    let headers = vec![
        "Phase".to_string(),
        "Before (s)".to_string(),
        "After (s)".to_string(),
        "Delta (s)".to_string(),
        "Delta %".to_string(),
    ];
    let alignments = vec![
        Align::Left,
        Align::Right,
        Align::Right,
        Align::Right,
        Align::Right,
    ];
    let rows: Vec<Vec<String>> = cmp
        .phase_deltas
        .iter()
        .map(|d| {
            let delta = if d.before_ms.is_some() && d.after_ms.is_some() {
                format_secs_signed(d.delta_ms)
            } else {
                "-".to_string()
            };
            let pct = d
                .delta_pct
                .map(|p| format!("{p:+.1}%"))
                .unwrap_or_else(|| "-".to_string());
            vec![
                text.phase_label(&d.phase, &d.phase),
                format_secs_opt(d.before_ms),
                format_secs_opt(d.after_ms),
                delta,
                pct,
            ]
        })
        .collect();
    lines.push(render_table(&headers, &alignments, &rows));

    if let Some(diff) = &cmp.startup_diff {
        lines.push(String::new());
        lines.push(format!(
            "Startup diff: +{} added, -{} removed, {} enabled, {} disabled, {} unchanged",
            diff.added.len(),
            diff.removed.len(),
            diff.enabled.len(),
            diff.disabled.len(),
            diff.unchanged_count
        ));
        for item in &diff.disabled {
            lines.push(format!("  [disabled] {} ({})", item.name, item.id));
        }
        for item in &diff.enabled {
            lines.push(format!("  [enabled]  {} ({})", item.name, item.id));
        }
        for item in &diff.added {
            lines.push(format!("  [added]    {} ({})", item.name, item.id));
        }
        for item in &diff.removed {
            lines.push(format!("  [removed]  {} ({})", item.name, item.id));
        }
    }

    lines.join("\n") + "\n"
}

pub fn render_history(text: Text, baselines: &[ChangeBaseline]) -> String {
    if baselines.is_empty() {
        return format!("{}\n", text.no_history());
    }
    let headers = vec![
        "ID".to_string(),
        "Changed (UTC)".to_string(),
        "Item".to_string(),
        "Change".to_string(),
        "Note".to_string(),
    ];
    let alignments = vec![
        Align::Left,
        Align::Left,
        Align::Left,
        Align::Left,
        Align::Left,
    ];
    let rows: Vec<Vec<String>> = baselines
        .iter()
        .map(|b| {
            vec![
                b.id.clone(),
                format_dt_full(b.changed_at_utc),
                b.startup_item_name.clone(),
                format!(
                    "{} -> {}",
                    text.startup_state(b.previous_state),
                    text.startup_state(b.new_state)
                ),
                b.note.clone().unwrap_or_default(),
            ]
        })
        .collect();
    format!("{}\n", render_table(&headers, &alignments, &rows))
}

pub fn render_acl_status(text: Text, status: &AclStatus) -> String {
    let mut lines = vec![
        format!("Event Log ACL: {}", text.acl_state(status.state)),
        format!("Backup exists: {}", status.backup_exists),
    ];
    if let Some(msg) = &status.message {
        lines.push(format!("Message: {msg}"));
    }
    lines.join("\n") + "\n"
}
