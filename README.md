# BootTime

[中文说明](README.zh-CN.md)

**BootTime v3** is a Windows boot-latency analyzer, tiered startup manager, and before/after comparison tool powered by a shared Rust core, a native `boottime` CLI, a standalone read-only stdio MCP server, and a Tauri v2 desktop app. It reads Windows' built-in event logs and archives boot history on demand in a local SQLite database — **no background daemon or resident tray service required**.

## Highlights

- **Full boot phase waterfall** — breaks down BIOS/UEFI POST plus every Windows Event 100 phase (Kernel, Driver, Devices, Prefetch, SMSS, Winlogon, Explorer, Shell startup, User logon wait, and Post-boot), distinguishing **Cold Boot** from **Fast Startup**.
- **Tiered startup inventory & safe toggling** — default view covers the 5 high-signal sources (`Registry Run / RunOnce / Policies\Explorer\Run`, Startup Folders, MSIX `StartupTask`, non-system Scheduled Tasks, and third-party Auto/Delayed Windows Services) with an expandable toggle for system tasks/services and advanced autoruns (`Winlogon`, `AppInit_DLLs`, `BootExecute`, `IFEO`, `BHO`, Print Monitors, `ShellExecuteHooks`, `Drivers32`, etc.).
- **A/B boot comparison & Change Baselines** — every enable/disable toggle records a **Change Baseline** and startup snapshot automatically, letting you compare phase deltas and inventory diffs across any two boots or before/after windows.
- **Desktop GUI + Native CLI** — dual binary design (`BootTime.exe` desktop GUI + `boottime.exe` console CLI/MCP) keeps terminal pipes, stdio MCP, and GUI startup clean with zero console flash.
- **Standalone read-only MCP & Agent Skill** — `boottime --mcp` exposes 7 read-only JSON-RPC 2.0 tools over stdio with Argus-style path redaction (`%USERPROFILE%`, `%LOCALAPPDATA%`, `<user>`, `<host>`) and redacted command arguments, paired with [skills/boottime/SKILL.md](skills/boottime/SKILL.md).
- **Zero-residue reversible design** — one-time reversible read-only Event Log ACL (`setup-acl` / `--restore`), optional data purge on uninstall, and an explicit safety guarantee that **uninstalling never re-enables startup items you disabled**.

## Contents

