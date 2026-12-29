# ADR-0004: Tiered Startup Coverage and Safety Rails

Status: Accepted  
Date: 2026-12-29

## Context and Decision

BootTime organizes **Startup Sources** into two tiers to balance everyday clarity with deep troubleshooting. The default 5-source view surfaces common user-facing launch mechanisms: `Run`/`RunOnce`/`Policies\Explorer\Run` (reconciled with `StartupApproved`), Startup Folders, MSIX `StartupTask`s, non-system Boot/Logon/Time Scheduled Tasks, and third-party Automatic/Delayed Windows Services. A collapsible advanced/system view adds system Scheduled Tasks and Windows Services, Event-triggered tasks, and MangoDisk-style advanced autoruns (Winlogon, `AppInit_DLLs`, `BootExecute`, IFEO, BHO, and Print Monitors). Common default-tier items support safe, reversible toggling (requesting UAC only when scope requires it), whereas advanced, system, protected, and policy-managed items—and all MCP operations—remain strictly read-only. Uninstall **NEVER** auto-re-enables **Startup Items** that the user disabled.

## Considered Options

- **Flat all-sources list with toggles everywhere**: Rejected because surfacing critical OS hooks alongside everyday apps overwhelms users and invites unbootable configurations.
- **Default 5 sources only**: Rejected because power users diagnosing elusive pre-desktop delays or persistence entries still need read-only visibility into advanced/system mechanisms.
- **Re-enable disabled items on uninstall**: Rejected because silently reversing explicit user choices violates user trust and can unexpectedly restore unwanted startup software.

## Consequences

- Typical users get an approachable, safe-to-act-on view while advanced users can inspect deeper persistence points without risking accidental disables.
- Every toggle is reversible and recorded as a **Change Baseline** so impact can be verified after reboot via **Boot Comparison**.
- Uninstalling BootTime leaves the user's startup configuration intact.
