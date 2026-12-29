# ADR-0001: Shared Rust Core, Tauri v2 Desktop GUI, and Dual Windows Binaries

Status: Accepted  
Date: 2026-12-29

## Context and Decision

BootTime v3 replaces the PowerShell 7 v2 core with a shared Rust workspace core (`boottime-core`), a Tauri v2 desktop GUI, and two Windows executables built from that shared core: `boottime.exe` (console subsystem) for the CLI and `--mcp` stdio server, and `BootTime.exe` (GUI subsystem) for the desktop application. This gives every surface identical **Boot Record** parsing, attribution, **Startup Item** correlation, and **Boot Comparison** logic without requiring users to install an external scripting runtime.

## Considered Options

- **GPUI desktop app**: Rejected due to high maintenance cost for custom data visualization, tables, and charts compared to Tauri v2's mature web UI ecosystem.
- **Single merged Windows executable**: Rejected because Windows enforces a single subsystem per PE binary—a console binary flashes a terminal window when launched as a desktop app, while a GUI binary detaches or breaks standard input/output streams needed by CLI pipelines and stdio MCP clients.
- **Keep PowerShell 7 core**: Rejected due to weak native WinRT/COM/SCM access for **Startup Source** inspection and safe toggling, slower startup, and the external PowerShell 7 runtime dependency.

## Consequences

- Zero console window flash when opening `BootTime.exe`, and clean, reliable stdio piping for `boottime.exe --mcp` and shell scripts.
- Release packaging and uninstall hooks manage two executables (`boottime.exe` and `BootTime.exe`) instead of one.
- `boottime-core` remains OS-agnostic and unit-testable on Linux and Windows without Win32 dependencies.
