use super::{Update, feed};
use rune_update::{
    config::UpdaterConfig,
    engine::UpdateEngine,
    feed::{CheckCtx, Feed, FeedCandidate, FeedOutcome},
    hooks::DefaultHooks,
    machine::Target,
    macos::{MacPlatform, MacUpdateConfig, bundle, receipt},
    model::UpdateError,
    platform::Platform,
    store::{FileUpdateStore, StoreData, UpdateStore},
    transport::Transport,
};
use std::{
    fs::{self, File, TryLockError},
    path::PathBuf,
    sync::{Arc, OnceLock},
    thread,
    time::Duration,
};

const LOCK_RETRY: Duration = Duration::from_millis(20);

#[derive(Default)]
struct VerifiedFeed(OnceLock<Box<FeedCandidate>>);

impl Feed for VerifiedFeed {
    fn id(&self) -> &str {
        "t3-usage"
    }

    fn check(&self, _: &CheckCtx<'_>) -> Result<FeedOutcome, UpdateError> {
        self.0
            .get()
            .cloned()
            .map(FeedOutcome::Available)
            .ok_or_else(|| UpdateError::verification("No verified release"))
    }
}

pub(super) struct Installation {
    config: UpdaterConfig,
    executable: PathBuf,
    updates: PathBuf,
    handed_off: OnceLock<File>,
}

impl Installation {
    pub(super) fn new(config: UpdaterConfig, executable: PathBuf, updates: PathBuf) -> Self {
        Self {
            config: config.with_updates_dir(&updates),
            executable,
            updates,
            handed_off: OnceLock::new(),
        }
    }

    pub(super) fn check(
        &self,
        transport: Arc<dyn Transport>,
    ) -> Result<Option<Update>, UpdateError> {
        let _workspace = self.lock()?;
        let store = self.store();
        self.record_failed_install(&*store)?;
        let verified = Arc::new(VerifiedFeed::default());
        let engine = UpdateEngine::new(
            self.config.clone(),
            verified.clone(),
            transport.clone(),
            store.clone(),
        );
        let platform = self.platform(Some(Arc::new(engine)), store.clone())?;
        let Some(release) = feed::latest(&self.config, &*transport, &*store)? else {
            return Ok(None);
        };
        let version = release.offer.version.clone();
        verified.0.set(release).ok();
        match platform.check().map_err(UpdateError::verification)? {
            Some(Target::Restart(_)) if !store.load()?.is_mechanism_blocked(&version) => {}
            Some(Target::Restart(_) | Target::External { .. }) => {
                return Ok(Some(Update::Download(version)));
            }
            _ => return Err(UpdateError::verification("Unexpected update target")),
        }
        match platform.stage(&|_, _, _| {}) {
            Ok(()) => {
                self.verify_build(&platform, &version)?;
                Ok(Some(Update::Restart(version)))
            }
            Err(_) if platform.stage_allows_external_fallback() => {
                Ok(Some(Update::Download(version)))
            }
            Err(error) => Err(UpdateError::verification(error)),
        }
    }

    pub(super) fn install(&self, relaunch: bool) -> Result<(), UpdateError> {
        let workspace = self.lock()?;
        let staged = receipt::read_staged_receipt(&self.updates)
            .ok_or_else(|| UpdateError::verification("No staged app"))?;
        let (version, digest) = (&staged.version, &staged.sha256);
        let store = self.store();
        let current = &self.config.current_version;
        if !installable(&store.load()?, version, digest, current, relaunch)? {
            return Err(UpdateError::verification("Not installable"));
        }
        let platform = self.platform(None, store)?;
        bundle::check_replaceable(&platform.bundle().path, &self.config.app_name)
            .map_err(UpdateError::io)?;
        if !platform
            .adopt_persisted_stage(version, digest)
            .map_err(UpdateError::verification)?
        {
            return Err(UpdateError::verification("Invalid staged app"));
        }
        self.verify_build(&platform, version)?;
        if relaunch {
            platform.install().map_err(UpdateError::verification)?;
        } else {
            platform.install_on_quit();
        }
        self.handed_off.set(workspace).ok();
        Ok(())
    }

    fn lock(&self) -> Result<File, UpdateError> {
        receipt::ensure_private_dir(&self.updates).map_err(UpdateError::io)?;
        let workspace = File::open(&self.updates).map_err(|e| UpdateError::io(e.to_string()))?;
        let mut retries = 10;
        loop {
            match workspace.try_lock() {
                Ok(()) => return Ok(workspace),
                Err(TryLockError::WouldBlock) if retries > 0 => {
                    retries -= 1;
                    thread::sleep(LOCK_RETRY);
                }
                Err(error) => return Err(UpdateError::io(error.to_string())),
            }
        }
    }

    fn store(&self) -> Arc<dyn UpdateStore> {
        Arc::new(FileUpdateStore::new(
            self.updates.join("updater-store.json"),
        ))
    }

    fn platform(
        &self,
        engine: Option<Arc<UpdateEngine>>,
        store: Arc<dyn UpdateStore>,
    ) -> Result<MacPlatform, UpdateError> {
        let gatekeeper = MacUpdateConfig {
            require_gatekeeper: Some(true),
            ..Default::default()
        };
        MacPlatform::from_bundle(
            &self.executable,
            self.config.clone(),
            gatekeeper,
            engine,
            store,
            Arc::new(DefaultHooks),
        )
        .filter(|platform| platform.bundle().version == self.config.current_version)
        .ok_or_else(|| UpdateError::verification("Invalid t3-usage installation"))
    }

    fn verify_build(&self, platform: &MacPlatform, version: &str) -> Result<(), UpdateError> {
        let ready = receipt::read_staged_receipt(&self.updates)
            .and_then(|staged| staged.ready_dir(&self.updates))
            .ok_or_else(|| UpdateError::verification("No staged app"))?;
        let identity = bundle::find_app_bundle(&ready.join("unpacked"))
            .and_then(|app| bundle::read_plist_identity_with_key(&app, "CFBundleVersion"));
        if identity.is_ok_and(|(id, build)| id == self.config.bundle_id && build == version) {
            return Ok(());
        }
        receipt::clear_staged_receipt(&self.updates);
        if ready.parent() == Some(&platform.stage_root()) {
            fs::remove_dir_all(ready).ok();
        }
        Err(UpdateError::verification("Unexpected staged version"))
    }

    fn record_failed_install(&self, store: &dyn UpdateStore) -> Result<(), UpdateError> {
        let current = &self.config.current_version;
        let failure = receipt::peek_apply_failure_info(&self.updates);
        store.modify(&mut |data| {
            let cleared = data.clear_failed_apply_if_succeeded(current);
            match &failure {
                Some(failure)
                    if !data.is_failure_already_running(
                        current,
                        &failure.version,
                        failure.digest.as_deref(),
                    ) =>
                {
                    data.record_apply_failure(
                        &failure.version,
                        failure.digest.as_deref(),
                        failure.kind,
                    );
                    true
                }
                _ => cleared,
            }
        })?;
        receipt::clear_apply_failure(&self.updates);
        Ok(())
    }
}

pub(super) fn installable(
    data: &StoreData,
    version: &str,
    digest: &str,
    current: &str,
    relaunch: bool,
) -> Result<bool, UpdateError> {
    let failure = data.failed_apply.as_ref();
    let failed = failure.is_some_and(|failure| failure.matches_build(version, Some(digest)));
    Ok(feed::sequence(version)? > feed::sequence(current)? && (relaunch || !failed))
}
