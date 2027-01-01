use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use boottime_core::{
    sha256_bytes, CoreError, InstallEdition, ReleaseAsset, ReleaseInfo, UpdateApplyRequest,
    UpdateArch, UpdateProgress, UpdateProgressStage, UpdateRunner, UpdateTransport,
    GITHUB_DOWNLOAD_PREFIX,
};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempTestDir(PathBuf);

impl TempTestDir {
    fn new(label: &str) -> Self {
        let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "boottime-runner-test-{label}-{}-{seq}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create isolated staging test root");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempTestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct FakeState {
    downloaded_urls: Vec<String>,
    extracted: Vec<(InstallEdition, PathBuf, PathBuf)>,
    launched_installers: Vec<(PathBuf, bool)>,
    launched_swappers: Vec<(PathBuf, PathBuf, PathBuf, InstallEdition)>,
}

struct FakeUpdateTransport {
    payloads: BTreeMap<String, Vec<u8>>,
    chunks_by_url: BTreeMap<String, Vec<(u64, Option<u64>)>>,
    fail_download_url: Option<String>,
    fail_extract: bool,
    fail_launch_installer: bool,
    fail_launch_swapper: bool,
    state: RefCell<FakeState>,
}

impl FakeUpdateTransport {
    fn with_valid_release(
        asset_url: &str,
        checksums_url: &str,
        asset_name: &str,
        body: &[u8],
    ) -> Self {
        let digest = sha256_bytes(body);
        let sums = format!("{digest}  {asset_name}\n");
        let mut payloads = BTreeMap::new();
        payloads.insert(checksums_url.to_string(), sums.into_bytes());
        payloads.insert(asset_url.to_string(), body.to_vec());
        Self {
            payloads,
            chunks_by_url: BTreeMap::new(),
            fail_download_url: None,
            fail_extract: false,
            fail_launch_installer: false,
            fail_launch_swapper: false,
            state: RefCell::new(FakeState::default()),
        }
    }
}

impl UpdateTransport for &FakeUpdateTransport {
    fn download_file(
        &self,
        url: &str,
        dest: &Path,
        on_bytes: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<(), CoreError> {
        self.state
            .borrow_mut()
            .downloaded_urls
            .push(url.to_string());
        if self.fail_download_url.as_deref() == Some(url) {
            return Err(CoreError::Host(format!(
                "simulated download error for {url}"
            )));
        }
        let bytes = self
            .payloads
            .get(url)
            .ok_or_else(|| CoreError::Host(format!("unexpected URL {url}")))?;
        fs::write(dest, bytes)
            .map_err(|err| CoreError::Host(format!("failed to write fake payload: {err}")))?;
        if let Some(chunks) = self.chunks_by_url.get(url) {
            for &(dl, total) in chunks {
                on_bytes(dl, total);
            }
        } else {
            let len = bytes.len() as u64;
            on_bytes(len, Some(len));
        }
        Ok(())
    }

    fn extract_and_verify_archive(
        &self,
        edition: InstallEdition,
        archive_path: &Path,
        extract_dir: &Path,
    ) -> Result<(), CoreError> {
        self.state.borrow_mut().extracted.push((
            edition,
            archive_path.to_path_buf(),
            extract_dir.to_path_buf(),
        ));
        if self.fail_extract {
            return Err(CoreError::Host(
                "simulated archive extraction failure".to_string(),
            ));
        }
        fs::create_dir_all(extract_dir)
            .map_err(|err| CoreError::Host(format!("create fake extract_dir: {err}")))?;
        Ok(())
    }

    fn launch_installed_updater(
        &self,
        installer_path: &Path,
        request: &UpdateApplyRequest,
    ) -> Result<(), CoreError> {
        self.state
            .borrow_mut()
            .launched_installers
            .push((installer_path.to_path_buf(), request.launched_from_gui));
        if self.fail_launch_installer {
            return Err(CoreError::Host(
                "simulated installer launch failure".to_string(),
            ));
        }
        Ok(())
    }

    fn launch_portable_swapper(
        &self,
        asset_path: &Path,
        extract_dir: &Path,
        temp_dir: &Path,
        request: &UpdateApplyRequest,
    ) -> Result<(), CoreError> {
        self.state.borrow_mut().launched_swappers.push((
            asset_path.to_path_buf(),
            extract_dir.to_path_buf(),
            temp_dir.to_path_buf(),
            request.edition,
        ));
        if self.fail_launch_swapper {
            return Err(CoreError::Host(
                "simulated swapper launch failure".to_string(),
            ));
        }
        Ok(())
    }
}

fn sample_request(
    edition: InstallEdition,
    asset_name: &str,
    asset_size: u64,
    launched_from_gui: bool,
) -> UpdateApplyRequest {
    let tag = "v3.9.0";
    let asset_url = format!("{GITHUB_DOWNLOAD_PREFIX}{tag}/{asset_name}");
    let checksums_url = format!("{GITHUB_DOWNLOAD_PREFIX}{tag}/SHA256SUMS.txt");
    UpdateApplyRequest {
        release: ReleaseInfo {
            tag_name: tag.to_string(),
            version: "3.9.0".to_string(),
            name: "BootTime v3.9.0".to_string(),
            body: String::new(),
            localized_notes: BTreeMap::new(),
            html_url: format!("https://github.com/uGoSPA/BootTime/releases/tag/{tag}"),
            published_at: None,
            prerelease: false,
            assets: vec![
                ReleaseAsset {
                    name: asset_name.to_string(),
                    download_url: asset_url.clone(),
                    size: asset_size,
                },
                ReleaseAsset {
                    name: "SHA256SUMS.txt".to_string(),
                    download_url: checksums_url.clone(),
                    size: 128,
                },
            ],
        },
        edition,
        arch: UpdateArch::X64,
        asset_name: asset_name.to_string(),
        asset_url,
        checksums_url,
        target_dir: PathBuf::from(r"C:\Apps\BootTime"),
        current_pid: 4242,
        launched_from_gui,
    }
}

fn count_staging_dirs(root: &Path) -> usize {
    fs::read_dir(root)
        .expect("read staging root")
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with("boottime-update-"))
        })
        .count()
}

