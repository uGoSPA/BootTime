//! OS-agnostic update domain models, semver comparison, GitHub Release JSON parsing,
//! fail-closed SHA-256 checksum lookup, install-edition detection, and URL allowlist checks.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::locale::{Locale, SUPPORTED_LOCALES};

/// GitHub repository slug hosting BootTime releases.
pub const GITHUB_REPO: &str = "uGoSPA/BootTime";

/// Base GitHub repository URL allowlisted for external browser opening.
pub const GITHUB_REPO_URL: &str = "https://github.com/uGoSPA/BootTime";

/// GitHub Releases HTML page URL.
pub const GITHUB_RELEASES_URL: &str = "https://github.com/uGoSPA/BootTime/releases";

/// GitHub REST API endpoint for the latest published release.
pub const GITHUB_RELEASES_API_LATEST: &str =
    "https://api.github.com/repos/uGoSPA/BootTime/releases/latest";

/// GitHub REST API endpoint for listing recent published releases (including pre-releases).
pub const GITHUB_RELEASES_API_LIST: &str =
    "https://api.github.com/repos/uGoSPA/BootTime/releases?per_page=20";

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
    pub fn display_label(self, locale: Locale) -> &'static str {
        match (self, locale) {
            (Self::FullInstalled, Locale::EnUs) => "Full Desktop (NSIS Installer)",
            (Self::FullInstalled, Locale::ZhCn) => "完整版（NSIS 安装包）",
            (Self::FullPortable, Locale::EnUs) => "Full Desktop (Portable ZIP)",
            (Self::FullPortable, Locale::ZhCn) => "完整版（便携压缩包）",
            (Self::CliOnly, Locale::EnUs) => "CLI + MCP only",
            (Self::CliOnly, Locale::ZhCn) => "仅 CLI + MCP 版",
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
    #[serde(default)]
    pub localized_notes: BTreeMap<String, String>,
    pub html_url: String,
    pub published_at: Option<String>,
    pub prerelease: bool,
    pub assets: Vec<ReleaseAsset>,
}

impl ReleaseInfo {
    /// Returns localized release notes for `locale`, checking pre-parsed [`Self::localized_notes`]
    /// along [`Locale::fallback_chain`] before falling back to on-demand markdown filtering.
    pub fn localized_notes_for(&self, locale: Locale) -> String {
        for candidate in locale.fallback_chain() {
            if let Some(notes) = self.localized_notes.get(candidate.code()) {
                if !notes.trim().is_empty() {
                    return notes.clone();
                }
            }
        }
        select_localized_release_notes(&self.body, locale)
    }
}

/// Persisted update settings and detected install metadata returned to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateSettings {
    pub current_version: String,
    pub edition: InstallEdition,
    pub arch: UpdateArch,
    pub auto_check_updates: bool,
    #[serde(default)]
    pub include_prereleases: bool,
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

/// Ordered stages reported during an in-app update download and install handoff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateProgressStage {
    Preparing,
    DownloadingChecksums,
    DownloadingAsset,
    VerifyingChecksum,
    Extracting,
    Launching,
    Completed,
}

/// Real-time progress snapshot emitted during [`crate::UpdateHost::apply_update_with_progress`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateProgress {
    pub stage: UpdateProgressStage,
    pub percent: Option<u8>,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub asset_name: String,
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
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

fn parse_gh_release_item(parsed: GhRelease) -> Result<ReleaseInfo, CoreError> {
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
    let localized_notes = extract_localized_release_notes(&body);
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
        localized_notes,
        html_url,
        published_at: parsed.published_at,
        prerelease: parsed.prerelease,
        assets,
    })
}

/// Parses a GitHub Releases REST API JSON payload into [`ReleaseInfo`].
pub fn parse_github_release_json(raw_json: &str) -> Result<ReleaseInfo, CoreError> {
    let parsed: GhRelease = serde_json::from_str(raw_json)
        .map_err(|err| CoreError::Host(format!("failed to parse GitHub release JSON: {err}")))?;
    parse_gh_release_item(parsed)
}

