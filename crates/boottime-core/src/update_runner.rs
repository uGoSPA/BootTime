//! OS-agnostic update execution state machine over the [`UpdateTransport`] seam.
//!
//! [`UpdateRunner`] owns all platform-independent security and lifecycle invariants:
//! - GitHub download URL allowlist enforcement and safe artifact filename validation
//! - Staging directory creation, stale staging cleanup, and guaranteed fail-closed cleanup on error
//! - Monotonic [`UpdateProgress`] stage/percentage reporting
//! - Fail-closed SHA-256 verification against `SHA256SUMS.txt`
//! - [`InstallEdition`] dispatch and [`UpdateApplyOutcome`] construction
//!
//! Platform adapters implement only the four-method [`UpdateTransport`] seam (network download,
//! archive extraction, installed-updater handoff, and portable/CLI swapper launch).

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use chrono::Utc;

use crate::error::CoreError;
use crate::sha256::sha256_file;
use crate::update::{
    parse_sha256_sums_for_asset, InstallEdition, UpdateApplyOutcome, UpdateApplyRequest,
    UpdateProgress, UpdateProgressStage, GITHUB_DOWNLOAD_PREFIX,
};

const DEFAULT_STALE_STAGING_AGE: Duration = Duration::from_secs(3600);
const STAGING_DIR_PREFIX: &str = "boottime-update-";

static STAGING_SEQ: AtomicU64 = AtomicU64::new(0);

/// Maps downloaded byte ratio (`0.0..=1.0`) smoothly onto the `10..=85` overall percent band.
pub fn compute_download_stage_percent(downloaded: u64, total: Option<u64>) -> u8 {
    let Some(total_bytes) = total.filter(|&t| t > 0) else {
        return 10;
    };
    let ratio = (downloaded.min(total_bytes) as f64) / (total_bytes as f64);
    let pct = 10.0 + (ratio * 75.0).round();
    pct.clamp(10.0, 85.0) as u8
}