#[test]
fn full_installed_happy_path_verifies_sha256_emits_monotonic_progress_and_launches_installer() {
    let root = TempTestDir::new("installed-ok");
    let body = b"fake-nsis-installer-payload-bytes";
    let req = sample_request(
        InstallEdition::FullInstalled,
        "BootTime_3.9.0_x64-setup.exe",
        body.len() as u64,
        true,
    );
    let mut transport = FakeUpdateTransport::with_valid_release(
        &req.asset_url,
        &req.checksums_url,
        &req.asset_name,
        body,
    );
    // Include an intentionally regressive progress callback sample to verify monotonic clamping.
    transport.chunks_by_url.insert(
        req.asset_url.clone(),
        vec![
            (10, Some(body.len() as u64)),
            (5, Some(body.len() as u64)),
            (body.len() as u64, Some(body.len() as u64)),
        ],
    );

    let runner = UpdateRunner::new(&transport).with_staging_root(root.path().to_path_buf());
    let mut events: Vec<UpdateProgress> = Vec::new();
    let outcome = runner
        .apply_with_progress(&req, &mut |p| events.push(p))
        .expect("installed update should succeed");

    assert_eq!(outcome.applied_version, "3.9.0");
    assert_eq!(outcome.edition, InstallEdition::FullInstalled);
    assert_eq!(outcome.sha256, sha256_bytes(body));
    assert!(outcome.requires_restart);
    assert!(outcome.message.contains("restart automatically"));

    // Progress must cover all expected stages and never go backwards in percent.
    let stages: Vec<UpdateProgressStage> = events.iter().map(|e| e.stage).collect();
    assert_eq!(stages.first(), Some(&UpdateProgressStage::Preparing));
    assert!(stages.contains(&UpdateProgressStage::DownloadingChecksums));
    assert!(stages.contains(&UpdateProgressStage::DownloadingAsset));
    assert!(stages.contains(&UpdateProgressStage::VerifyingChecksum));
    assert!(!stages.contains(&UpdateProgressStage::Extracting));
    assert!(stages.contains(&UpdateProgressStage::Launching));
    assert_eq!(stages.last(), Some(&UpdateProgressStage::Completed));

    let percents: Vec<u8> = events.iter().filter_map(|e| e.percent).collect();
    assert_eq!(percents.first(), Some(&3));
    assert_eq!(percents.last(), Some(&100));
    assert!(
        percents.windows(2).all(|w| w[0] <= w[1]),
        "non-monotonic percents: {percents:?}"
    );

    // Installer handoff received the staged installer file and staging dir stayed alive for it.
    let state = transport.state.borrow();
    assert_eq!(state.launched_installers.len(), 1);
    assert!(state.launched_installers[0].0.exists());
    assert!(state.launched_installers[0].1);
    assert!(state.extracted.is_empty());
    assert!(state.launched_swappers.is_empty());
    assert_eq!(count_staging_dirs(root.path()), 1);
}

