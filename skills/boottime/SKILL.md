---
name: boottime
description: Analyze Windows boot performance, slowdowns, startup items, and before/after change baselines using BootTime's read-only MCP server (`boottime --mcp`). Load this skill when a user asks why Windows boots slowly, what launches at startup, which items are safe to disable, or whether a startup change actually improved boot time.
---

# BootTime MCP Analysis

Use BootTime's **read-only** stdio MCP server (`boottime --mcp`) to diagnose Windows boot latency and guide safe, measurable startup tuning. Never fabricate timings or claim to have toggled an item—MCP has no write capabilities.

## Available Read-Only Tools

1. `get_boot_overview` — Current boot info, firmware time, latest boot summary, history coverage, and Event Log read-ACL status.
2. `list_boots` — Recent boot records with `boot_type`, phase timings, degradation flag, and startup app counts.
3. `get_boot_detail` — Full **Boot Phase** breakdown, **Slowdown Items**, and **Shell-Core** startup launch attribution for a specific boot.
4. `compare_boots` — Side-by-side **Boot Phase** deltas and **Startup Item** diffs between two boots or around a **Change Baseline**.
5. `get_slowdown_ranking` — Cross-boot ranking of recurring **Slowdown Items** by average delay/duration and linked startup items when matched.
6. `list_startup_items` — Configured **Startup Items** grouped by **Startup Source** and tier (default vs advanced/system), with state and safety capability.
7. `list_change_history` — Recorded **Change Baselines** from previous enable/disable toggles made in the BootTime GUI or CLI.

## Diagnostic Workflow

### 1. Start with `get_boot_overview`
- Always call `get_boot_overview` first to verify data availability and Event Log read access.
- If the Event Log read ACL is missing or access is denied, **stop guessing**. Instruct the user to grant reversible read-only access once via:
  - CLI: `boottime setup-acl` (reversible later with `boottime setup-acl --restore`), or
  - GUI: the one-click read-access grant prompt in BootTime.
- Do not infer or extrapolate missing boot timings when telemetry is unavailable or out of range.

### 2. Check `boot_type` Before Comparing
- Distinguish **Cold Boot** (`Cold`), **Fast Startup** (`FastStartup`), and **Hibernate Resume** (`Hibernate`), and flag `Unknown` when absent.
- Warn the user against apples-to-oranges comparisons across different boot types—kernel, driver, and hibernate-image resume times behave very differently across those modes. Use `list_boots` to pick matching boot types for baselines.

### 3. Separate Pre-Desktop Bottlenecks from Post-Desktop Startup Items
- Combine `get_slowdown_ranking`, `list_startup_items`, and `get_boot_detail` to locate where time is actually spent:
  - **Pre-desktop** (`MainPathBootTime`): kernel, drivers, devices, policies, session manager, and core system initialization.
  - **Post-desktop** (`BootPostBootTime`): logon **Startup Items** and background settling work.
- **Caveat on Event 101 ("App")**: Windows records no start time for Event 101 slowdown items and may report any busy process active during boot (for example, a Microsoft Defender scan or Windows Search indexing). Never assume an Event 101 app is a configured **Startup Item** unless corroborated by `list_startup_items` or `get_boot_detail` launch events.

### 4. Give Risk-Tiered Recommendations
Group actionable items into three clear tiers:
- **Safe to disable**: optional user-facing apps, chat/media launchers, updaters, tray helpers not tied to hardware or security.
- **Confirm first**: cloud sync clients, OEM utilities, peripheral/companion suites, licensed software agents, or anything the user might rely on daily.
- **Do not disable**: drivers, security/antivirus services, critical hardware or audio helpers, system Scheduled Tasks, Windows system Services, and policy-managed or advanced autorun entries.

Remind the user clearly that **MCP is strictly read-only**. To apply a recommendation, direct them to toggle the item in the BootTime desktop GUI or CLI, which validates safety, requests UAC only when needed, and records a **Change Baseline** automatically.

### 5. Verify Impact After Reboot
- Once the user has applied changes and rebooted, call `list_change_history` to find the **Change Baseline** timestamp/ID, then call `compare_boots` around that baseline (matching `boot_type`).
- Report real milliseconds/seconds saved (or regressed) **per Boot Phase**, not just the total, and note if sample size is small (e.g., 1 boot after the change).

## Privacy Defaults

MCP output is sanitized by default:
- File paths replace user/host identifiers with placeholders: `%USERPROFILE%`, `%LOCALAPPDATA%`, `%APPDATA%`, `<user>`, and `<host>`.
- Command-line arguments are omitted by default to avoid exposing tokens, URLs, or personal file paths.

Keep placeholders intact in explanations unless the user explicitly provides full local paths.
