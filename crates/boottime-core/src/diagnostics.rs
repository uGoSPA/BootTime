use std::collections::{BTreeMap, HashMap};

use crate::model::{
    BootComparison, BootRecord, ChangeBaseline, PhaseDelta, PhaseWaterfallEntry, SlowdownItem,
    SlowdownKind, SlowdownRankingEntry, StartupInventory, StartupInventoryDiff, StartupItem,
    StartupState,
};
use crate::startup::find_linked_startup_item_id;

/// Builds an ordered phase waterfall for a single boot record, including firmware POST time when
/// available.
pub fn build_phase_waterfall(record: &BootRecord) -> Vec<PhaseWaterfallEntry> {
    let p = &record.phases;
    let mut entries = Vec::new();
    let mut cursor: u64 = 0;

    if let Some(fw) = record.firmware_ms.or(p.firmware_ms) {
        entries.push(PhaseWaterfallEntry {
            phase: "firmware_ms".to_string(),
            label: "Firmware (BIOS/UEFI POST)".to_string(),
            duration_ms: Some(fw),
            start_offset_ms: Some(0),
            is_summary: false,
            is_firmware: true,
        });
    }

    let is_resume_breakdown = p.hiber_read_ms.is_some()
        && p.kernel_init_ms.is_none()
        && p.smss_init_ms.is_none()
        && p.winlogon_init_ms.is_none()
        && p.explorer_init_ms.is_none();

    if let Some(hiber_ms) = p.hiber_read_ms {
        let start_offset = Some(cursor);
        cursor = cursor.saturating_add(hiber_ms);
        entries.push(PhaseWaterfallEntry {
            phase: "hiber_read_ms".to_string(),
            label: "Hibernate image read".to_string(),
            duration_ms: Some(hiber_ms),
            start_offset_ms: start_offset,
            is_summary: false,
            is_firmware: false,
        });
    }

    if is_resume_breakdown {
        let resume_phases = [
            ("driver_init_ms", "Driver init", p.driver_init_ms),
            ("devices_init_ms", "Devices init", p.devices_init_ms),
        ];
        for (phase, label, duration) in resume_phases {
            if let Some(ms) = duration {
                let start_offset = Some(cursor);
                cursor = cursor.saturating_add(ms);
                entries.push(PhaseWaterfallEntry {
                    phase: phase.to_string(),
                    label: label.to_string(),
                    duration_ms: Some(ms),
                    start_offset_ms: start_offset,
                    is_summary: false,
                    is_firmware: false,
                });
            }
        }
    } else {
        let pre_desktop_phases = [
            ("kernel_init_ms", "Kernel init", p.kernel_init_ms),
            ("driver_init_ms", "Driver init", p.driver_init_ms),
            ("devices_init_ms", "Devices init", p.devices_init_ms),
            ("prefetch_init_ms", "Prefetch init", p.prefetch_init_ms),
            ("smss_init_ms", "Session Manager (SMSS)", p.smss_init_ms),
            ("winlogon_init_ms", "Winlogon init", p.winlogon_init_ms),
            ("explorer_init_ms", "Explorer init", p.explorer_init_ms),
            ("shell_startup_ms", "Shell startup", p.shell_startup_ms),
        ];

        for (phase, label, duration) in pre_desktop_phases {
            // Windows 10/11 Event 100 v2 does not emit `BootShellStartupTime`; omit when absent
            // so the waterfall does not show a permanent "Not reported" row on modern Windows.
            if phase == "shell_startup_ms" && duration.is_none() {
                continue;
            }
            let start_offset = duration.map(|_| cursor);
            if let Some(ms) = duration {
                cursor = cursor.saturating_add(ms);
            }
            entries.push(PhaseWaterfallEntry {
                phase: phase.to_string(),
                label: label.to_string(),
                duration_ms: duration,
                start_offset_ms: start_offset,
                is_summary: false,
                is_firmware: false,
            });
        }
    }

    entries.push(PhaseWaterfallEntry {
        phase: "main_path_ms".to_string(),
        label: "To desktop (MainPath)".to_string(),
        duration_ms: Some(p.main_path_ms),
        start_offset_ms: Some(0),
        is_summary: true,
        is_firmware: false,
    });

    if !is_resume_breakdown || p.user_logon_wait_ms > 0 {
        entries.push(PhaseWaterfallEntry {
            phase: "user_logon_wait_ms".to_string(),
            label: "User logon wait".to_string(),
            duration_ms: Some(p.user_logon_wait_ms),
            start_offset_ms: None,
            is_summary: false,
            is_firmware: false,
        });
    }

    if !is_resume_breakdown || p.post_boot_ms > 0 {
        entries.push(PhaseWaterfallEntry {
            phase: "post_boot_ms".to_string(),
            label: "After desktop (PostBoot)".to_string(),
            duration_ms: Some(p.post_boot_ms),
            start_offset_ms: Some(p.main_path_ms),
            is_summary: true,
            is_firmware: false,
        });
    }

    entries.push(PhaseWaterfallEntry {
        phase: "total_ms".to_string(),
        label: "Total OS boot".to_string(),
        duration_ms: Some(p.total_ms),
        start_offset_ms: Some(0),
        is_summary: true,
        is_firmware: false,
    });

    entries
}