#[test]
fn portable_and_cli_editions_extract_and_launch_swapper() {
    for (edition, asset_name, expected_phrase) in [
        (
            InstallEdition::FullPortable,
            "BootTime_3.9.0_x64-portable.zip",
            "portable in-place update",
        ),
        (
            InstallEdition::CliOnly,
            "boottime-3.9.0-x86_64-pc-windows-msvc.zip",
            "CLI + MCP update",
        ),
    ] {
        let root = TempTestDir::new("archive-ok");
        let body = b"fake-zip-archive-bytes";
        let req = sample_request(edition, asset_name, body.len() as u64, false);
        let transport = FakeUpdateTransport::with_valid_release(
            &req.asset_url,
            &req.checksums_url,
            &req.asset_name,
            body,
        );
        let runner = UpdateRunner::new(&transport).with_staging_root(root.path().to_path_buf());
        let mut stages = Vec::new();
        let outcome = runner
            .apply_with_progress(&req, &mut |p| stages.push(p.stage))
            .expect("archive update should succeed");

        assert_eq!(outcome.edition, edition);
        assert!(outcome.message.contains(expected_phrase));
        assert!(stages.contains(&UpdateProgressStage::Extracting));
        assert!(stages.contains(&UpdateProgressStage::Launching));
        assert_eq!(stages.last(), Some(&UpdateProgressStage::Completed));

        let state = transport.state.borrow();
        assert_eq!(state.extracted.len(), 1);
        assert_eq!(state.extracted[0].0, edition);
        assert_eq!(state.launched_swappers.len(), 1);
        assert_eq!(state.launched_swappers[0].3, edition);
        assert!(state.launched_swappers[0].0.exists());
        assert!(state.launched_swappers[0].1.exists());
        assert!(state.launched_installers.is_empty());
        assert_eq!(count_staging_dirs(root.path()), 1);
    }
}

#[test]
fn rejects_disallowed_urls_and_path_traversal_asset_names_without_touching_transport() {
    let root = TempTestDir::new("reject-bad");
    let body = b"payload";
    let base = sample_request(
        InstallEdition::FullInstalled,
        "BootTime_3.9.0_x64-setup.exe",
        body.len() as u64,
        true,
    );

    let mut bad_asset_url = base.clone();
    bad_asset_url.asset_url = "https://evil.example.com/setup.exe".to_string();

    let mut bad_sums_url = base.clone();
    bad_sums_url.checksums_url = "https://evil.example.com/SHA256SUMS.txt".to_string();

    let mut traversal_name = base.clone();
    traversal_name.asset_name = r"..\escape.exe".to_string();

    for (req, expected_field) in [
        (bad_asset_url, "asset_url"),
        (bad_sums_url, "checksums_url"),
        (traversal_name, "asset_name"),
    ] {
        let transport = FakeUpdateTransport::with_valid_release(
            &base.asset_url,
            &base.checksums_url,
            &base.asset_name,
            body,
        );
        let runner = UpdateRunner::new(&transport).with_staging_root(root.path().to_path_buf());
        let err = runner.apply(&req).expect_err("invalid request must fail");
        match err {
            CoreError::InvalidField { field, .. } => assert_eq!(field, expected_field),
            other => panic!("expected InvalidField({expected_field}), got {other:?}"),
        }
        assert!(transport.state.borrow().downloaded_urls.is_empty());
        assert_eq!(count_staging_dirs(root.path()), 0);
    }
}

#[test]
fn fail_closed_on_sha256_mismatch_or_missing_entry_cleans_up_staging_dir() {
    let root = TempTestDir::new("sha-fail");
    let body = b"actual-downloaded-bytes";
    let req = sample_request(
        InstallEdition::FullInstalled,
        "BootTime_3.9.0_x64-setup.exe",
        body.len() as u64,
        true,
    );

    // 1. Tampered hash
    let mut mismatched = FakeUpdateTransport::with_valid_release(
        &req.asset_url,
        &req.checksums_url,
        &req.asset_name,
        body,
    );
    mismatched.payloads.insert(
        req.checksums_url.clone(),
        format!("{}  {}\n", "0".repeat(64), req.asset_name).into_bytes(),
    );
    let err = UpdateRunner::new(&mismatched)
        .with_staging_root(root.path().to_path_buf())
        .apply(&req)
        .expect_err("SHA-256 mismatch must fail closed");
    assert!(err.to_string().contains("SHA-256 mismatch"));
    assert!(mismatched.state.borrow().launched_installers.is_empty());
    assert_eq!(count_staging_dirs(root.path()), 0);

    // 2. Missing entry in SHA256SUMS.txt
    let mut missing = FakeUpdateTransport::with_valid_release(
        &req.asset_url,
        &req.checksums_url,
        &req.asset_name,
        body,
    );
    missing.payloads.insert(
        req.checksums_url.clone(),
        format!("{}  some-other-file.zip\n", sha256_bytes(body)).into_bytes(),
    );
    let err = UpdateRunner::new(&missing)
        .with_staging_root(root.path().to_path_buf())
        .apply(&req)
        .expect_err("missing checksum entry must fail closed");
    assert!(err.to_string().contains("does not contain an entry"));
    assert!(missing.state.borrow().launched_installers.is_empty());
    assert_eq!(count_staging_dirs(root.path()), 0);
}

