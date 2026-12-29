use chrono::{DateTime, Duration, Utc};

use crate::model::{
    AttributedRunCommand, AttributionPart, AttributionState, BootRecord, LogonAnchor, ReadStatus,
    RunKeyEvent, ShellCoreSnapshot, StartupAttribution,
};
use crate::startup::extract_executable_path;

/// Timing tolerances for attributing Shell-Core logon anchors and Run-key events to a boot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttributionConfig {
    /// Allowed slack after `desktop + user_logon_wait` for locating the boot logon anchor.
    pub slack: Duration,
    /// Grace window after the main Explorer process's last Run-key event (or after the logon
    /// anchor when Explorer wrote zero Run-key events, e.g. only a 32-bit helper process logged).
    pub grace: Duration,
}

impl Default for AttributionConfig {
    fn default() -> Self {
        Self {
            slack: Duration::seconds(30),
            grace: Duration::seconds(30),
        }
    }
}

/// Resolves which Run-key commands belong to a single boot using the default 30s slack / 30s grace.
pub fn resolve_boot_startup_default(
    record: &BootRecord,
    next_boot_utc: DateTime<Utc>,
    snapshot: &ShellCoreSnapshot,
    user_sid: &str,
) -> StartupAttribution {
    resolve_boot_startup(
        record,
        next_boot_utc,
        snapshot,
        user_sid,
        &AttributionConfig::default(),
    )
}

/// Resolves which Run-key commands belong to one boot, split at desktop appearance.
///
/// Internally sorts anchors and run events ascending by `(time_utc, record_id)` so callers do not
/// need to maintain hidden ordering invariants.
///
/// Fixes the legacy 32-bit helper silent-drop bug: when the main Explorer process recorded zero
/// Run-key events for the boot logon, events written by the same user SID (such as a 32-bit helper
/// process) within `[logon, logon + grace]` and before the next logon or boot are still attributed.
pub fn resolve_boot_startup(
    record: &BootRecord,
    next_boot_utc: DateTime<Utc>,
    snapshot: &ShellCoreSnapshot,
    user_sid: &str,
    config: &AttributionConfig,
) -> StartupAttribution {
    let failed = |state: AttributionState| StartupAttribution {
        pre_desktop: AttributionPart::failed(state),
        post_desktop: AttributionPart::failed(state),
    };

    if snapshot.status != ReadStatus::Ok {
        return failed(AttributionState::LogUnreadable);
    }
    if !record.start_known {
        return failed(AttributionState::NoBootStart);
    }
    let Some(oldest_utc) = snapshot.oldest_utc else {
        return failed(AttributionState::OutOfRange);
    };
    if record.boot_start_utc < oldest_utc {
        return failed(AttributionState::OutOfRange);
    }

    let mut anchors: Vec<&LogonAnchor> = snapshot.anchors.iter().collect();
    anchors.sort_by_key(|a| (a.time_utc, a.record_id));

    let mut run_events: Vec<&RunKeyEvent> = snapshot.run_events.iter().collect();
    run_events.sort_by_key(|e| (e.time_utc, e.record_id));

    let desktop = record.desktop_utc();
    let latest =
        desktop + Duration::milliseconds(record.phases.user_logon_wait_ms as i64) + config.slack;

    let in_boot: Vec<&LogonAnchor> = anchors
        .iter()
        .copied()
        .filter(|a| a.time_utc >= record.boot_start_utc && a.time_utc < next_boot_utc)
        .collect();
    let own: Vec<&LogonAnchor> = in_boot
        .iter()
        .copied()
        .filter(|a| a.time_utc <= latest)
        .collect();

    let pre_desktop = if own.is_empty() {
        AttributionPart::failed(AttributionState::NoSession)
    } else {
        let boot_events: Vec<&RunKeyEvent> = run_events
            .iter()
            .copied()
            .filter(|e| e.time_utc >= record.boot_start_utc && e.time_utc < next_boot_utc)
            .collect();
        AttributionPart {
            state: AttributionState::Ok,
            commands: collect_run_commands(
                &boot_events,
                &boot_events,
                record.boot_start_utc,
                desktop,
                desktop,
            ),
            logon_at_utc: None,
            ambiguous_times: Vec::new(),
            later_logon_count: 0,
        }
    };

    let post_desktop = if own.len() > 1 {
        AttributionPart {
            state: AttributionState::Ambiguous,
            commands: Vec::new(),
            logon_at_utc: None,
            ambiguous_times: own.iter().map(|a| a.time_utc).collect(),
            later_logon_count: 0,
        }
    } else if own.is_empty() {
        if let Some(first_late) = in_boot.first() {
            AttributionPart {
                state: AttributionState::LateOnly,
                commands: Vec::new(),
                logon_at_utc: Some(first_late.time_utc),
                ambiguous_times: Vec::new(),
                later_logon_count: 0,
            }
        } else {
            AttributionPart::failed(AttributionState::NoSession)
        }
    } else if !sid_matches(own[0].user_sid.as_deref(), user_sid) {
        AttributionPart {
            state: AttributionState::OtherUser,
            commands: Vec::new(),
            logon_at_utc: Some(own[0].time_utc),
            ambiguous_times: Vec::new(),
            later_logon_count: 0,
        }
    } else {
        let logon = own[0];
        let mut end = next_boot_utc;
        if let Some(following) = anchors.iter().copied().find(|a| {
            sid_eq_opt(a.user_sid.as_deref(), logon.user_sid.as_deref())
                && a.time_utc > logon.time_utc
        }) {
            if following.time_utc < end {
                end = following.time_utc;
            }
        }

        let mine: Vec<&RunKeyEvent> = run_events
            .iter()
            .copied()
            .filter(|e| {
                sid_eq_opt(e.user_sid.as_deref(), logon.user_sid.as_deref())
                    && e.time_utc >= logon.time_utc
                    && e.time_utc < end
            })
            .collect();

        // If the main Explorer process emitted Run-key events, extend by `grace` past its last
        // event to capture the 32-bit helper process. If the main process emitted zero Run-key
        // events, still allow helper events within `[logon, logon + grace]` (bounded by `end`).
        let last_main = mine
            .iter()
            .copied()
            .rev()
            .find(|e| e.process_id == logon.process_id);
        let cut = match last_main {
            Some(ev) => ev.time_utc + config.grace,
            None => logon.time_utc + config.grace,
        };

        let start_candidates: Vec<&RunKeyEvent> =
            mine.iter().copied().filter(|e| e.time_utc <= cut).collect();

        // Pair 9708 finish events from the full `mine` window (still bounded by PID-reuse `end`)
        // so launches finishing shortly after `cut` retain their measured duration.
        let commands = collect_run_commands(&start_candidates, &mine, desktop, end, desktop);

        AttributionPart {
            state: AttributionState::Ok,
            commands,
            logon_at_utc: Some(logon.time_utc),
            ambiguous_times: Vec::new(),
            later_logon_count: in_boot.len().saturating_sub(1),
        }
    };

    StartupAttribution {
        pre_desktop,
        post_desktop,
    }
}

