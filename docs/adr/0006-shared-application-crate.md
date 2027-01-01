# ADR-0006: Shared Application Crate (`boottime-app`) in the Root Workspace

Status: Accepted  
Date: 2027-01-01

## Context and Decision

BootTime ships two Windows binaries (`BootTime.exe` desktop GUI and `boottime.exe` CLI/MCP, see ADR-0001) plus one-shot `--post-boot` / `--post-resume` runners (ADR-0005), all orchestrating the same telemetry archival sync, **Startup Item** correlation and toggling, **Change Baseline** recording, **Boot Comparison**, **Slowdown Item** ranking, background settings, export, and update workflows. We introduce a dedicated `crates/boottime-app` crate in the root Cargo workspace exposing a single `BootTimeApp<H>` module that composes `boottime-core` and `boottime-storage` behind the host seam, while keeping `apps/desktop/src-tauri` as a thin independent workspace.

## Considered Options

- **Keep orchestration inside `apps/desktop/src-tauri` and `crates/boottime-cli`**: Rejected because duplicating sync, toggling, comparison, ranking, and background settings across both binaries already caused live behavioral drift (such as CLI toggles omitting cached **Startup Item** inventory updates) and hid ~1,180 lines of orchestration tests from Linux CI.
- **Merge orchestration directly into `boottime-core`**: Rejected because `boottime-core` must remain pure and OS-agnostic with zero SQLite, filesystem, or concurrency dependencies.
- **Add `apps/desktop/src-tauri` to the root Cargo workspace**: Rejected because Tauri pulls in WebKit2GTK system libraries on Linux, which breaks lightweight Ubuntu CI runs of `cargo test --workspace`.

## Consequences

- GUI (`src-tauri`), CLI, MCP, and post-boot/post-resume entry points become thin presentation adapters delegating to one deep `BootTimeApp<H>` interface while preserving their respective wire JSON formats.
- Sync freshness differences between interactive GUI reads (`CacheFirst`) and one-shot CLI/MCP invocations (`SyncBeforeRead`) are modeled explicitly through `SyncPolicy`.
- Full-stack application workflows run against `InMemoryHost` and in-memory SQLite in root `cargo test --workspace` on both Linux and Windows CI without WebKit2GTK.
