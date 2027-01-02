use std::path::{Path, PathBuf};

use boottime_core::{
    build_update_apply_request, detect_install_edition_from_paths, evaluate_update_check,
    is_allowed_external_url, normalize_version, resolve_gui_exe_from_cli_path,
    select_update_asset_name, InstallEdition, ReleaseInfo, UpdateApplyOutcome, UpdateArch,
    UpdateCheckResult, UpdateProgress, UpdateSettings,
};
use chrono::Utc;

use crate::error::AppError;
use crate::{BootTimeApp, BootTimeHost};

/// Resolves effective `(InstallEdition, target_dir)` for GUI or CLI update operations.
pub fn resolve_update_target(
    exe_path: &Path,
    is_gui: bool,
    edition_override: Option<InstallEdition>,
) -> (InstallEdition, PathBuf) {
    let (detected_edition, detected_dir) = detect_install_edition_from_paths(exe_path, is_gui);
    let Some(override_edition) = edition_override else {
        return (detected_edition, detected_dir);
    };

    let target_dir = if is_gui {
        detected_dir
    } else if matches!(
        override_edition,
        InstallEdition::FullInstalled | InstallEdition::FullPortable
    ) {
        resolve_gui_exe_from_cli_path(exe_path)
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or(detected_dir)
    } else {
        exe_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or(detected_dir)
    };

    (override_edition, target_dir)
}

impl<H: BootTimeHost> BootTimeApp<H> {
    /// Builds persisted update settings combined with detected edition and architecture.
    pub fn get_update_settings(&self, is_gui: bool) -> Result<UpdateSettings, AppError> {
        let (edition, _) =
            detect_install_edition_from_paths(Path::new(&self.paths.exe_path), is_gui);
        let store = self.lock_store()?;
        let auto_check_updates = store.get_auto_check_updates()?;
        let include_prereleases = store.get_include_prereleases()?;
        let skipped_version = store.get_skipped_update_version()?;
        let last_checked_utc = store.get_last_update_check_utc()?;
        Ok(UpdateSettings {
            current_version: normalize_version(&self.paths.app_version),
            edition,
            arch: UpdateArch::current(),
            auto_check_updates,
            include_prereleases,
            skipped_version,
            last_checked_utc,
        })
    }

    /// Toggles automatic update checking and returns refreshed [`UpdateSettings`].
    pub fn set_auto_check_updates(
        &self,
        is_gui: bool,
        enabled: bool,
    ) -> Result<UpdateSettings, AppError> {
        {
            let store = self.lock_store()?;
            store.set_auto_check_updates(enabled)?;
        }
        self.get_update_settings(is_gui)
    }

    /// Toggles whether update checks include GitHub pre-release / beta builds and returns
    /// refreshed [`UpdateSettings`].
    pub fn set_include_prereleases(
        &self,
        is_gui: bool,
        enabled: bool,
    ) -> Result<UpdateSettings, AppError> {
        {
            let store = self.lock_store()?;
            store.set_include_prereleases(enabled)?;
        }
        self.get_update_settings(is_gui)
    }

    /// Records or clears the user's skipped update version.
    pub fn skip_update_version(
        &self,
        is_gui: bool,
        version: Option<String>,
    ) -> Result<UpdateSettings, AppError> {
        {
            let store = self.lock_store()?;
            store.set_skipped_update_version(version.as_deref())?;
        }
        self.get_update_settings(is_gui)
    }

    /// Fetches release metadata outside the SQLite lock, records the check timestamp, and
    /// evaluates whether an update is available.
    pub fn check_for_updates(
        &self,
        is_gui: bool,
        tag: Option<&str>,
        edition_override: Option<InstallEdition>,
    ) -> Result<UpdateCheckResult, AppError> {
        self.check_for_updates_with_options(is_gui, tag, edition_override, None)
    }

    /// Same as [`Self::check_for_updates`] with an optional explicit override for including
    /// GitHub pre-release / beta builds.
    pub fn check_for_updates_with_options(
        &self,
        is_gui: bool,
        tag: Option<&str>,
        edition_override: Option<InstallEdition>,
        include_prereleases_override: Option<bool>,
    ) -> Result<UpdateCheckResult, AppError> {
        let include_prereleases = match include_prereleases_override {
            Some(v) => v,
            None => self.lock_store()?.get_include_prereleases()?,
        };
        let latest = self
            .host
            .fetch_release_with_options(tag, include_prereleases)?;
        let (edition, _) =
            resolve_update_target(Path::new(&self.paths.exe_path), is_gui, edition_override);
        let arch = UpdateArch::current();
        let checked_at_utc = Utc::now();
        let skipped_version = {
            let store = self.lock_store()?;
            store.set_last_update_check_utc(checked_at_utc)?;
            store.get_skipped_update_version()?
        };

        let mut check = evaluate_update_check(
            &self.paths.app_version,
            edition,
            arch,
            Some(latest.clone()),
            skipped_version.as_deref(),
            checked_at_utc,
        );
        if check.asset_name.is_none() {
            check.asset_name = Some(select_update_asset_name(&latest.version, edition, arch));
        }
        Ok(check)
    }

    /// Downloads, verifies SHA-256, and launches the update while streaming progress callbacks.
    pub fn apply_update_with_progress(
        &self,
        is_gui: bool,
        release: &ReleaseInfo,
        edition_override: Option<InstallEdition>,
        on_progress: &mut dyn FnMut(UpdateProgress),
    ) -> Result<UpdateApplyOutcome, AppError> {
        let (edition, target_dir) =
            resolve_update_target(Path::new(&self.paths.exe_path), is_gui, edition_override);
        let request = build_update_apply_request(
            release,
            edition,
            UpdateArch::current(),
            &target_dir,
            std::process::id(),
            is_gui,
        )?;
        Ok(self
            .host
            .apply_update_with_progress(&request, on_progress)?)
    }

    /// Validates an allowlisted external URL and opens it via the host.
    pub fn open_external_url(&self, url: &str) -> Result<(), AppError> {
        if !is_allowed_external_url(url) {
            return Err(AppError::Usage(format!("unsupported external URL: {url}")));
        }
        self.host.open_external_url(url)?;
        Ok(())
    }
}