/// Computes a cross-boot ranking of slowdown items sorted by descending average degradation,
/// average total time, max degradation, and occurrence count.
pub fn rank_slowdowns(
    slowdowns: &[SlowdownItem],
    total_boots_sampled: usize,
    startup_items: &[StartupItem],
) -> Vec<SlowdownRankingEntry> {
    struct Acc {
        display_name: String,
        kind: SlowdownKind,
        occurrences: usize,
        sum_degradation_ms: u128,
        max_degradation_ms: u64,
        sum_total_ms: u128,
        linked_startup_item_id: Option<String>,
    }

    let mut groups: BTreeMap<String, Acc> = BTreeMap::new();

    for item in slowdowns {
        let base_name = if !item.name.trim().is_empty() {
            item.name.trim().to_ascii_lowercase()
        } else {
            item.display_name.trim().to_ascii_lowercase()
        };
        let key = format!("{:?}:{base_name}", item.kind).to_ascii_lowercase();

        let entry = groups.entry(key).or_insert_with(|| Acc {
            display_name: item.display_name.clone(),
            kind: item.kind,
            occurrences: 0,
            sum_degradation_ms: 0,
            max_degradation_ms: 0,
            sum_total_ms: 0,
            linked_startup_item_id: find_linked_startup_item_id(item, startup_items),
        });

        entry.occurrences += 1;
        entry.sum_degradation_ms += u128::from(item.degradation_ms);
        if item.degradation_ms > entry.max_degradation_ms {
            entry.max_degradation_ms = item.degradation_ms;
        }
        entry.sum_total_ms += u128::from(item.total_ms);
        if entry.linked_startup_item_id.is_none() {
            entry.linked_startup_item_id = find_linked_startup_item_id(item, startup_items);
        }
    }

    let mut ranked: Vec<SlowdownRankingEntry> = groups
        .into_iter()
        .map(|(key, acc)| {
            let count = acc.occurrences as f64;
            SlowdownRankingEntry {
                key,
                display_name: acc.display_name,
                kind: acc.kind,
                occurrences: acc.occurrences,
                total_boots_sampled,
                avg_degradation_ms: acc.sum_degradation_ms as f64 / count,
                max_degradation_ms: acc.max_degradation_ms,
                avg_total_ms: acc.sum_total_ms as f64 / count,
                linked_startup_item_id: acc.linked_startup_item_id,
            }
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.avg_degradation_ms
            .total_cmp(&a.avg_degradation_ms)
            .then_with(|| b.avg_total_ms.total_cmp(&a.avg_total_ms))
            .then_with(|| b.max_degradation_ms.cmp(&a.max_degradation_ms))
            .then_with(|| b.occurrences.cmp(&a.occurrences))
            .then_with(|| {
                a.display_name
                    .to_ascii_lowercase()
                    .cmp(&b.display_name.to_ascii_lowercase())
            })
    });

    ranked
}