/// Platform adapter seam for [`UpdateRunner`].
///
/// Implementations handle only OS-specific I/O and process handoff; URL allowlist validation,
/// staging directory lifecycle, fail-closed SHA-256 verification, cleanup on failure, and
/// monotonic progress reporting are enforced by [`UpdateRunner`].
pub trait UpdateTransport {
    /// Downloads `url` to `dest`, optionally invoking `on_bytes(downloaded, total)` during
    /// streaming transfers.
    fn download_file(
        &self,
        url: &str,
        dest: &Path,
        on_bytes: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<(), CoreError>;

    /// Extracts a downloaded portable or CLI archive to `extract_dir` and validates that the
    /// expected binaries for `edition` are present.
    fn extract_and_verify_archive(
        &self,
        edition: InstallEdition,
        archive_path: &Path,
        extract_dir: &Path,
    ) -> Result<(), CoreError>;

    /// Launches the verified installer for [`InstallEdition::FullInstalled`].
    ///
    /// Keeping installer handoff behind this seam isolates the verified update state machine from
    /// installer UI technology (e.g. NSIS vs custom Argus-style updater).
    fn launch_installed_updater(
        &self,
        installer_path: &Path,
        request: &UpdateApplyRequest,
    ) -> Result<(), CoreError>;

    /// Launches the detached swapper that replaces portable or CLI binaries after the parent
    /// process exits and cleans up `temp_dir`.
    fn launch_portable_swapper(
        &self,
        asset_path: &Path,
        extract_dir: &Path,
        temp_dir: &Path,
        request: &UpdateApplyRequest,
    ) -> Result<(), CoreError>;
}

/// Deep module orchestrating verified release downloads, SHA-256 checking, staging cleanup, and
/// edition-aware handoff over an [`UpdateTransport`] adapter.
#[derive(Debug, Clone)]
pub struct UpdateRunner<T> {
    transport: T,
    staging_root: PathBuf,
    stale_age: Duration,
}

impl<T: UpdateTransport> UpdateRunner<T> {
    /// Creates an [`UpdateRunner`] that stages artifacts under `std::env::temp_dir()` and prunes
    /// stale `boottime-update-*` staging directories older than 1 hour.
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            staging_root: std::env::temp_dir(),
            stale_age: DEFAULT_STALE_STAGING_AGE,
        }
    }

    /// Overrides the staging root directory (useful for isolated tests).
    pub fn with_staging_root(mut self, root: PathBuf) -> Self {
        self.staging_root = root;
        self
    }

    /// Overrides the age threshold used to prune stale `boottime-update-*` directories.
    pub fn with_stale_age(mut self, max_age: Duration) -> Self {
        self.stale_age = max_age;
        self
    }

    /// Runs the verified update workflow without progress callbacks.
    pub fn apply(&self, request: &UpdateApplyRequest) -> Result<UpdateApplyOutcome, CoreError> {
        let mut noop = |_progress: UpdateProgress| {};
        self.apply_with_progress(request, &mut noop)
    }

    /// Runs the verified update workflow while emitting monotonic [`UpdateProgress`] updates.
    pub fn apply_with_progress(
        &self,
        request: &UpdateApplyRequest,
        on_progress: &mut dyn FnMut(UpdateProgress),
    ) -> Result<UpdateApplyOutcome, CoreError> {
        let known_total_bytes = request
            .release
            .assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(&request.asset_name))
            .map(|a| a.size)
            .filter(|&s| s > 0);

        let emit = |cb: &mut dyn FnMut(UpdateProgress),
                    stage: UpdateProgressStage,
                    percent: Option<u8>,
                    downloaded_bytes: u64,
                    total_bytes: Option<u64>| {
            cb(UpdateProgress {
                stage,
                percent,
                downloaded_bytes,
                total_bytes,
                asset_name: request.asset_name.clone(),
            });
        };

        emit(
            on_progress,
            UpdateProgressStage::Preparing,
            Some(3),
            0,
            known_total_bytes,
        );
        cleanup_stale_staging_dirs(&self.staging_root, self.stale_age);

        validate_request(request)?;

        let seq = STAGING_SEQ.fetch_add(1, Ordering::Relaxed);
        let temp_dir = self.staging_root.join(format!(
            "{STAGING_DIR_PREFIX}{}-{}-{seq}",
            std::process::id(),
            Utc::now().timestamp_millis()
        ));
        fs::create_dir_all(&temp_dir)
            .map_err(|err| CoreError::Host(format!("failed to create update temp dir: {err}")))?;

        let mut staging_guard = StagingDirGuard::new(temp_dir);
        let sums_path = staging_guard.path().join("SHA256SUMS.txt");
        let asset_path = staging_guard.path().join(&request.asset_name);

        emit(
            on_progress,
            UpdateProgressStage::DownloadingChecksums,
            Some(6),
            0,
            known_total_bytes,
        );

        let mut ignore_checksum_progress = |_dl: u64, _total: Option<u64>| {};
        self.transport.download_file(
            &request.checksums_url,
            &sums_path,
            &mut ignore_checksum_progress,
        )?;

        emit(
            on_progress,
            UpdateProgressStage::DownloadingAsset,
            Some(10),
            0,
            known_total_bytes,
        );

        let mut last_downloaded: u64 = 0;
        let mut observed_total: Option<u64> = known_total_bytes;
        let mut max_download_pct: u8 = 10;

        {
            let mut handle_bytes = |dl: u64, maybe_total: Option<u64>| {
                last_downloaded = dl;
                let total = maybe_total.or(known_total_bytes);
                observed_total = total;
                let pct = compute_download_stage_percent(dl, total).max(max_download_pct);
                max_download_pct = pct;
                emit(
                    on_progress,
                    UpdateProgressStage::DownloadingAsset,
                    Some(pct),
                    dl,
                    total,
                );
            };
            self.transport
                .download_file(&request.asset_url, &asset_path, &mut handle_bytes)?;
        }

        emit(
            on_progress,
            UpdateProgressStage::VerifyingChecksum,
            Some(90),
            last_downloaded,
            observed_total,
        );

        let actual_hash = sha256_file(&asset_path).map_err(|err| {
            CoreError::Host(format!(
                "fail-closed: could not compute SHA-256 for `{}`: {err}",
                request.asset_name
            ))
        })?;

        let sums_content = fs::read_to_string(&sums_path).map_err(|err| {
            CoreError::Host(format!("fail-closed: could not read SHA256SUMS.txt: {err}"))
        })?;

        let expected_hash = parse_sha256_sums_for_asset(&sums_content, &request.asset_name)?;
        if actual_hash != expected_hash {
            return Err(CoreError::Host(format!(
                "fail-closed: SHA-256 mismatch for `{}` (expected {expected_hash}, got {actual_hash})",
                request.asset_name
            )));
        }

        if request.edition == InstallEdition::FullInstalled {
            emit(
                on_progress,
                UpdateProgressStage::Launching,
                Some(97),
                last_downloaded,
                observed_total,
            );

            self.transport
                .launch_installed_updater(&asset_path, request)?;

            // Installer runs asynchronously after return and owns the staged executable.
            staging_guard.disarm();

            emit(
                on_progress,
                UpdateProgressStage::Completed,
                Some(100),
                last_downloaded,
                observed_total,
            );

            let message = if request.launched_from_gui {
                format!(
                    "Verified {} and started one-click in-place update to v{}. BootTime will restart automatically.",
                    request.asset_name, request.release.version
                )
            } else {
                format!(
                    "Verified {} and launched one-click in-place updater for v{} (progress window auto-closes in a few seconds).",
                    request.asset_name, request.release.version
                )
            };

            return Ok(UpdateApplyOutcome {
                applied_version: request.release.version.clone(),
                edition: request.edition,
                asset_name: request.asset_name.clone(),
                sha256: expected_hash,
                requires_restart: true,
                message,
            });
        }

        let extract_dir = staging_guard.path().join("extracted");
        emit(
            on_progress,
            UpdateProgressStage::Extracting,
            Some(94),
            last_downloaded,
            observed_total,
        );

        self.transport
            .extract_and_verify_archive(request.edition, &asset_path, &extract_dir)?;

        emit(
            on_progress,
            UpdateProgressStage::Launching,
            Some(97),
            last_downloaded,
            observed_total,
        );

        self.transport.launch_portable_swapper(
            &asset_path,
            &extract_dir,
            staging_guard.path(),
            request,
        )?;

        // Swapper runs detached after return and removes `temp_dir` in its finally block.
        staging_guard.disarm();

        emit(
            on_progress,
            UpdateProgressStage::Completed,
            Some(100),
            last_downloaded,
            observed_total,
        );

        let message = match request.edition {
            InstallEdition::FullPortable => format!(
                "Verified {} and scheduled portable in-place update to v{}.",
                request.asset_name, request.release.version
            ),
            InstallEdition::CliOnly => format!(
                "Verified {} and scheduled CLI + MCP update to v{}.",
                request.asset_name, request.release.version
            ),
            InstallEdition::FullInstalled => format!(
                "Verified {} and launched installer for v{}.",
                request.asset_name, request.release.version
            ),
        };

        Ok(UpdateApplyOutcome {
            applied_version: request.release.version.clone(),
            edition: request.edition,
            asset_name: request.asset_name.clone(),
            sha256: expected_hash,
            requires_restart: true,
            message,
        })
    }
}

