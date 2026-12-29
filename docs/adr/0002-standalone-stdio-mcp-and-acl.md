# ADR-0002: Standalone Read-Only Stdio MCP and Reversible Event Log ACL

Status: Accepted  
Date: 2026-12-29

## Context and Decision

BootTime exposes AI diagnostics through a standalone, on-demand, read-only stdio MCP server (`boottime --mcp`) rather than a resident daemon, paired with a reversible one-time read-only ACL grant (`0x1` for the current user SID) on `Microsoft-Windows-Diagnostics-Performance/Operational` with SDDL backup and `boottime setup-acl --restore`. Because Windows restricts that log to administrators and system accounts by default, a guided least-privilege read ACL lets non-elevated CLI invocations, MCP clients, and the desktop GUI read **Boot Records** and **Slowdown Items** directly on demand.

## Considered Options

- **Argus-style resident tray plus Named Pipe bridge**: Rejected as unnecessary background memory, IPC complexity, and startup overhead for a tool focused on minimizing boot time.
- **Mandatory administrator elevation**: Rejected because requiring UAC on every CLI run breaks scripting and is incompatible with standard AI MCP clients that spawn stdio servers as the current user.
- **README-only manual `wevtutil` instructions**: Rejected due to poor UX and error risk when users copy SDDL descriptors or forget to back up the original ACL.

## Consequences

- No background process runs between invocations, and MCP clients can launch `boottime --mcp` without elevation.
- Users grant Event Log read access once (via CLI `boottime setup-acl` or GUI one-click prompt) and can revert cleanly to the exact saved SDDL via `boottime setup-acl --restore`.
- MCP remains strictly read-only; mutations stay restricted to explicit user actions in the GUI or CLI.