/// Computes the diff between two startup inventory snapshots keyed by `StartupItem::id`.
pub fn diff_startup_inventories(
    before: &StartupInventory,
    after: &StartupInventory,
) -> StartupInventoryDiff {
    let before_map: HashMap<&str, &StartupItem> =
        before.items.iter().map(|i| (i.id.as_str(), i)).collect();
    let after_map: HashMap<&str, &StartupItem> =
        after.items.iter().map(|i| (i.id.as_str(), i)).collect();

    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut enabled = Vec::new();
    let mut disabled = Vec::new();
    let mut unchanged_count = 0usize;

    for after_item in &after.items {
        match before_map.get(after_item.id.as_str()) {
            None => added.push(after_item.clone()),
            Some(before_item) => match (before_item.state, after_item.state) {
                (StartupState::Disabled | StartupState::Unknown, StartupState::Enabled) => {
                    enabled.push(after_item.clone());
                }
                (StartupState::Enabled, StartupState::Disabled) => {
                    disabled.push(after_item.clone());
                }
                _ => unchanged_count += 1,
            },
        }
    }

    for before_item in &before.items {
        if !after_map.contains_key(before_item.id.as_str()) {
            removed.push(before_item.clone());
        }
    }

    added.sort_by(|a, b| a.id.cmp(&b.id));
    removed.sort_by(|a, b| a.id.cmp(&b.id));
    enabled.sort_by(|a, b| a.id.cmp(&b.id));
    disabled.sort_by(|a, b| a.id.cmp(&b.id));

    StartupInventoryDiff {
        added,
        removed,
        enabled,
        disabled,
        unchanged_count,
    }
}

/// Compares either a single boot pair (1-vs-1) or multi-boot before/after averages, optionally
/// including a `StartupInventoryDiff`.
pub fn compare_boots(
    before_label: impl Into<String>,
    before_boots: &[BootRecord],
    after_label: impl Into<String>,
    after_boots: &[BootRecord],
    startup_diff: Option<StartupInventoryDiff>,
) -> BootComparison {
    let mut phase_deltas = vec![compute_phase_delta(
        "firmware_ms",
        avg_optional(before_boots, |b| b.firmware_ms.or(b.phases.firmware_ms)),
        avg_optional(after_boots, |b| b.firmware_ms.or(b.phases.firmware_ms)),
    )];

    let before_hiber = avg_optional(before_boots, |b| b.phases.hiber_read_ms);
    let after_hiber = avg_optional(after_boots, |b| b.phases.hiber_read_ms);
    if before_hiber.is_some() || after_hiber.is_some() {
        phase_deltas.push(compute_phase_delta(
            "hiber_read_ms",
            before_hiber,
            after_hiber,
        ));
    }

    phase_deltas.extend([
        compute_phase_delta(
            "kernel_init_ms",
            avg_optional(before_boots, |b| b.phases.kernel_init_ms),
            avg_optional(after_boots, |b| b.phases.kernel_init_ms),
        ),
        compute_phase_delta(
            "driver_init_ms",
            avg_optional(before_boots, |b| b.phases.driver_init_ms),
            avg_optional(after_boots, |b| b.phases.driver_init_ms),
        ),
        compute_phase_delta(
            "devices_init_ms",
            avg_optional(before_boots, |b| b.phases.devices_init_ms),
            avg_optional(after_boots, |b| b.phases.devices_init_ms),
        ),
        compute_phase_delta(
            "prefetch_init_ms",
            avg_optional(before_boots, |b| b.phases.prefetch_init_ms),
            avg_optional(after_boots, |b| b.phases.prefetch_init_ms),
        ),
        compute_phase_delta(
            "smss_init_ms",
            avg_optional(before_boots, |b| b.phases.smss_init_ms),
            avg_optional(after_boots, |b| b.phases.smss_init_ms),
        ),
        compute_phase_delta(
            "winlogon_init_ms",
            avg_optional(before_boots, |b| b.phases.winlogon_init_ms),
            avg_optional(after_boots, |b| b.phases.winlogon_init_ms),
        ),
        compute_phase_delta(
            "explorer_init_ms",
            avg_optional(before_boots, |b| b.phases.explorer_init_ms),
            avg_optional(after_boots, |b| b.phases.explorer_init_ms),
        ),
    ]);

    let before_shell = avg_optional(before_boots, |b| b.phases.shell_startup_ms);
    let after_shell = avg_optional(after_boots, |b| b.phases.shell_startup_ms);
    if before_shell.is_some() || after_shell.is_some() {
        phase_deltas.push(compute_phase_delta(
            "shell_startup_ms",
            before_shell,
            after_shell,
        ));
    }

    phase_deltas.extend([
        compute_phase_delta(
            "main_path_ms",
            avg_required(before_boots, |b| b.phases.main_path_ms),
            avg_required(after_boots, |b| b.phases.main_path_ms),
        ),
        compute_phase_delta(
            "user_logon_wait_ms",
            avg_required(before_boots, |b| b.phases.user_logon_wait_ms),
            avg_required(after_boots, |b| b.phases.user_logon_wait_ms),
        ),
        compute_phase_delta(
            "post_boot_ms",
            avg_required(before_boots, |b| b.phases.post_boot_ms),
            avg_required(after_boots, |b| b.phases.post_boot_ms),
        ),
        compute_phase_delta(
            "total_ms",
            avg_required(before_boots, |b| b.phases.total_ms),
            avg_required(after_boots, |b| b.phases.total_ms),
        ),
    ]);

    BootComparison {
        before_label: before_label.into(),
        after_label: after_label.into(),
        before_boot_count: before_boots.len(),
        after_boot_count: after_boots.len(),
        phase_deltas,
        startup_diff,
    }
}