fn validate_request(request: &UpdateApplyRequest) -> Result<(), CoreError> {
    if !request.asset_url.starts_with(GITHUB_DOWNLOAD_PREFIX) {
        return Err(CoreError::InvalidField {
            field: "asset_url".to_string(),
            value: request.asset_url.clone(),
        });
    }
    if !request.checksums_url.starts_with(GITHUB_DOWNLOAD_PREFIX) {
        return Err(CoreError::InvalidField {
            field: "checksums_url".to_string(),
            value: request.checksums_url.clone(),
        });
    }
    let valid_asset_name = !request.asset_name.is_empty()
        && !request.asset_name.contains('/')
        && !request.asset_name.contains('\\')
        && request.asset_name != "."
        && request.asset_name != ".."
        && Path::new(&request.asset_name).file_name() == Some(OsStr::new(&request.asset_name));
    if !valid_asset_name {
        return Err(CoreError::InvalidField {
            field: "asset_name".to_string(),
            value: request.asset_name.clone(),
        });
    }
    Ok(())
}

fn cleanup_stale_staging_dirs(root: &Path, max_age: Duration) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.starts_with(STAGING_DIR_PREFIX) {
            continue;
        }
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|mtime| now.duration_since(mtime).ok())
            .is_some_and(|age| age >= max_age);
        if stale {
            let _ = fs::remove_dir_all(&path);
        }
    }
}

struct StagingDirGuard {
    path: PathBuf,
    armed: bool,
}

impl StagingDirGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for StagingDirGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}