/// Parses a GitHub Releases list payload (`/releases?per_page=20`) and selects the highest
/// SemVer non-draft release, optionally including pre-release / beta builds.
pub fn parse_github_releases_list_json(
    raw_json: &str,
    include_prereleases: bool,
) -> Result<ReleaseInfo, CoreError> {
    let items: Vec<GhRelease> = serde_json::from_str(raw_json).map_err(|err| {
        CoreError::Host(format!("failed to parse GitHub releases list JSON: {err}"))
    })?;

    let mut best: Option<ReleaseInfo> = None;
    for item in items {
        if item.draft || (!include_prereleases && item.prerelease) {
            continue;
        }
        let Ok(candidate) = parse_gh_release_item(item) else {
            continue;
        };
        match &best {
            Some(current) if !is_newer_version(&current.version, &candidate.version) => {}
            _ => best = Some(candidate),
        }
    }

    best.ok_or_else(|| CoreError::NotFound("no matching GitHub release found".to_string()))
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoteSectionKind {
    Preamble,
    Meta,
    Localized(Locale),
}

#[derive(Debug, Clone)]
struct NoteSection {
    kind: NoteSectionKind,
    heading_line: Option<String>,
    heading_title: Option<String>,
    body: String,
}

fn parse_markdown_heading(line: &str) -> Option<(usize, &str)> {
    let trimmed = line.trim_start();
    let level = trimmed.bytes().take_while(|&b| b == b'#').count();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = &trimmed[level..];
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some((level, rest.trim()))
}

fn is_changelog_footer_line(line: &str) -> bool {
    let lower = line.trim().to_ascii_lowercase();
    lower.starts_with("**full changelog**:") || lower.starts_with("full changelog:")
}

fn strip_changelog_footer(body: &str) -> String {
    let lines: Vec<&str> = body.lines().collect();
    let filtered: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| !is_changelog_footer_line(line))
        .collect();
    let joined = filtered.join("\n").trim().to_string();
    if !joined.is_empty() {
        joined
    } else {
        body.trim().to_string()
    }
}

fn classify_note_heading(title: &str) -> NoteSectionKind {
    let trimmed = title.trim();
    let lower = trimmed.to_ascii_lowercase();
    let is_meta = [
        "assets",
        "verification",
        "checksum",
        "checksums",
        "sha256",
        "downloads",
        "artifacts",
        "download",
        "files",
    ]
    .iter()
    .any(|kw| lower == *kw || lower.starts_with(&format!("{kw} ")))
        || trimmed.contains("发布产物")
        || trimmed.contains("校验")
        || trimmed.contains("下载文件")
        || trimmed == "产物"
        || trimmed == "下载";
    if is_meta {
        return NoteSectionKind::Meta;
    }

    let has_cjk = trimmed
        .chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch));
    let matches_zh_cn = has_cjk
        || lower.contains("chinese")
        || lower.contains("zh-cn")
        || lower.contains("zh_cn")
        || lower.contains("(zh)")
        || lower == "zh";
    if matches_zh_cn {
        NoteSectionKind::Localized(Locale::ZhCn)
    } else {
        NoteSectionKind::Localized(Locale::EnUs)
    }
}

fn strip_lang_qualifiers(title: &str) -> String {
    let mut out = title.trim().to_string();
    for marker in [
        "(中文)",
        "（中文）",
        "(zh)",
        "(zh-cn)",
        "(zh_cn)",
        "（zh）",
        "(en)",
        "(en-us)",
        "(english)",
        "（英文）",
    ] {
        let lower = out.to_ascii_lowercase();
        let marker_lower = marker.to_ascii_lowercase();
        if let Some(pos) = lower.find(&marker_lower) {
            let end = pos + marker.len();
            if end <= out.len() && out.is_char_boundary(pos) && out.is_char_boundary(end) {
                out.replace_range(pos..end, "");
            }
        }
    }
    out.trim().to_string()
}

fn is_generic_wrapper_heading(title: &str) -> bool {
    let cleaned = strip_lang_qualifiers(title).to_ascii_lowercase();
    matches!(
        cleaned.as_str(),
        "highlights"
            | "what's new"
            | "whats new"
            | "release notes"
            | "english"
            | "chinese"
            | "中文说明"
            | "更新说明"
            | "更新内容"
            | "更新日志"
            | "中文"
            | "说明"
            | "亮点"
            | "新特性"
            | "主要更新"
    )
}

