use std::collections::{BTreeMap, HashMap};

use crate::model::{
    AttributedRunCommand, SlowdownItem, SlowdownKind, StartupInventory, StartupItem, StartupState,
    StartupTier,
};

const KNOWN_EXTENSIONS: &[&str] = &[".exe", ".com", ".bat", ".cmd", ".msc", ".ps1", ".vbs"];

const KNOWN_ENV_VARS: &[(&str, &str)] = &[
    ("%localappdata%", "%LOCALAPPDATA%"),
    ("%appdata%", "%APPDATA%"),
    ("%programfiles(x86)%", "%PROGRAMFILES(X86)%"),
    ("%programfiles%", "%PROGRAMFILES%"),
    ("%programw6432%", "%PROGRAMW6432%"),
    ("%systemroot%", "%SYSTEMROOT%"),
    ("%windir%", "%WINDIR%"),
    ("%userprofile%", "%USERPROFILE%"),
];

/// Splits a Windows command line into its executable path (without surrounding quotes) and optional
/// trailing arguments string.
pub fn split_command_and_args(command: &str) -> (Option<String>, Option<String>) {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return (None, None);
    }

    if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end_quote) = rest.find('"') {
            let exe = rest[..end_quote].trim();
            let args = rest[end_quote + 1..].trim();
            let exe_opt = if exe.is_empty() {
                None
            } else {
                Some(exe.to_string())
            };
            let args_opt = if args.is_empty() {
                None
            } else {
                Some(args.to_string())
            };
            return (exe_opt, args_opt);
        }
        return (Some(rest.trim().to_string()), None);
    }

    // For unquoted paths (which may contain spaces, e.g. `C:\Program Files\App\app.exe --arg`),
    // search for a known executable extension followed by end-of-string or whitespace.
    let lower = trimmed.to_ascii_lowercase();
    let mut best_end: Option<usize> = None;
    for ext in KNOWN_EXTENSIONS {
        let mut search_from = 0;
        while let Some(rel_idx) = lower[search_from..].find(ext) {
            let end_idx = search_from + rel_idx + ext.len();
            let at_boundary = end_idx == lower.len()
                || lower[end_idx..]
                    .chars()
                    .next()
                    .is_some_and(char::is_whitespace);
            if at_boundary && best_end.is_none_or(|cur| end_idx < cur) {
                best_end = Some(end_idx);
                break;
            }
            search_from += rel_idx + 1;
        }
    }

    if let Some(end_idx) = best_end {
        let exe = trimmed[..end_idx].trim();
        let args = trimmed[end_idx..].trim();
        let args_opt = if args.is_empty() {
            None
        } else {
            Some(args.to_string())
        };
        return (Some(exe.to_string()), args_opt);
    }

    // Fallback: first whitespace-delimited token.
    match trimmed.find(char::is_whitespace) {
        Some(idx) => {
            let exe = trimmed[..idx].trim();
            let args = trimmed[idx..].trim();
            let args_opt = if args.is_empty() {
                None
            } else {
                Some(args.to_string())
            };
            (Some(exe.to_string()), args_opt)
        }
        None => (Some(trimmed.to_string()), None),
    }
}

/// Extracts the executable path from a Windows command line while preserving spaces inside quotes
/// or unquoted paths containing known executable extensions.
pub fn extract_executable_path(command: &str) -> Option<String> {
    split_command_and_args(command).0
}

/// Canonicalizes a Windows executable path for case-insensitive matching across sources.
pub fn normalize_executable_key(path: &str) -> String {
    let mut normalized = path.trim().trim_matches('"').replace('/', "\\");
    let lower = normalized.to_ascii_lowercase();
    for (needle, canonical) in KNOWN_ENV_VARS {
        if lower.starts_with(needle) {
            normalized = format!("{}{}", canonical, &normalized[needle.len()..]);
            break;
        }
    }
    normalized.to_ascii_lowercase()
}

/// Returns the lowercase filename (basename) of a Windows or POSIX path.
pub fn executable_basename(path: &str) -> String {
    let trimmed = path.trim().trim_matches('"');
    trimmed
        .rsplit(['\\', '/'])
        .find(|s| !s.is_empty())
        .unwrap_or(trimmed)
        .to_ascii_lowercase()
}

fn strip_exe_suffix(name: &str) -> &str {
    name.strip_suffix(".exe").unwrap_or(name)
}