/// Splits `all_boots` around `baseline.changed_at_utc` and computes the before-vs-after
/// `BootComparison`.
pub fn compare_baseline_window(
    baseline: &ChangeBaseline,
    all_boots: &[BootRecord],
    startup_diff: Option<StartupInventoryDiff>,
) -> BootComparison {
    let before: Vec<BootRecord> = all_boots
        .iter()
        .filter(|b| b.boot_start_utc < baseline.changed_at_utc)
        .cloned()
        .collect();
    let after: Vec<BootRecord> = all_boots
        .iter()
        .filter(|b| b.boot_start_utc >= baseline.changed_at_utc)
        .cloned()
        .collect();

    compare_boots(
        format!("Before {}", baseline.startup_item_name),
        &before,
        format!("After {}", baseline.startup_item_name),
        &after,
        startup_diff,
    )
}

fn avg_required(boots: &[BootRecord], f: impl Fn(&BootRecord) -> u64) -> Option<u64> {
    if boots.is_empty() {
        return None;
    }
    let sum: u128 = boots.iter().map(|b| u128::from(f(b))).sum();
    Some(((sum as f64) / (boots.len() as f64)).round() as u64)
}

fn avg_optional(boots: &[BootRecord], f: impl Fn(&BootRecord) -> Option<u64>) -> Option<u64> {
    let mut sum: u128 = 0;
    let mut count: usize = 0;
    for boot in boots {
        if let Some(v) = f(boot) {
            sum += u128::from(v);
            count += 1;
        }
    }
    if count == 0 {
        None
    } else {
        Some(((sum as f64) / (count as f64)).round() as u64)
    }
}

fn compute_phase_delta(phase: &str, before_ms: Option<u64>, after_ms: Option<u64>) -> PhaseDelta {
    let (delta_ms, delta_pct) = match (before_ms, after_ms) {
        (Some(before), Some(after)) => {
            let delta = (after as i128 - before as i128) as i64;
            let pct = if before > 0 {
                Some((delta as f64 / before as f64) * 100.0)
            } else {
                None
            };
            (delta, pct)
        }
        _ => (0, None),
    };

    PhaseDelta {
        phase: phase.to_string(),
        before_ms,
        after_ms,
        delta_ms,
        delta_pct,
    }
}