fn format_note_sections(sections: &[&NoteSection]) -> String {
    if sections.len() == 1 {
        let sec = sections[0];
        let body = sec.body.trim();
        let strip_heading = match sec.heading_title.as_deref() {
            None => true,
            Some(title) => is_generic_wrapper_heading(title),
        };
        if strip_heading {
            return body.to_string();
        }
    }

    sections
        .iter()
        .map(|sec| {
            let body = sec.body.trim();
            match &sec.heading_line {
                Some(h) if !body.is_empty() => format!("{h}\n{body}"),
                Some(h) => h.clone(),
                None => body.to_string(),
            }
        })
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn parse_note_sections(markdown: &str) -> Vec<NoteSection> {
    let normalized = markdown.replace("\r\n", "\n");
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let has_top_level_heading = trimmed
        .lines()
        .any(|line| matches!(parse_markdown_heading(line), Some((1 | 2, _))));
    let max_split_level = if has_top_level_heading { 2 } else { 3 };

    let mut sections: Vec<NoteSection> = Vec::new();
    let mut cur_kind = NoteSectionKind::Preamble;
    let mut cur_heading_line: Option<String> = None;
    let mut cur_heading_title: Option<String> = None;
    let mut cur_lines: Vec<&str> = Vec::new();

    let flush = |sections: &mut Vec<NoteSection>,
                 kind: NoteSectionKind,
                 heading_line: Option<String>,
                 heading_title: Option<String>,
                 lines: &mut Vec<&str>| {
        let raw_body = lines.join("\n");
        lines.clear();
        let body = strip_changelog_footer(&raw_body);
        if !body.is_empty() {
            sections.push(NoteSection {
                kind,
                heading_line,
                heading_title,
                body,
            });
        }
    };

    for line in trimmed.lines() {
        if let Some((level, title)) = parse_markdown_heading(line) {
            if level <= max_split_level {
                flush(
                    &mut sections,
                    cur_kind,
                    cur_heading_line.take(),
                    cur_heading_title.take(),
                    &mut cur_lines,
                );
                cur_kind = classify_note_heading(title);
                cur_heading_line = Some(line.trim().to_string());
                cur_heading_title = Some(title.to_string());
                continue;
            }
        }
        cur_lines.push(line);
    }
    flush(
        &mut sections,
        cur_kind,
        cur_heading_line,
        cur_heading_title,
        &mut cur_lines,
    );

    sections
}

fn select_sections_for_locale(sections: &[NoteSection], locale: Locale) -> String {
    if sections.is_empty() {
        return String::new();
    }

    for candidate in locale.fallback_chain() {
        let matched: Vec<&NoteSection> = sections
            .iter()
            .filter(|s| s.kind == NoteSectionKind::Localized(*candidate))
            .collect();
        if !matched.is_empty() {
            return format_note_sections(&matched);
        }
    }

    let preamble: Vec<&NoteSection> = sections
        .iter()
        .filter(|s| s.kind == NoteSectionKind::Preamble)
        .collect();
    if !preamble.is_empty() {
        return format_note_sections(&preamble);
    }

    let any_localized: Vec<&NoteSection> = sections
        .iter()
        .filter(|s| matches!(s.kind, NoteSectionKind::Localized(_)))
        .collect();
    if !any_localized.is_empty() {
        return format_note_sections(&any_localized);
    }

    let all_sections: Vec<&NoteSection> = sections.iter().collect();
    format_note_sections(&all_sections)
}

/// Extracts pre-filtered release notes keyed by canonical BCP-47 locale tag for every entry in
/// [`SUPPORTED_LOCALES`].
pub fn extract_localized_release_notes(markdown: &str) -> BTreeMap<String, String> {
    let sections = parse_note_sections(markdown);
    let mut out = BTreeMap::new();
    if sections.is_empty() {
        return out;
    }
    for meta in SUPPORTED_LOCALES {
        let notes = select_sections_for_locale(&sections, meta.locale);
        if !notes.is_empty() {
            out.insert(meta.code.to_string(), notes);
        }
    }
    out
}

/// Filters GitHub Release markdown to display only the selected [`Locale`], omitting boilerplate
/// metadata sections such as `Assets` and `Verification` and trailing `Full Changelog` links when
/// language-specific notes are present.
pub fn select_localized_release_notes(markdown: &str, locale: Locale) -> String {
    let sections = parse_note_sections(markdown);
    select_sections_for_locale(&sections, locale)
}
