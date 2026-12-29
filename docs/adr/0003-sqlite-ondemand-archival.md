# ADR-0003: Local SQLite On-Demand Archival and Automatic Change Baselines

Status: Accepted  
Date: 2026-12-29

## Context and Decision

BootTime maintains a local SQLite history database updated incrementally on demand whenever the GUI, CLI, or MCP server runs, and automatically records a **Change Baseline** every time a **Startup Item** is enabled or disabled. This preserves **Boot Records**, **Slowdown Items**, **Shell-Core Snapshots**, and startup-item change history beyond Windows' short rolling event logs without running any background service.

## Considered Options

- **Stateless live event-log reads**: Rejected because `Microsoft-Windows-Shell-Core/Operational` is a 1 MB ring buffer that rolls over in roughly three days on typical systems, erasing older **Logon Anchors** and **Run-Key Events**, and leaves nowhere to store **Change Baselines** for before-and-after **Boot Comparisons**.
- **24/7 background archival daemon**: Rejected because adding a permanent startup process directly contradicts the goal of a boot-time analyzer.

## Consequences

- Historical boot trends, startup-launch attribution, and **Change Baseline** comparisons survive Windows ring-buffer rollover.
- Zero background CPU, disk, or boot-time overhead.
- If a user does not run BootTime (GUI, CLI, or MCP) for longer than a log's retention window, events that rolled off in the interim cannot be recovered retroactively.
