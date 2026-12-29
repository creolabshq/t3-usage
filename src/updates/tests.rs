use super::{
    feed::{self, RELEASES},
    stage::{Installation, installable},
    *,
};
use crate::{NAME, app, panel};
use rune::Env;
use rune_update::{
    config::UpdaterConfig,
    macos::receipt,
    packaging::{
        ManifestBuildInput, TargetArtifactInput, build_and_sign_manifest, sha256_checksum,
    },
    store::{ApplyFailureKind, MemoryUpdateStore, StoreData, UpdateStore},
    transport::{HttpRequest, HttpResponse, Transport, TransportError},
    trust::public_key_from_secret,
};
use std::{
    fs,
    io::Cursor,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

const KEY: [u8; 32] = [7; 32];

struct Site {
    manifest: Option<String>,
    zip: (u16, &'static [u8]),
    zips: AtomicUsize,
}

impl Transport for Site {
    fn get(&self, request: &HttpRequest) -> Result<HttpResponse, TransportError> {
        let (status, body) = if request.url == format!("{RELEASES}/latest/download/latest.json") {
            let manifest = self.manifest.clone();
            let offline = || TransportError::Network("offline".into());
            (200, manifest.ok_or_else(offline)?.into_bytes())
        } else {
            assert_eq!(
                request.url,
                format!("{RELEASES}/download/v0.0.3/t3-usage-mac-arm64.zip")
            );
            self.zips.fetch_add(1, Ordering::SeqCst);
            (self.zip.0, self.zip.1.to_vec())
        };
        Ok(HttpResponse {
            status,
            headers: vec![],
            body: Box::new(Cursor::new(body)),
        })
    }
}

fn site(manifest: impl Into<Option<String>>) -> Site {
    Site {
        manifest: manifest.into(),
        zip: (404, b""),
        zips: AtomicUsize::new(0),
    }
}

fn target(key: &str, version: &str, file: &str) -> TargetArtifactInput {
    let contents = file.rsplit('.').next().unwrap();
    TargetArtifactInput {
        target_key: key.into(),
        url: format!("{RELEASES}/download/v{version}/{file}"),
        size: contents.len() as u64,
        checksum: sha256_checksum(contents.as_bytes()),
        patches: vec![],
    }
}

fn release(version: &str, sequence: u64) -> ManifestBuildInput {
    ManifestBuildInput {
        app: "t3-usage".into(),
        artifact: "desktop".into(),
        channel: "stable".into(),
        version: version.into(),
        sequence,
        rollout_percent: 100,
        required: false,
        notes: None,
        targets: vec![
            target("darwin-aarch64", version, "t3-usage-mac-arm64.zip"),
            target("macos-arm64-dmg", version, "t3-usage-mac-arm64.dmg"),
        ],
    }
}

fn signed(input: &ManifestBuildInput) -> String {
    build_and_sign_manifest(input, Some(&KEY)).unwrap()
}

fn config() -> UpdaterConfig {
    feed::config("0.0.2", public_key_from_secret(&KEY), "ABCDEFGHIJ")
}

fn latest(manifest: String, store: &dyn UpdateStore) -> Result<Option<String>, UpdateErrorKind> {
    match feed::latest(&config(), &site(manifest), store) {
        Ok(release) => Ok(release.map(|release| release.offer.version)),
        Err(error) => Err(error.kind().clone()),
    }
}

struct Installed {
    root: PathBuf,
    executable: PathBuf,
    updates: PathBuf,
    installation: Installation,
}

fn installed(test: &str) -> Installed {
    let root = env::temp_dir().join(format!("t3-usage-{test}-{}", std::process::id()));
    let contents = root.join("t3-usage.app/Contents");
    let executable = contents.join("MacOS/t3-usage");
    fs::create_dir_all(contents.join("MacOS")).unwrap();
    fs::write(&executable, b"installed").unwrap();
    let plist = format!(
        "<plist version=\"1.0\"><dict>
        <key>CFBundleIdentifier</key><string>{ID}</string>
        <key>CFBundleShortVersionString</key><string>0.0.2</string>
        <key>CFBundleVersion</key><string>0.0.2</string>
        </dict></plist>"
    );
    fs::write(contents.join("Info.plist"), plist).unwrap();
    let updates = root.join("Updates");
    Installed {
        installation: Installation::new(config(), executable.clone(), updates.clone()),
        root,
        executable,
        updates,
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        assert_eq!(fs::read(&self.executable).unwrap(), b"installed");
        fs::remove_dir_all(&self.root).unwrap();
    }
}

#[test]
fn an_older_release_is_refused_once_a_newer_one_was_seen() {
    let store = MemoryUpdateStore::default();
    let older = signed(&release("0.0.1", 1));
    let newer = release("0.0.3", 3);
    assert_eq!(latest(older.clone(), &store).unwrap(), None);
    assert_eq!(
        latest(signed(&newer), &store).unwrap().as_deref(),
        Some("0.0.3")
    );
    assert!(latest(older, &store).is_err());
    for index in 0..2 {
        let mut changed = newer.clone();
        changed.targets[index].checksum = sha256_checksum(b"bad");
        assert!(latest(signed(&changed), &store).is_err());
    }
    assert!(latest(signed(&newer), &store).unwrap().is_some());
}

#[test]
fn only_a_manifest_signed_for_this_app_is_trusted() {
    let store = MemoryUpdateStore::default();
    let valid = release("0.0.4", 4);
    for key in [Some(&[8; 32]), None] {
        let manifest = build_and_sign_manifest(&valid, key).unwrap();
        assert!(latest(manifest, &store).is_err());
    }
    for edit in [
        |m: &mut ManifestBuildInput| m.app = "box".into(),
        |m: &mut ManifestBuildInput| m.artifact = "cli".into(),
        |m: &mut ManifestBuildInput| m.channel = "beta".into(),
        |m: &mut ManifestBuildInput| m.targets[0].target_key = "darwin-x86_64".into(),
        |m: &mut ManifestBuildInput| m.targets.truncate(1),
        |m: &mut ManifestBuildInput| m.sequence = 5,
        |m: &mut ManifestBuildInput| m.rollout_percent = 50,
        |m: &mut ManifestBuildInput| m.required = true,
        |m: &mut ManifestBuildInput| m.targets[1].url = "https://example.org/app.dmg".into(),
    ] {
        let mut bad = valid.clone();
        edit(&mut bad);
        assert!(latest(signed(&bad), &store).is_err(), "{bad:?}");
    }
    for (version, sequence) in [
        ("0.0.0", 0),
        ("0.0.5-rc.1", 5),
        ("0.1.000", 1000),
        ("0.1.1000", 2000),
        ("0.1000.0", 1_000_000),
        ("18446744073710.0.0", 1),
    ] {
        let manifest = signed(&release(version, sequence));
        assert!(latest(manifest, &store).is_err(), "{version}");
    }
    let body = signed(&valid);
    let [dmg, bad] = [b"dmg", b"bad"].map(|bytes| sha256_checksum(bytes).to_hex());
    for (from, to) in [
        ("{", "{\"sequence\":99,"),
        ("{", "{\"prerelease\":true,"),
        ("\"release\": {", "\"release\": {\"draft\":true,"),
        ("/releases/download/", "/releases/download/../../"),
        ("\"size\": 3", "\"patches\": [], \"size\": 3"),
        ("\"size\": 3", "\"sha512\": \"bad\", \"size\": 3"),
        ("\"size\": 3", "\"size\": 4"),
        (dmg.as_str(), bad.as_str()),
    ] {
        let altered = body.replacen(from, to, 1);
        assert_ne!(altered, body);
        assert!(latest(altered, &store).is_err(), "{to}");
    }
    assert!(latest("{".into(), &store).is_err());
    assert!(store.load().unwrap().sequences_by_channel.is_empty());

    let mut wider = release("0.0.3", 3);
    let extra = target("windows-x86_64", "0.0.3", "t3-usage-windows-x64.exe");
    wider.targets.push(extra);
    assert!(latest(signed(&wider), &store).unwrap().is_some());
}

#[test]
fn an_unusable_zip_offers_the_installer_and_an_altered_one_is_refused() {
    let app = installed("zip");
    let check = |manifest: Option<String>, zip| {
        let site = Site {
            zip,
            ..site(manifest)
        };
        let checked = app.installation.check(Arc::new(site));
        let mut entries = fs::read_dir(&app.updates).unwrap();
        assert!(entries.all(|entry| entry.unwrap().path().is_file()));
        checked.map_err(|error| error.kind().clone())
    };
    let manifest = signed(&release("0.0.3", 3));
    for zip in [(404, &b""[..]), (200, b"zi")] {
        let offer = check(Some(manifest.clone()), zip).unwrap();
        assert_eq!(offer, Some(Update::Download("0.0.3".into())));
    }
    for zip in [(200, &b"bad"[..]), (200, b"zip!")] {
        let refused = check(Some(manifest.clone()), zip);
        assert!(matches!(refused, Err(UpdateErrorKind::Verification(_))));
    }
    let offline = check(None, (404, b""));
    assert!(matches!(offline, Err(UpdateErrorKind::Io(_))));
}

#[test]
fn two_failed_swaps_offer_the_installer_without_another_download() {
    let app = installed("swap");
    let digest = sha256_checksum(b"zip").to_hex();
    let check_after = |kind| {
        receipt::record_apply_failure_classified(
            &app.updates,
            "0.0.3",
            Some(&digest),
            kind,
            "failed",
        );
        let site = Arc::new(site(signed(&release("0.0.3", 3))));
        let offer = app.installation.check(site.clone()).unwrap();
        assert_eq!(offer, Some(Update::Download("0.0.3".into())));
        site.zips.load(Ordering::SeqCst)
    };
    fs::create_dir_all(&app.updates).unwrap();
    assert_eq!(check_after(ApplyFailureKind::ReplacementCrashed), 1);
    assert_eq!(check_after(ApplyFailureKind::MechanismBlocked), 1);
    assert_eq!(check_after(ApplyFailureKind::MechanismBlocked), 0);
}

#[test]
fn quitting_installs_only_a_newer_release_that_never_failed() {
    let installs = |data: &StoreData, version, relaunch| {
        installable(data, version, "digest", "0.0.2", relaunch).unwrap()
    };
    let mut data = StoreData::default();
    assert!(installs(&data, "0.0.3", false));
    assert!(!installs(&data, "0.0.2", true));
    assert!(!installs(&data, "0.0.1", true));

    data.record_apply_failure("0.0.3", Some("digest"), ApplyFailureKind::MechanismBlocked);
    assert!(!installs(&data, "0.0.3", false));
    assert!(installs(&data, "0.0.3", true));
    assert!(installs(&data, "0.0.4", false));
}

#[test]
fn the_menu_restarts_into_the_update_or_opens_the_installer() {
    let app = app().in_window_popup_menus(true);
    let mut panel = app.headless_runtime(panel::WINDOW, Env::new(true, 1.0));
    let (restart, clicks) = mpsc::channel();
    let title = |updates: &Updates| updates.item().map(|item| item.title().to_owned());
    assert_eq!(title(&panel.state.updates), None);

    panel.state.updates = Updates {
        offer: Some(Update::Restart("0.0.3".into())),
        restart: Some(restart),
    };
    assert_eq!(
        title(&panel.state.updates).as_deref(),
        Some("Restart to update to 0.0.3")
    );
    panel.click("settings");
    panel.click("menu-update");
    assert_eq!(clicks.try_iter().count(), 1);
    assert!(panel.take_url_requests().is_empty());

    panel.state.updates.offer = Some(Update::Download("0.0.3".into()));
    panel.click("settings");
    panel.click("menu-update");
    assert_eq!(clicks.try_iter().count(), 0);
    let installer = format!("{RELEASES}/download/v0.0.3/{NAME}-mac-arm64.dmg");
    assert_eq!(panel.take_url_requests(), [installer]);
}
