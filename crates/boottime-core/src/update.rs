//! OS-agnostic update domain models, semver comparison, GitHub Release JSON parsing,
//! fail-closed SHA-256 checksum lookup, install-edition detection, and URL allowlist checks.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// GitHub repository slug hosting BootTime releases.
pub const GITHUB_REPO: &str = "uGoSPA/BootTime";

/// Base GitHub repository URL allowlisted for external browser opening.
pub const GITHUB_REPO_URL: &str = "https://github.com/uGoSPA/BootTime";

/// GitHub Releases HTML page URL.
pub const GITHUB_RELEASES_URL: &str = "https://github.com/uGoSPA/BootTime/releases";

/// GitHub REST API endpoint for the latest published release.
pub const GITHUB_RELEASES_API_LATEST: &str =
    "https://api.github.com/repos/uGoSPA/BootTime/releases/latest";

/// Strict HTTPS prefix required for all release asset downloads.
pub const GITHUB_DOWNLOAD_PREFIX: &str = "https://github.com/uGoSPA/BootTime/releases/download/";

/// Detected BootTime installation layout determining which release artifact to download and how
/// to apply an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallEdition {
    /// Full desktop app installed via NSIS (`BootTime.exe`, `uninstall.exe`, `bin/boottime.exe`).
    FullInstalled,
    /// Full desktop portable ZIP (`BootTime.exe`, `bin/boottime.exe`, no `uninstall.exe`).
    FullPortable,
    /// Standalone CLI + MCP package (`boottime.exe`, no parent `BootTime.exe`).
    CliOnly,
}

impl InstallEdition {
    /// Human-readable label for CLI output.
    pub fn display_label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::FullInstalled, false) => "Full Desktop (NSIS Installer)",
            (Self::FullInstalled, true) => "完整版（NSIS 安装包）",
            (Self::FullPortable, false) => "Full Desktop (Portable ZIP)",
            (Self::FullPortable, true) => "完整版（便携压缩包）",
            (Self::CliOnly, false) => "CLI + MCP only",
            (Self::CliOnly, true) => "仅 CLI + MCP 版",
        }
    }
}

/// Target Windows CPU architecture for release artifacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateArch {
    X64,
    Arm64,
}

impl UpdateArch {
    /// Returns the architecture suffix used in GitHub Release asset filenames.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::X64 => "x64",
            Self::Arm64 => "arm64",
        }
    }

    /// Detects the compile-time target architecture (defaults to `X64` on non-ARM64 dev hosts).
    pub fn current() -> Self {
        if cfg!(target_arch = "aarch64") {
            Self::Arm64
        } else {
            Self::X64
        }
    }
}

/// Single downloadable file attached to a GitHub Release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub download_url: String,
    pub size: u64,
}

/// Parsed metadata for a published GitHub Release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub version: String,
    pub name: String,
    pub body: String,
    pub html_url: String,
    pub published_at: Option<String>,
    pub prerelease: bool,
    pub assets: Vec<ReleaseAsset>,
}

/// Persisted update settings and detected install metadata returned to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateSettings {
    pub current_version: String,
    pub edition: InstallEdition,
    pub arch: UpdateArch,
    pub auto_check_updates: bool,
    pub skipped_version: Option<String>,
    pub last_checked_utc: Option<DateTime<Utc>>,
}

/// Result of checking GitHub Releases against the currently installed version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub edition: InstallEdition,
    pub arch: UpdateArch,
    pub update_available: bool,
    pub is_skipped: bool,
    pub should_notify: bool,
    pub latest: Option<ReleaseInfo>,
    pub asset_name: Option<String>,
    pub checked_at_utc: DateTime<Utc>,
}

/// Fully validated request handed to [`crate::UpdateHost::apply_update`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateApplyRequest {
    pub release: ReleaseInfo,
    pub edition: InstallEdition,
    pub arch: UpdateArch,
    pub asset_name: String,
    pub asset_url: String,
    pub checksums_url: String,
    pub target_dir: PathBuf,
    pub current_pid: u32,
    pub launched_from_gui: bool,
}

/// Outcome returned after downloading, SHA-256 verifying, and launching/scheduling an update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateApplyOutcome {
    pub applied_version: String,
    pub edition: InstallEdition,
    pub asset_name: String,
    pub sha256: String,
    pub requires_restart: bool,
    pub message: String,
}

/// Trims whitespace and removes a single leading `v` or `V` prefix.
pub fn normalize_version(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
        .trim()
        .to_string()
}

/// Parses a `major.minor.patch[-prerelease][+build]` semver string.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64, Option<String>)> {
    let normalized = normalize_version(raw);
    if normalized.is_empty() {
        return None;
    }
    let without_build = normalized.split('+').next()?.trim();
    let (core, pre) = match without_build.split_once('-') {
        Some((c, p)) if !p.trim().is_empty() => (c, Some(p.trim().to_string())),
        Some((c, _)) => (c, None),
        None => (without_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch, pre))
}