/// Collects Run-key commands whose Event 9707 start falls inside `[from, to)` and pairs each with
/// the earliest open Event 9708 finish of the same `(process_id, command)` from `finish_events`,
/// even if the 9708 falls after `to`.
pub fn collect_run_commands(
    start_events: &[&RunKeyEvent],
    finish_events: &[&RunKeyEvent],
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    desktop: DateTime<Utc>,
) -> Vec<AttributedRunCommand> {
    let mut commands: Vec<AttributedRunCommand> = Vec::new();

    for ev in start_events {
        if ev.event_id == 9707 && ev.time_utc >= from && ev.time_utc < to {
            commands.push(AttributedRunCommand {
                command: ev.command.clone(),
                executable_path: extract_executable_path(&ev.command),
                process_id: ev.process_id,
                started_utc: ev.time_utc,
                after_desktop_ms: (ev.time_utc - desktop).num_milliseconds(),
                launch_duration_ms: None,
            });
        }
    }

    // Walk finish events in chronological order; pair with the earliest open 9707 that started at
    // or before the 9708 timestamp.
    for ev in finish_events {
        if ev.event_id != 9708 {
            continue;
        }
        if let Some(open) = commands.iter_mut().find(|c| {
            c.process_id == ev.process_id
                && c.command == ev.command
                && c.launch_duration_ms.is_none()
                && ev.time_utc >= c.started_utc
        }) {
            let ms = (ev.time_utc - open.started_utc).num_milliseconds();
            if ms >= 0 {
                open.launch_duration_ms = Some(ms as u64);
            }
        }
    }

    commands
}

fn sid_matches(event_sid: Option<&str>, expected_sid: &str) -> bool {
    event_sid.is_some_and(|s| s.eq_ignore_ascii_case(expected_sid))
}

fn sid_eq_opt(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(sa), Some(sb)) => sa.eq_ignore_ascii_case(sb),
        _ => false,
    }
}
