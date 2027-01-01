# ADR-0007: Versioned Lossless History Archive and Conflict-Aware Import

Status: Accepted  
Date: 2027-01-01

## Context and Decision

BootTime archives **Boot Records**, **Slowdown Items**, Run-Key startup attributions, **Startup Item** snapshots, and **Change Baselines** in local SQLite (ADR-0003). Earlier JSON exports lived in the application layer, truncated to 1,000 rows, omitted attributions and historical snapshots, lacked a format version, and had no import path. We introduce a versioned `HistoryArchive` contract (`format_version: 1`) and two-phase transactional import (`plan_import` / `apply_import`) directly inside `boottime-storage`, alongside single-transaction telemetry batch ingestion (`ingest_telemetry_batch`).

The archive contract establishes four durable rules:

1. **Strict superset of legacy exports**: Version 1 retains all fields from unversioned `<= v3.8.0` exports (`exported_at_utc`, `stats`, `boots`, `slowdowns_by_boot`, `baselines`, `latest_startup_snapshot`) while adding `format_version: 1`, `attributions_by_boot`, and the full `startup_snapshots` list without row truncation. Import transparently accepts unversioned v0 exports and rejects unknown future versions (`format_version > 1`).
2. **Exclude machine-local state**: `app_preferences` (UI language, elevation preference, notification dedup cursors, WPN handler priming, and cached ACL/inventory blobs) are excluded so importing an archive from another machine or older backup never corrupts local runtime integration state.
3. **Natural-key conflict detection with idempotent skips**: Identical records are skipped without raising conflicts. Conflicts require the same natural key with differing content: `boot_id` treating a **Boot Record**, its **Slowdown Items**, and its startup attribution as one aggregate unit (preserving local attribution when importing v0 files that omit `attributions_by_boot`), `id` for **Change Baselines**, and `(scanned_at_utc, include_advanced)` for **Startup Item** snapshots (avoiding duplicates because SQLite uses an autoincrement row ID).
4. **Two-phase atomic apply**: `plan_import` validates archive self-consistency (rejecting duplicate keys and orphan slowdowns/attributions) and reports counts and conflicting keys read-only; `apply_import` executes inside a single SQLite `IMMEDIATE` transaction under `ConflictPolicy::{KeepLocal, OverwriteWithImported}`.

## Considered Options

- **Raw SQLite `.db` file backup/restore**: Rejected because copying the database file carries machine-local `app_preferences` and WAL sidecars, cannot merge histories from two machines or periods, and offers no conflict preview before overwriting.
- **Per-table independent conflict resolution for slowdowns and attributions**: Rejected because **Slowdown Items** and Run-Key attribution are subordinate to a single **Boot Record**; mixing local slowdowns with an imported boot record (or vice versa) would produce inconsistent diagnostics.
- **Keep export assembly in `boottime-app`**: Rejected because archive consistency, foreign-key validation, snapshot deduplication, and single-transaction writes belong inside the storage module rather than spread across callers.

## Consequences

- Existing JSON backups exported by BootTime `<= v3.8.0` remain importable without manual migration.
- Re-importing an already-imported archive is strictly idempotent (zero conflicts, zero duplicated snapshots).
- Live telemetry sync commits all **Boot Records**, **Slowdown Items**, and attributions in a single SQLite transaction instead of `1 + 2N` transactions.
- Phase 3 GUI and CLI import workflows (Issue `#9`) sit directly on top of `plan_history_import_*` and `apply_history_import_*` with zero storage logic in presentation layers.
