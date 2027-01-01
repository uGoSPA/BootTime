<div align="center">
  <img src="assets/brand/boottime.svg" width="84" alt="BootTime logo">
  <h1>BootTime</h1>
  <p><b>Windows boot-time analyzer, tiered startup manager, and A/B comparator.</b><br>
  Built with Rust, Tauri, and SQLite — no background daemon required.</p>

  <p><b>English</b> · <a href="README.zh-CN.md">简体中文</a></p>

  <p>
    <a href="https://github.com/uGoSPA/BootTime/releases"><img src="https://img.shields.io/github/v/release/uGoSPA/BootTime?include_prereleases&sort=semver&label=release&color=0067C0" alt="Latest release"></a>
    <a href="https://github.com/uGoSPA/BootTime/actions/workflows/ci.yml"><img src="https://github.com/uGoSPA/BootTime/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20(x64%20%C2%B7%20ARM64)-0078D4" alt="Windows 10 and 11">
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MITNC--1.0-A42E2B" alt="MITNC-1.0 License"></a>
  </p>

  <p>
    <a href="#-features">Features</a> ·
    <a href="#-why-boottime">Compare</a> ·
    <a href="#-install">Install</a> ·
    <a href="#-cli--ai-access-mcp">CLI &amp; MCP</a> ·
    <a href="#-uninstall">Uninstall</a> ·
    <a href="#-build-from-source">Build</a>
  </p>
</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/screenshot-dark.png">
  <img src="docs/images/screenshot-light.png" alt="BootTime v3 Overview &amp; Trends showing BIOS POST time, boot phase waterfall trend with Change Baseline markers, and recurring slowdown ranking">
</picture>

<br>

BootTime reads Windows' built-in event logs on demand, archives boot history into a local SQLite database, and pairs a native Windows 11 Fluent desktop app (`BootTime.exe`) with a lightweight console CLI and standalone read-only MCP server (`boottime.exe`).

## ⚡ Why BootTime

| Capability | BootTime v3 | Task Manager Startup / Generic Tools |
| --- | --- | --- |
| Full phase waterfall (Cold, Fast Startup &amp; Hibernate) | BIOS/UEFI POST + Event 100 cold boot phases + Event 300 / Power-Troubleshooter Fast Startup &amp; Hibernate Resume phases | Not available |
| Cold Boot vs. Fast Startup vs. Hibernate | Detected from `Kernel-Boot` Event 27 and warned automatically before comparing mixed boot types | Not distinguished |
| Startup inventory coverage | 5 high-signal default sources + expandable system tasks, services &amp; advanced autoruns | Partial (`Run` keys / folders only or noisy flat lists) |
| Optimization verification | Automatic **Change Baseline** snapshots &amp; A/B phase delta comparison | Manual guesswork |
| Background footprint | No resident daemon or tray — optional 1-shot post-boot check (toggleable in Settings) | Often requires background helpers |
| Automation &amp; AI | Native CLI (`--json`) + standalone read-only stdio MCP (7 tools) + Agent Skill | GUI only |

## ✨ Features

