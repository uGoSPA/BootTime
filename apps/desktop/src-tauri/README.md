# BootTime Desktop Shell (Tauri v2)

This directory contains the Rust/Tauri v2 desktop shell (`BootTime.exe`) for BootTime v3.

It is intentionally declared as an independent Cargo package with its own empty `[workspace]` table so the root Rust workspace (`cargo test --workspace`) continues to build and pass on Linux environments without WebKit2GTK system development libraries.

## Prerequisites (Windows)

- Rust stable toolchain (`x86_64-pc-windows-msvc` or `aarch64-pc-windows-msvc`)
- Microsoft Edge WebView2 Runtime (preinstalled on Windows 11 and modern Windows 10)
- Node.js 22+ and `pnpm` (or `npm`)

## Development & Build Commands

Run from `apps/desktop`:

```powershell
# Development (starts Vite dev server + Tauri window)
pnpm install
pnpm tauri dev

# Production NSIS installer build
pnpm tauri build --target x86_64-pc-windows-msvc --bundles nsis
```

If building locally with `npm` instead of `pnpm`, override the frontend commands:

```bash
npx tauri build --target x86_64-pc-windows-msvc --bundles nsis \
  --config '{"build":{"beforeBuildCommand":"npm run build"}}'
```

## Bundling the Sibling CLI (`boottime.exe`)

In keeping with ADR-0001 (dual-binary Windows design), BootTime ships:

- `BootTime.exe` — GUI subsystem desktop application (this crate)
- `boottime.exe` — Console subsystem CLI and read-only `--mcp` stdio server (`crates/boottime-cli`)

`tauri.conf.json` intentionally omits `bundle.externalBin` until a sidecar binary is staged locally so CI builds do not fail on missing files. To include `boottime.exe` inside a local NSIS installer, copy the built binary to `binaries/boottime-<target-triple>.exe` and add `"externalBin": ["binaries/boottime"]` under `bundle` in a local config override.

The `get_mcp_config` IPC command automatically resolves the sibling `boottime.exe` when present next to `BootTime.exe`, and falls back to `"boottime"` (resolved via `PATH`).

## NSIS Installer Hooks

`bundle.windows.nsis.installerHooks` points to `../../../packaging/nsis/installer-hooks.nsh`, which stops running `BootTime`/`boottime` processes on install/upgrade/uninstall, manages User `PATH` safely, optionally prompts to restore Event Log ACLs and remove user data on interactive uninstall, and **never** re-enables Windows startup items disabled by the user.

## Architecture & IPC Commands

- `src/dto.rs` — `snake_case` serde DTOs matching the TypeScript frontend contract verbatim.
- `src/error.rs` — `CommandError` (`thiserror` + string `Serialize` for Tauri promises).
- `src/commands.rs` — Pure, Tauri-free command handlers parameterized by `BootTelemetryHost`, `StartupInventoryHost`, `AclManager`, and `HistoryStore`, with offline unit tests against `InMemoryHost`.
- `src/main.rs` — Thin `#[tauri::command]` async wrappers running blocking telemetry/SQLite calls via `tauri::async_runtime::spawn_blocking` and setting `windows_subsystem = "windows"` in release builds.

Registered IPC commands (13):

1. `get_boot_overview`
2. `list_boots`
3. `get_boot_detail`
4. `compare_boots`
5. `get_slowdown_ranking`
6. `list_startup_items`
7. `toggle_startup_item`
8. `list_change_history`
9. `get_acl_status`
10. `grant_acl`
11. `restore_acl`
12. `get_mcp_config`
13. `export_history_json`

## CI & Verification Status

On Linux VMs without `webkit2gtk-4.1` system libraries, `cargo check` for this crate cannot run locally. Native compilation, WebView2 bundling, and NSIS packaging are verified on `windows-latest` via `.github/workflows/release.yml` (matrix: `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`).