- [Installation](#installation)
- [Uninstall](#uninstall)
- [Event Log Read-Only Access](#event-log-read-only-access)
- [Desktop App](#desktop-app)
- [CLI Usage](#cli-usage)
- [MCP Server & Agent Skill](#mcp-server--agent-skill)
- [Development & Architecture](#development--architecture)
- [Release & CI Pipeline](#release--ci-pipeline)
- [Legacy PowerShell v2](#legacy-powershell-v2)
- [License](#license)

## Installation

Every tagged release on [GitHub Releases](https://github.com/uGoSPA/BootTime/releases) ships `SHA256SUMS.txt` alongside three options for Windows `x64` and `arm64`:

| Option | Artifact / Method | Notes |
| --- | --- | --- |
| **Desktop Installer (NSIS)** | `BootTime_<ver>_<arch>-setup.exe` | Installs `BootTime.exe` + bundled `boottime.exe`, adds `PATH`, Start Menu shortcut, and Windows Apps uninstall entry |
| **Portable Archive** | `BootTime_<ver>_<arch>-portable.zip` | Unzip and run (`BootTime.exe`, `boottime.exe`, and `SKILL.md`) with zero registry changes |
| **One-line CLI / MCP install** | `scripts/install.ps1` / `scripts/install.sh` | Zero-UAC install of `boottime.exe` into `%LOCALAPPDATA%\BootTime\bin` + idempotent User `PATH` update; pass `-Full` / `--full` for the desktop installer |

### One-line install (PowerShell)

```powershell
# CLI + MCP only (default, no UAC)
irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.ps1 | iex

# Full desktop installer (verified via SHA256SUMS.txt)
$env:BOOTTIME_INSTALL_FULL = '1'
irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.ps1 | iex
```

### One-line install (Git Bash / MSYS2)

```sh
# CLI + MCP only (default, no UAC)
curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.sh | sh

# Full desktop installer
curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.sh | sh -s -- --full
```

Both scripts strictly verify `SHA256SUMS.txt` before extracting or launching any downloaded binary. Pin a specific tag with `$env:BOOTTIME_VERSION = 'v3.0.0'` (PowerShell) or `BOOTTIME_VERSION=v3.0.0` / `--version v3.0.0` (sh).

## Uninstall

BootTime is designed to leave zero leftover processes, `PATH` entries, or files:

- **NSIS installer**: uninstall from Windows **Settings → Apps → Installed apps**. The uninstaller stops running `BootTime.exe` / `boottime.exe`, removes the install folder, shortcuts, and `PATH` entry, and interactively asks whether to:
  1. Delete local settings, logs, and SQLite history (`%APPDATA%\BootTime`, `%LOCALAPPDATA%\BootTime`).
  2. Restore the original `Diagnostics-Performance/Operational` ACL if BootTime granted read-only access (runs `boottime.exe setup-acl --restore` before deleting data).
- **One-line / script install**:

```powershell
# PowerShell (add -Purge to restore ACL backup and delete local data)
irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/uninstall.ps1 | iex
```

```sh
# Git Bash / MSYS2 (add --purge to restore ACL backup and delete local data)
curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/uninstall.sh | sh -s -- --purge
```

> **Safety guarantee:** Uninstalling BootTime **never** re-enables Windows startup items that you previously disabled.

## Event Log Read-Only Access

Windows restricts `Microsoft-Windows-Diagnostics-Performance/Operational` to administrators by default. Without read permission, startup inventory management still works, while boot timing analysis prompts you to grant reversible read-only access (`0x1`) once:

```powershell
# Check current ACL status
boottime setup-acl --status

# Grant reversible read-only access (requires UAC once; backs up original SDDL)
boottime setup-acl

# Restore original Windows default ACL from backup
boottime setup-acl --restore
```

The desktop app provides the same one-click **Grant Read-Only Access** banner and **Restore Default ACL** control under **Settings & AI Access**.

## Desktop App

Launch `BootTime.exe` (or run `boottime ui` from a terminal). It has 4 focused pages with bilingual (`en-US` / `zh-CN`) and Light / Dark / System theme support:

1. **Overview & Trends** — current boot anchor, BIOS/UEFI POST time, latest total boot, pending-record indicator, interactive stacked trend chart with clickable **Change Baseline** markers, and cross-boot recurring slowdown ranking.
2. **Waterfall & Compare** — full Event 100 phase waterfall with **Cold Boot** / **Fast Startup** badge, Event 101/106 non-startup caveats, and Shell-Core Run-Key launch timeline; **A/B Compare** mode supports comparing any two boots or a **Change Baseline** before/after window with diverging phase delta bars and startup inventory diffs.
3. **Startup Manager** — clean 5-source default view plus a **Show system & advanced autoruns** switch, source coverage status, search/filters, safety capability indicators (`elevation_required`, `read_only`, `system_protected`, `policy_managed`), and reversible toggles that automatically record a **Change Baseline**.
4. **Settings & AI Access** — language/theme preferences, ACL grant/restore controls, SQLite history stats & JSON export, uninstall safety notice, and an Argus-style **AI Access (MCP)** panel with one-click copy buttons for the `mcpServers` JSON config and AI setup prompt.

## CLI Usage

`boottime` preserves the original quick flags and adds structured subcommands (`--json`, `--lang en|zh`, and `--db <path>` work globally):

```powershell
boottime                                # Latest boot summary
boottime -c 5 -a 10                     # Last 5 boots + average of last 10
boottime -v                             # Include Shell-Core launches & slowdowns
boottime phases                         # Full phase waterfall for latest boot
boottime phases --boot <boot-id> --json # Machine-readable phase breakdown
boottime startup                        # Default 5-source startup inventory
boottime startup --all                  # Include system & advanced autoruns
boottime disable <item-id> --note "test" # Safely disable & record Change Baseline
boottime enable <item-id>               # Re-enable & record Change Baseline
boottime compare --before <id1> --after <id2>
boottime compare --baseline <baseline-id> --window 3
boottime history --limit 20             # List recorded Change Baselines
boottime setup-acl --status             # Check Event Log ACL status
boottime ui                             # Open sibling BootTime.exe GUI
```

## MCP Server & Agent Skill

`boottime --mcp` runs a **standalone, strictly read-only** JSON-RPC 2.0 MCP server over stdio (zero background daemon required):

```json
{
  "mcpServers": {
    "boottime": {
      "command": "boottime",
      "args": ["--mcp"]
    }
  }
}
```

### Exposed Read-Only Tools (7)

| Tool | Purpose |
| --- | --- |
| `get_boot_overview` | Current boot info, firmware time, latest boot summary, history stats, and ACL status |
| `list_boots` | Recent boot records with `boot_type`, phase totals, degradation flag, and startup app counts |
| `get_boot_detail` | Full phase breakdown, slowdown items, and Shell-Core Run-Key launch attribution |
| `compare_boots` | Phase deltas and startup inventory diffs between two boots or around a Change Baseline |
| `get_slowdown_ranking` | Cross-boot ranking of recurring slowdown items with linked startup items |
| `list_startup_items` | Tiered startup inventory with state, triggers, publisher, and safety capability |
| `list_change_history` | Recorded Change Baselines from GUI/CLI toggles |

**Privacy defaults:** paths replace user and host identifiers with `%USERPROFILE%`, `%LOCALAPPDATA%`, `%APPDATA%`, `<user>`, and `<host>`, and command-line arguments are omitted (`<args redacted>`).

**Agent Skill:** install or reference [skills/boottime/SKILL.md](skills/boottime/SKILL.md) to give coding agents BootTime's diagnostic workflow (ACL check → `boot_type` check → pre-desktop vs post-desktop attribution & Event 101 caveat → risk-tiered recommendations → post-reboot `compare_boots` verification).

## Development & Architecture

```text
BootTime/
├── Cargo.toml                         Rust workspace root
├── crates/
│   ├── boottime-core/                 OS-agnostic models, XML parser, attribution, diagnostics, privacy, host traits
│   ├── boottime-storage/              WAL-mode SQLite archival history store & migrations
│   ├── boottime-win/                  Cross-platform helpers + Windows EventLog / startup / ACL backend
│   └── boottime-cli/                  Native `boottime` CLI + standalone stdio `--mcp` server
├── apps/desktop/                      React 19 + TypeScript + Vite 6 + Tailwind v4 + Vitest UI
│   └── src-tauri/                     Tauri v2 Windows shell (independent Cargo workspace)
├── packaging/nsis/installer-hooks.nsh NSIS process stop, PATH, ACL restore & purge hooks
├── scripts/                           One-line install/uninstall scripts (ps1 + sh)
├── skills/boottime/SKILL.md           Companion Agent Skill for `boottime --mcp`
├── GLOSSARY.md & docs/adr/            Domain glossary & Architecture Decision Records
└── src/BootTime/, tests/, build.ps1   Legacy PowerShell v2 module (preserved for reference)
```

### Local checks

```sh
# Rust core, storage, win helpers, CLI & MCP
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Shell scripts
sh -n scripts/install.sh scripts/uninstall.sh

# Desktop UI (runs in interactive Demo Mode outside Tauri)
cd apps/desktop
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build
```

## Release & CI Pipeline

- **[.github/workflows/ci.yml](.github/workflows/ci.yml)** runs on every push and PR to `main`:
  - `ubuntu-latest`: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`, `sh -n`/`bash -n`, and desktop `pnpm typecheck`, `pnpm test`, `pnpm build`.
  - `windows-latest`: Rust clippy & tests, PowerShell parser check on `scripts/*.ps1`, desktop `pnpm typecheck` / `pnpm test` / `pnpm build`, and Tauri crate `fmt` / `clippy` / `test`.
- **[.github/workflows/release.yml](.github/workflows/release.yml)** triggers on `v*` tags (and `workflow_dispatch`):
  - Builds Windows `x64` and `arm64` release binaries of `boottime.exe` and stages `boottime.exe` into the Tauri NSIS bundle resources.
  - Packages `BootTime_<ver>_<arch>-cli.zip`, `BootTime_<ver>_<arch>-portable.zip`, and `BootTime_<ver>_<arch>-setup.exe`.
  - Generates `SHA256SUMS.txt` and publishes GitHub Release assets automatically.

## Legacy PowerShell v2

The original PowerShell 7 module remains intact under `src/BootTime/`, `tests/`, and `build.ps1` while BootTime v3 stabilizes. New development and releases target the Rust / Tauri v3 workspace.

## License

[MIT + NO CLAUDE License (MITNC-1.0)](LICENSE) © 2026 Jiaze Xiao. This is a custom license, not the standard MIT License; it excludes Anthropic, PBC and its affiliates from the license grant and reserves rights against their use of this project.