fn compare_prerelease(a: Option<&str>, b: Option<&str>) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (None, None) => Ordering::Equal,
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (Some(pa), Some(pb)) => {
            for (ia, ib) in pa.split('.').zip(pb.split('.')) {
                let ord = match (ia.parse::<u64>(), ib.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => ia.cmp(ib),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            pa.split('.').count().cmp(&pb.split('.').count())
        }
    }
}

/// Returns `true` when `candidate` represents a strictly newer semver than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let (Some((cm, cn, cp, cpre)), Some((km, kn, kp, kpre))) =
        (parse_semver(current), parse_semver(candidate))
    else {
        return false;
    };
    let core_ord = (km, kn, kp).cmp(&(cm, cn, cp));
    if core_ord != std::cmp::Ordering::Equal {
        return core_ord == std::cmp::Ordering::Greater;
    }
    compare_prerelease(kpre.as_deref(), cpre.as_deref()) == std::cmp::Ordering::Greater
}

/// Parses a GitHub Releases REST API JSON payload into [`ReleaseInfo`].
pub fn parse_github_release_json(raw_json: &str) -> Result<ReleaseInfo, CoreError> {
    #[derive(Deserialize)]
    struct GhAsset {
        name: String,
        browser_download_url: String,
        #[serde(default)]
        size: u64,
    }

    #[derive(Deserialize)]
    struct GhRelease {
        tag_name: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        html_url: Option<String>,
        #[serde(default)]
        published_at: Option<String>,
        #[serde(default)]
        prerelease: bool,
        #[serde(default)]
        assets: Vec<GhAsset>,
    }

    let parsed: GhRelease = serde_json::from_str(raw_json)
        .map_err(|err| CoreError::Host(format!("failed to parse GitHub release JSON: {err}")))?;

    let tag_name = parsed.tag_name.trim().to_string();
    if tag_name.is_empty() {
        return Err(CoreError::MissingField("tag_name".to_string()));
    }
    let version = normalize_version(&tag_name);
    if version.is_empty() || parse_semver(&version).is_none() {
        return Err(CoreError::InvalidField {
            field: "tag_name".to_string(),
            value: tag_name,
        });
    }

    let name = parsed
        .name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("BootTime {version}"));
    let body = parsed.body.unwrap_or_default().replace("\r\n", "\n");
    let html_url = parsed
        .html_url
        .map(|s| s.trim().to_string())
        .filter(|s| is_allowed_external_url(s))
        .unwrap_or_else(|| format!("{GITHUB_RELEASES_URL}/tag/{tag_name}"));
    let assets = parsed
        .assets
        .into_iter()
        .map(|a| ReleaseAsset {
            name: a.name,
            download_url: a.browser_download_url,
            size: a.size,
        })
        .collect();

    Ok(ReleaseInfo {
        tag_name,
        version,
        name,
        body,
        html_url,
        published_at: parsed.published_at,
        prerelease: parsed.prerelease,
        assets,
    })
}

/// Returns the expected GitHub Release asset filename for `(version, edition, arch)`.
pub fn select_update_asset_name(
    version: &str,
    edition: InstallEdition,
    arch: UpdateArch,
) -> String {
    let ver = normalize_version(version);
    let arch_str = arch.as_str();
    match edition {
        InstallEdition::FullInstalled => format!("BootTime_{ver}_{arch_str}-setup.exe"),
        InstallEdition::FullPortable => format!("BootTime_{ver}_{arch_str}-portable.zip"),
        InstallEdition::CliOnly => format!("BootTime_{ver}_{arch_str}-cli.zip"),
    }
}

/// Fail-closed parser extracting the lowercase SHA-256 hex digest for `asset_name` from a
/// `SHA256SUMS.txt` file.
///
/// Supports optional `*` binary markers and `./` or `.\` path prefixes. Returns an error when
/// no matching entry exists or when conflicting hashes appear for the same asset.
pub fn parse_sha256_sums_for_asset(
    sums_content: &str,
    asset_name: &str,
) -> Result<String, CoreError> {
    let target = asset_name.trim();
    if target.is_empty() {
        return Err(CoreError::InvalidField {
            field: "asset_name".to_string(),
            value: asset_name.to_string(),
        });
    }

    let mut matched: Option<String> = None;
    for raw_line in sums_content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(ws_idx) = line.find(char::is_whitespace) else {
            continue;
        };
        let hash_raw = &line[..ws_idx];
        if hash_raw.len() != 64 || !hash_raw.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let rest = line[ws_idx..].trim_start();
        let file_raw = rest.strip_prefix('*').unwrap_or(rest).trim();
        let file_norm = file_raw
            .strip_prefix("./")
            .or_else(|| file_raw.strip_prefix(r".\"))
            .unwrap_or(file_raw);
        if !file_norm.eq_ignore_ascii_case(target) {
            continue;
        }

        let hash_lc = hash_raw.to_ascii_lowercase();
        if let Some(existing) = &matched {
            if *existing != hash_lc {
                return Err(CoreError::Host(format!(
                    "fail-closed: SHA256SUMS.txt contains conflicting hashes for `{target}`"
                )));
            }
        } else {
            matched = Some(hash_lc);
        }
    }

    matched.ok_or_else(|| {
        CoreError::NotFound(format!(
            "fail-closed: SHA256SUMS.txt does not contain an entry for `{target}`"
        ))
    })
}

/// Resolves the sibling desktop GUI executable (`../BootTime.exe`) from a CLI binary located
/// inside `bin/boottime.exe`. Never checks `dir/BootTime.exe` in the same directory because on
/// Windows NTFS that matches `boottime.exe` itself.
pub fn resolve_gui_exe_from_cli_path(cli_exe: &Path) -> Option<PathBuf> {
    let bin_dir = cli_exe.parent()?;
    let is_bin_dir = bin_dir
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("bin"));
    if !is_bin_dir {
        return None;
    }
    let gui_path = bin_dir.parent()?.join("BootTime.exe");
    gui_path.is_file().then_some(gui_path)
}