<table>
<tr>
<td width="50%" valign="top"><b>Boot Phase Waterfall</b><br>Inspect every phase from firmware handoff to desktop-ready and post-boot completion, separating pre-desktop bottlenecks from post-desktop startup activity and flagging Event 101/106 non-startup noise.</td>
<td width="50%" valign="top"><b>A/B Comparison &amp; Change Baselines</b><br>Every startup toggle automatically captures a <b>Change Baseline</b> and inventory snapshot. After rebooting, compare phase deltas and startup diffs across any two boots or before/after windows.</td>
</tr>
<tr>
<td width="50%" valign="top"><b>Tiered Startup Manager</b><br>Default view focuses on 5 high-signal sources (<code>Run / RunOnce / Policies</code>, Startup Folders, MSIX <code>StartupTask</code>, non-system Scheduled Tasks, and third-party Auto/Delayed Services). Toggle one switch to inspect system entries and advanced autoruns.</td>
<td width="50%" valign="top"><b>Desktop GUI + Native CLI</b><br>Dual binaries share one Rust core: <code>BootTime.exe</code> (Fluent WinUI 3 style, Light/Dark/System, <code>en-US</code>/<code>zh-CN</code>, <code>Ctrl+1</code>–<code>5</code>, built-in Updates &amp; What's New) and <code>boottime.exe</code> (clean pipes, edition-aware <code>update</code>, zero console flash).</td>
</tr>
<tr>
<td width="50%" valign="top"><b>Post-Boot &amp; Hibernate Briefing + Windows Settings Integration</b><br>Optional one-shot logon check (<code>BootTime.exe --post-boot</code>) and opt-in Hibernate Resume Scheduled Task (<code>BootTime.exe --post-resume</code>) send native Windows Toasts summarizing duration, phase breakdown, delta vs. previous same-type boot, and top delay (click opens the waterfall). Every toggle shows its parent/child dependency, and BootTime registers its own AUMID &amp; icon for Windows <b>Apps &gt; Startup</b> and <b>System &gt; Notifications</b>.</td>
<td width="50%" valign="top"><b>Read-Only AI Access (MCP) &amp; Clean Uninstall</b><br><code>boottime --mcp</code> serves 7 strictly read-only tools over stdio with automatic path/argument redaction and companion <a href="skills/boottime/SKILL.md">Agent Skill</a>. Uninstalling cleans up BootTime's own 5 HKCU entries and <b>never re-enables</b> startup items you disabled.</td>
</tr>
</table>

## 📦 Install

Download installers directly from [GitHub Releases](https://github.com/uGoSPA/BootTime/releases) (every release includes `SHA256SUMS.txt` for both `x64` and `arm64`):

| Option | Artifact | Notes |
| --- | --- | --- |
| **Desktop Installer (NSIS)** | `BootTime_<ver>_<arch>-setup.exe` | Full `BootTime.exe` + bundled `bin/boottime.exe`, `PATH`, Start Menu, and Apps uninstall entry |
| **Portable Archive** | `BootTime_<ver>_<arch>-portable.zip` | Unzip and run (`BootTime.exe`, `bin/boottime.exe`, `SKILL.md`) with zero registry writes |
| **CLI + MCP Archive** | `BootTime_<ver>_<arch>-cli.zip` | Lightweight `boottime.exe` + `SKILL.md` for terminals and AI agents |

### Full version (Desktop GUI + CLI + MCP)

PowerShell:

```powershell
irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.ps1 | iex
```

Git Bash / MSYS2:

```sh
curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.sh | sh
```

### CLI + MCP only (zero UAC)

PowerShell:

```powershell
irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/cli.ps1 | iex
```

Git Bash / MSYS2:

```sh
curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/cli.sh | sh
```

Every install script strictly verifies `SHA256SUMS.txt` before extracting or running any binary. Set `$env:BOOTTIME_VERSION = 'v3.0.0'` (PowerShell) or `BOOTTIME_VERSION=v3.0.0` (sh) to pin a specific tag.

## 🧹 Uninstall

- **NSIS installer**: open **Settings → Apps → Installed apps → BootTime → Uninstall**. The uninstaller stops running processes, removes binaries, shortcuts, and `PATH` entries, and asks whether to delete local data and restore the Event Log ACL backup.
- **Script install**:

PowerShell:

```powershell
irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/uninstall.ps1 | iex
```

Git Bash / MSYS2:

```sh
curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/uninstall.sh | sh
```

To also restore the Event Log ACL backup and delete `%APPDATA%\BootTime` and `%LOCALAPPDATA%\BootTime`, set `$env:BOOTTIME_PURGE = '1'` (PowerShell) or `BOOTTIME_PURGE=1` (sh) before running the uninstall command.

> [!NOTE]
> Uninstalling BootTime **never** re-enables Windows startup items that you previously disabled.

## 🔐 Event Log Access & Privacy

Windows restricts `Microsoft-Windows-Diagnostics-Performance/Operational` to administrators by default. Startup management works without elevated rights; granting read-only access (`0x1`) once lets the desktop app, CLI, and MCP read boot timings normally:

| Command | Action |
| --- | --- |
| `boottime setup-acl --status` | Check current Event Log read ACL and backup status |
| `boottime setup-acl` | Grant reversible read-only access (`0x1`) and back up the original SDDL |
| `boottime setup-acl --restore` | Restore the original Windows default ACL from backup |

All boot records, slowdowns, startup snapshots, and Change Baselines stay in a local SQLite database. BootTime has no usage telemetry, analytics, or automatic crash reporting. When queried over MCP, paths replace user and host identifiers with `%USERPROFILE%`, `%LOCALAPPDATA%`, `%APPDATA%`, `<user>`, and `<host>`, and command-line arguments are replaced with `<args redacted>`.

## ⌨️ CLI &amp; AI Access (MCP)

Global flags `--json`, `--lang en|zh`, and `--db <path>` apply to every command.

| Command | Purpose |
| --- | --- |
| `boottime` / `-c 5 -a 10` / `-v` | Latest boot summary, recent N boots with average, or verbose Shell-Core &amp; slowdowns |
| `boottime phases [--boot <id>]` | Full Event 100 phase waterfall |
| `boottime startup [--all]` | Default 5-source startup inventory (add `--all` for system &amp; advanced autoruns) |
| `boottime disable <id> [--note "..."]` | Safely disable an item and record a Change Baseline |
| `boottime enable <id>` | Re-enable an item and record a Change Baseline |
| `boottime compare --before <id1> --after <id2>` | Phase delta and startup diff between two boots |
| `boottime compare --baseline <id> --window 3` | Before/after window comparison around a Change Baseline |
| `boottime history [--limit 20]` | List recorded Change Baselines |
| `boottime background [status\|enable-startup\|disable-startup\|enable-notify\|disable-notify\|enable-hibernate-notify\|disable-hibernate-notify\|test-notify\|repair-identity]` | Inspect or configure post-boot startup check, logon/hibernate briefing notifications, and Windows identity |
| `boottime update [--check] [--yes] [--version <tag>]` | Check or apply SHA-256-verified updates matching the installed edition (Full NSIS / Portable / CLI+MCP) |
| `boottime ui` | Launch sibling `BootTime.exe` desktop GUI |
| `boottime --mcp` | Start the standalone read-only stdio JSON-RPC 2.0 MCP server |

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

| Read-only MCP Tool | Purpose |
| --- | --- |
| `get_boot_overview` | Current boot anchor, firmware POST time, latest summary, history stats, and ACL status |
| `list_boots` | Recent boots with `boot_type`, phase totals, degradation flag, and startup app counts |
| `get_boot_detail` | Full phase breakdown, slowdowns, and Shell-Core Run-Key launch attribution |
| `compare_boots` | Phase deltas and startup diffs between two boots or around a Change Baseline |
| `get_slowdown_ranking` | Cross-boot ranking of recurring slowdown items with linked startup entries |
| `list_startup_items` | Tiered startup inventory with state, triggers, publisher, and safety capability |
| `list_change_history` | Recorded Change Baselines from GUI/CLI toggles |

Pair `boottime --mcp` with [skills/boottime/SKILL.md](skills/boottime/SKILL.md) so AI agents follow BootTime's diagnostic workflow (ACL check → `boot_type` check → pre/post-desktop attribution → risk-tiered advice → post-reboot verification).

## 💻 System Requirements

- **OS**: Windows 10 22H2 or Windows 11 (`x64` / `arm64`)
- **Desktop runtime**: Microsoft Edge WebView2 Runtime (preinstalled on Windows 11)
- **CLI / MCP**: Zero external runtime dependencies

## 📚 Architecture & Docs

| Path | Description |
| --- | --- |
| `crates/boottime-core/` | OS-agnostic models, XML parser, attribution, A/B comparison, privacy sanitizer &amp; host traits |
| `crates/boottime-storage/` | WAL-mode SQLite archival history store and versioned migrations |
| `crates/boottime-win/` | Cross-platform helpers plus Windows Event Log, startup inventory &amp; ACL backend |
| `crates/boottime-cli/` | Native `boottime` CLI and standalone read-only stdio `--mcp` server |
| `apps/desktop/` | React 19 + TypeScript + Vite 6 + Tailwind v4 UI (`src-tauri/` holds the Tauri v2 shell) |
| `packaging/nsis/installer-hooks.nsh` | NSIS process stop, `PATH`, ACL restore, and optional data purge hooks |
| `scripts/` | Install/uninstall scripts (`install.{ps1,sh}`, `cli.{ps1,sh}`, `uninstall.{ps1,sh}`) |
| [GLOSSARY.md](GLOSSARY.md) &amp; [docs/adr/](docs/adr/) | Domain terminology and Architecture Decision Records |

## 🔧 Build from Source

Requires Rust stable, Node.js 22+, and `pnpm` (plus Visual Studio C++ Build Tools &amp; WebView2 SDK for the Tauri desktop shell on Windows).

Common developer workflows are wrapped in the root [Makefile](Makefile) (`make help` lists all targets):

```sh
make install-ui     # Install desktop frontend dependencies
make dev-ui         # Start Vite dev server in Demo Mode
make ci             # Run fmt-check, clippy, Rust & UI tests, typecheck, and UI build
make build          # Build release CLI + standalone BootTime.exe
make clean          # Clean Rust & UI build artifacts (keeps node_modules; use distclean to wipe all)
```

Or run commands directly:

Rust workspace checks:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Desktop UI checks (runs in interactive Demo Mode outside Tauri):

```sh
cd apps/desktop
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build
```

- [.github/workflows/ci.yml](.github/workflows/ci.yml) verifies Ubuntu (Rust, shell scripts, frontend) and Windows (Rust, PowerShell scripts, frontend, `src-tauri`).
- [.github/workflows/release.yml](.github/workflows/release.yml) builds `x64`/`arm64` CLI binaries, bundles `boottime.exe` into the NSIS installer, generates `SHA256SUMS.txt`, and publishes tagged `v*` releases.

## 🙏 Acknowledgments

- Built in collaboration with **Google Antigravity**, which assisted with the Rust/Tauri v3 architecture, Windows telemetry &amp; startup inventory adapters, Fluent desktop UI, installer packaging, and automated verification.

## 📄 License

[MIT + NO CLAUDE License (MITNC-1.0)](LICENSE) © 2026 Jiaze Xiao. This is a custom license, not the standard MIT License; it excludes Anthropic, PBC and its affiliates from the license grant and reserves rights against their use of this project.

<div align="center">
<br>
<sub>BootTime · Windows boot-time analyzer &amp; startup manager · © 2026 Jiaze Xiao</sub>
</div>