#[test]
fn cleans_up_staging_dir_when_any_transport_stage_fails() {
    let body = b"valid-payload";

    // Checksums download failure
    {
        let root = TempTestDir::new("fail-sums");
        let req = sample_request(
            InstallEdition::FullInstalled,
            "setup.exe",
            body.len() as u64,
            true,
        );
        let mut transport = FakeUpdateTransport::with_valid_release(
            &req.asset_url,
            &req.checksums_url,
            &req.asset_name,
            body,
        );
        transport.fail_download_url = Some(req.checksums_url.clone());
        let _ = UpdateRunner::new(&transport)
            .with_staging_root(root.path().to_path_buf())
            .apply(&req)
            .expect_err("checksum download error should propagate");
        assert_eq!(count_staging_dirs(root.path()), 0);
    }

    // Asset download failure
    {
        let root = TempTestDir::new("fail-asset");
        let req = sample_request(
            InstallEdition::FullInstalled,
            "setup.exe",
            body.len() as u64,
            true,
        );
        let mut transport = FakeUpdateTransport::with_valid_release(
            &req.asset_url,
            &req.checksums_url,
            &req.asset_name,
            body,
        );
        transport.fail_download_url = Some(req.asset_url.clone());
        let _ = UpdateRunner::new(&transport)
            .with_staging_root(root.path().to_path_buf())
            .apply(&req)
            .expect_err("asset download error should propagate");
        assert_eq!(count_staging_dirs(root.path()), 0);
    }

    // Installer launch failure
    {
        let root = TempTestDir::new("fail-installer");
        let req = sample_request(
            InstallEdition::FullInstalled,
            "setup.exe",
            body.len() as u64,
            false,
        );
        let mut transport = FakeUpdateTransport::with_valid_release(
            &req.asset_url,
            &req.checksums_url,
            &req.asset_name,
            body,
        );
        transport.fail_launch_installer = true;
        let _ = UpdateRunner::new(&transport)
            .with_staging_root(root.path().to_path_buf())
            .apply(&req)
            .expect_err("installer launch error should propagate");
        assert_eq!(count_staging_dirs(root.path()), 0);
    }

    // Archive extract failure
    {
        let root = TempTestDir::new("fail-extract");
        let req = sample_request(
            InstallEdition::FullPortable,
            "portable.zip",
            body.len() as u64,
            true,
        );
        let mut transport = FakeUpdateTransport::with_valid_release(
            &req.asset_url,
            &req.checksums_url,
            &req.asset_name,
            body,
        );
        transport.fail_extract = true;
        let _ = UpdateRunner::new(&transport)
            .with_staging_root(root.path().to_path_buf())
            .apply(&req)
            .expect_err("extract error should propagate");
        assert_eq!(count_staging_dirs(root.path()), 0);
    }

    // Swapper launch failure
    {
        let root = TempTestDir::new("fail-swapper");
        let req = sample_request(InstallEdition::CliOnly, "cli.zip", body.len() as u64, false);
        let mut transport = FakeUpdateTransport::with_valid_release(
            &req.asset_url,
            &req.checksums_url,
            &req.asset_name,
            body,
        );
        transport.fail_launch_swapper = true;
        let _ = UpdateRunner::new(&transport)
            .with_staging_root(root.path().to_path_buf())
            .apply(&req)
            .expect_err("swapper error should propagate");
        assert_eq!(count_staging_dirs(root.path()), 0);
    }
}

#[test]
fn prunes_stale_staging_dirs_while_preserving_unrelated_dirs() {
    let root = TempTestDir::new("prune");
    let stale_dir = root.path().join("boottime-update-old-12345");
    let unrelated_dir = root.path().join("keep-unrelated");
    fs::create_dir_all(&stale_dir).expect("create stale staging dir");
    fs::create_dir_all(&unrelated_dir).expect("create unrelated dir");

    let body = b"valid";
    let req = sample_request(
        InstallEdition::FullInstalled,
        "setup.exe",
        body.len() as u64,
        true,
    );
    let transport = FakeUpdateTransport::with_valid_release(
        &req.asset_url,
        &req.checksums_url,
        &req.asset_name,
        body,
    );

    UpdateRunner::new(&transport)
        .with_staging_root(root.path().to_path_buf())
        .with_stale_age(Duration::ZERO)
        .apply(&req)
        .expect("update should succeed");

    assert!(
        !stale_dir.exists(),
        "stale boottime-update-* dir should be pruned"
    );
    assert!(
        unrelated_dir.exists(),
        "unrelated dir must never be deleted"
    );
    assert_eq!(
        count_staging_dirs(root.path()),
        1,
        "new staging dir should remain for installer"
    );
}