/// Detects the installed BootTime edition and its root target directory from the running
/// executable path without ever falling victim to Windows NTFS case-insensitive self-matching.
pub fn detect_install_edition_from_paths(
    exe_path: &Path,
    is_gui_binary: bool,
) -> (InstallEdition, PathBuf) {
    if is_gui_binary {
        let app_dir = exe_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let edition = if app_dir.join("uninstall.exe").is_file() {
            InstallEdition::FullInstalled
        } else {
            InstallEdition::FullPortable
        };
        return (edition, app_dir);
    }

    if let Some(gui_path) = resolve_gui_exe_from_cli_path(exe_path) {
        let app_dir = gui_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let edition = if app_dir.join("uninstall.exe").is_file() {
            InstallEdition::FullInstalled
        } else {
            InstallEdition::FullPortable
        };
        return (edition, app_dir);
    }

    let bin_dir = exe_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    (InstallEdition::CliOnly, bin_dir)
}

/// Computes an [`UpdateCheckResult`] from current version, install edition, fetched release, and
/// skipped version preference.
pub fn evaluate_update_check(
    current_version: &str,
    edition: InstallEdition,
    arch: UpdateArch,
    latest: Option<ReleaseInfo>,
    skipped_version: Option<&str>,
    checked_at_utc: DateTime<Utc>,
) -> UpdateCheckResult {
    let current_norm = normalize_version(current_version);
    let skipped_norm = skipped_version
        .map(normalize_version)
        .filter(|s| !s.is_empty());

    let (update_available, is_skipped, asset_name) = match &latest {
        Some(rel) => {
            let newer = is_newer_version(&current_norm, &rel.version);
            let skipped = newer
                && skipped_norm
                    .as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case(&rel.version));
            let asset = Some(select_update_asset_name(&rel.version, edition, arch));
            (newer, skipped, asset)
        }
        None => (false, false, None),
    };

    UpdateCheckResult {
        current_version: current_norm,
        edition,
        arch,
        update_available,
        is_skipped,
        should_notify: update_available && !is_skipped,
        latest,
        asset_name,
        checked_at_utc,
    }
}

/// Builds and strictly validates an [`UpdateApplyRequest`] against `release.assets` and
/// [`GITHUB_DOWNLOAD_PREFIX`].
pub fn build_update_apply_request(
    release: &ReleaseInfo,
    edition: InstallEdition,
    arch: UpdateArch,
    target_dir: &Path,
    current_pid: u32,
    launched_from_gui: bool,
) -> Result<UpdateApplyRequest, CoreError> {
    let asset_name = select_update_asset_name(&release.version, edition, arch);
    let asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(&asset_name))
        .ok_or_else(|| {
            CoreError::NotFound(format!(
                "release `{}` does not contain `{asset_name}`",
                release.tag_name
            ))
        })?;
    let sums = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .ok_or_else(|| {
            CoreError::NotFound(format!(
                "fail-closed: release `{}` is missing SHA256SUMS.txt",
                release.tag_name
            ))
        })?;

    if !asset.download_url.starts_with(GITHUB_DOWNLOAD_PREFIX) {
        return Err(CoreError::InvalidField {
            field: "asset_url".to_string(),
            value: asset.download_url.clone(),
        });
    }
    if !sums.download_url.starts_with(GITHUB_DOWNLOAD_PREFIX) {
        return Err(CoreError::InvalidField {
            field: "checksums_url".to_string(),
            value: sums.download_url.clone(),
        });
    }

    Ok(UpdateApplyRequest {
        release: release.clone(),
        edition,
        arch,
        asset_name,
        asset_url: asset.download_url.clone(),
        checksums_url: sums.download_url.clone(),
        target_dir: target_dir.to_path_buf(),
        current_pid,
        launched_from_gui,
    })
}

/// Returns `true` only for HTTPS URLs pointing to the official `uGoSPA/BootTime` repository.
pub fn is_allowed_external_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed == GITHUB_REPO_URL {
        return true;
    }
    if let Some(rest) = trimmed.strip_prefix(GITHUB_REPO_URL) {
        return rest.starts_with('/') || rest.starts_with('?') || rest.starts_with('#');
    }
    false
}