/// Populates missing `executable_path` values, deduplicates entries, and sorts deterministically.
pub fn normalize_startup_items(items: Vec<StartupItem>) -> Vec<StartupItem> {
    let mut by_key: BTreeMap<String, StartupItem> = BTreeMap::new();

    for mut item in items {
        if item.executable_path.is_none() {
            item.executable_path = extract_executable_path(&item.command);
        }

        let key = if !item.id.trim().is_empty() {
            item.id.to_ascii_lowercase()
        } else {
            let exec_key = item
                .executable_path
                .as_deref()
                .map(normalize_executable_key)
                .unwrap_or_default();
            format!(
                "{:?}:{:?}:{}:{}",
                item.source_kind,
                item.scope,
                item.name.to_ascii_lowercase(),
                exec_key
            )
        };

        if let Some(existing) = by_key.get_mut(&key) {
            merge_startup_item(existing, item);
        } else {
            by_key.insert(key, item);
        }
    }

    let mut out: Vec<StartupItem> = by_key.into_values().collect();
    out.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.source_kind.cmp(&b.source_kind))
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

fn merge_startup_item(existing: &mut StartupItem, candidate: StartupItem) {
    // Prefer Default tier metadata over Advanced when deduplicating identical entries.
    if existing.tier == StartupTier::Advanced && candidate.tier == StartupTier::Default {
        existing.tier = StartupTier::Default;
    }
    if existing.state == StartupState::Unknown && candidate.state != StartupState::Unknown {
        existing.state = candidate.state;
    }
    if existing.executable_path.is_none() {
        existing.executable_path = candidate.executable_path;
    }
    if existing.exists.is_none() {
        existing.exists = candidate.exists;
    }
    if existing.publisher.is_none() {
        existing.publisher = candidate.publisher;
    }
    if existing.description.is_none() {
        existing.description = candidate.description;
    }
    if existing.observed_delay_ms.is_none() {
        existing.observed_delay_ms = candidate.observed_delay_ms;
    }
    if existing.observed_launch_ms.is_none() {
        existing.observed_launch_ms = candidate.observed_launch_ms;
    }
    for trigger in candidate.triggers {
        if !existing.triggers.contains(&trigger) {
            existing.triggers.push(trigger);
        }
    }
}

/// Correlates startup inventory items against observed Shell-Core Run-key launches
/// (`observed_launch_ms` from `launch_duration_ms`) and Diagnostics-Performance Event 101–103
/// slowdowns (`observed_delay_ms` from `degradation_ms`).
///
/// When `attributed_commands` spans multiple boots, pass commands ordered newest-first: the most
/// recent recorded `launch_duration_ms` wins per executable, while an older paired duration can
/// still backfill a newer incomplete event without `launch_duration_ms`.
pub fn correlate_startup_inventory(
    inventory: &mut StartupInventory,
    attributed_commands: &[AttributedRunCommand],
    slowdowns: &[SlowdownItem],
) {
    let mut cmd_by_exec: HashMap<String, &AttributedRunCommand> = HashMap::new();
    let mut cmd_by_raw: HashMap<String, &AttributedRunCommand> = HashMap::new();
    let mut cmd_by_base: HashMap<String, BTreeMap<String, &AttributedRunCommand>> = HashMap::new();

    fn insert_preferring_duration<'a>(
        slot: &mut HashMap<String, &'a AttributedRunCommand>,
        key: String,
        cmd: &'a AttributedRunCommand,
    ) {
        slot.entry(key)
            .and_modify(|existing| {
                if existing.launch_duration_ms.is_none() && cmd.launch_duration_ms.is_some() {
                    *existing = cmd;
                }
            })
            .or_insert(cmd);
    }

    for cmd in attributed_commands {
        insert_preferring_duration(
            &mut cmd_by_raw,
            cmd.command.trim().to_ascii_lowercase(),
            cmd,
        );

        let exe_opt = cmd
            .executable_path
            .clone()
            .or_else(|| extract_executable_path(&cmd.command));
        if let Some(exe) = exe_opt {
            let norm_exe = normalize_executable_key(&exe);
            insert_preferring_duration(&mut cmd_by_exec, norm_exe.clone(), cmd);
            cmd_by_base
                .entry(executable_basename(&exe))
                .or_default()
                .entry(norm_exe)
                .and_modify(|existing| {
                    if existing.launch_duration_ms.is_none() && cmd.launch_duration_ms.is_some() {
                        *existing = cmd;
                    }
                })
                .or_insert(cmd);
        }
    }

    // Track the highest Event 101–103 degradation observed for each matched startup item.
    let mut delay_by_item_id: HashMap<String, u64> = HashMap::new();
    for slowdown in slowdowns {
        if matches!(
            slowdown.kind,
            SlowdownKind::App | SlowdownKind::Driver | SlowdownKind::Service
        ) {
            if let Some(id) = find_linked_startup_item_id(slowdown, &inventory.items) {
                delay_by_item_id
                    .entry(id)
                    .and_modify(|cur| *cur = (*cur).max(slowdown.degradation_ms))
                    .or_insert(slowdown.degradation_ms);
            }
        }
    }

    let apply_correlation = |item: &mut StartupItem| {
        if item.executable_path.is_none() {
            item.executable_path = extract_executable_path(&item.command);
        }

        let matched_cmd = item
            .executable_path
            .as_deref()
            .and_then(|p| cmd_by_exec.get(&normalize_executable_key(p)).copied())
            .or_else(|| {
                cmd_by_raw
                    .get(&item.command.trim().to_ascii_lowercase())
                    .copied()
            })
            .or_else(|| {
                item.executable_path.as_deref().and_then(|p| {
                    let base = executable_basename(p);
                    match cmd_by_base.get(&base) {
                        Some(by_exe) if by_exe.len() == 1 => by_exe.values().next().copied(),
                        _ => None,
                    }
                })
            });

        if let Some(cmd) = matched_cmd {
            if cmd.launch_duration_ms.is_some() {
                item.observed_launch_ms = cmd.launch_duration_ms;
            }
        }
        if let Some(delay_ms) = delay_by_item_id.get(&item.id).copied() {
            item.observed_delay_ms = Some(delay_ms);
        }
    };

    for item in &mut inventory.items {
        apply_correlation(item);
    }
    for source in &mut inventory.sources {
        for item in &mut source.items {
            apply_correlation(item);
        }
    }
}

/// Attempts to link a Diagnostics-Performance slowdown item (especially Events 101–103) to a
/// matching `StartupItem` id.
pub fn find_linked_startup_item_id(
    slowdown: &SlowdownItem,
    items: &[StartupItem],
) -> Option<String> {
    if !matches!(
        slowdown.kind,
        SlowdownKind::App | SlowdownKind::Driver | SlowdownKind::Service
    ) {
        return None;
    }

    let raw_name = slowdown.name.trim();
    if raw_name.is_empty() && slowdown.friendly_name.as_deref().unwrap_or("").is_empty() {
        return None;
    }

    let name_norm = normalize_executable_key(raw_name);
    let name_base = executable_basename(raw_name);
    let name_stem = strip_exe_suffix(&name_base);
    let friendly_lower = slowdown
        .friendly_name
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    // Pass 1: exact normalized executable path match.
    for item in items {
        let item_exe = item
            .executable_path
            .as_deref()
            .map(str::to_string)
            .or_else(|| extract_executable_path(&item.command));
        if let Some(exe) = item_exe {
            if !name_norm.is_empty() && normalize_executable_key(&exe) == name_norm {
                return Some(item.id.clone());
            }
        }
    }

    // Pass 2: basename match (e.g. `discord.exe` == `C:\...\Discord.exe`) or stem match for services.
    for item in items {
        let item_exe = item
            .executable_path
            .as_deref()
            .map(str::to_string)
            .or_else(|| extract_executable_path(&item.command));
        if let Some(exe) = item_exe {
            let item_base = executable_basename(&exe);
            if !name_base.is_empty() && item_base == name_base {
                return Some(item.id.clone());
            }
            let item_stem = strip_exe_suffix(&item_base);
            if !name_stem.is_empty() && item_stem == name_stem {
                return Some(item.id.clone());
            }
        }
    }

    // Pass 3: display / friendly name or item name match.
    for item in items {
        let item_name_lower = item.name.trim().to_ascii_lowercase();
        if !name_stem.is_empty() && item_name_lower == name_stem {
            return Some(item.id.clone());
        }
        if let Some(friendly) = &friendly_lower {
            if item_name_lower == *friendly {
                return Some(item.id.clone());
            }
        }
    }

    None
}
