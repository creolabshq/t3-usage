use crate::{ID, NAME};
use rune_update::{
    MacTeamPolicy,
    config::UpdaterConfig,
    feed::{CheckCtx, FeedCandidate, FeedOutcome, StaticJsonFeed},
    model::{InstallKind, TargetArch, TargetOs, TargetPlatform, UpdateError},
    store::UpdateStore,
    transport::Transport,
    trust::{SignatureMode, TargetSigningMeta, TrustPolicy},
};

pub(super) const RELEASES: &str = "https://github.com/creolabshq/t3-usage/releases";
const ZIP: &str = "darwin-aarch64";
const DMG: &str = "macos-arm64-dmg";

pub(super) fn config(version: &str, key: [u8; 32], team: &str) -> UpdaterConfig {
    UpdaterConfig {
        bundle_id: ID.into(),
        prewarm: false,
        trust: TrustPolicy {
            ed25519_public_keys: vec![key],
            signature_mode: SignatureMode::Required,
            enforce_monotonic_sequence: true,
            mac_team: MacTeamPolicy::TeamId(team.into()),
            ..Default::default()
        },
        ..UpdaterConfig::new(NAME, version)
    }
}

pub(super) fn installer(version: &str) -> String {
    asset(version, "dmg")
}

fn asset(version: &str, extension: &str) -> String {
    format!("{RELEASES}/download/v{version}/t3-usage-mac-arm64.{extension}")
}

fn invalid() -> UpdateError {
    UpdateError::verification("Invalid t3-usage release")
}

pub(super) fn sequence(version: &str) -> Result<u64, UpdateError> {
    let mut parts = version.split('.');
    let mut next = || parts.next()?.parse::<u64>().ok();
    let (Some(major), Some(minor), Some(patch)) = (next(), next(), next()) else {
        return Err(invalid());
    };
    if minor >= 1000 || patch >= 1000 || version != format!("{major}.{minor}.{patch}") {
        return Err(invalid());
    }
    major
        .checked_mul(1_000_000)
        .and_then(|n| n.checked_add(minor * 1000 + patch))
        .ok_or_else(invalid)
}

fn validate_manifest(body: &str) -> Result<(), UpdateError> {
    let options = rune_json::ParseOptions::new().reject_duplicate_keys(true);
    let document = rune_json::parse_with(body, options).map_err(|_| invalid())?;
    let root = document.root();
    let release = root.get("release").ok_or_else(invalid)?;
    if root.get("schema").and_then(|schema| schema.as_u64()) != Some(1) {
        return Err(invalid());
    }
    for entry in [root, release] {
        for field in ["draft", "prerelease"] {
            if entry
                .get(field)
                .is_some_and(|flag| flag.as_bool() != Some(false))
            {
                return Err(invalid());
            }
        }
    }
    let targets = release.get("targets").ok_or_else(invalid)?;
    for key in [ZIP, DMG] {
        let target = targets.get(key).ok_or_else(invalid)?;
        if target.get("sha256").is_none()
            || ["checksum", "sha512", "patches"]
                .iter()
                .any(|field| target.get(field).is_some())
        {
            return Err(invalid());
        }
    }
    Ok(())
}

pub(super) fn latest(
    config: &UpdaterConfig,
    transport: &dyn Transport,
    store: &dyn UpdateStore,
) -> Result<Option<Box<FeedCandidate>>, UpdateError> {
    let feed = StaticJsonFeed::new(format!("{RELEASES}/latest/download/latest.json"))
        .with_expected_identity(NAME, "desktop", "stable");
    let any_release = "0.0.0";
    let context = CheckCtx {
        transport,
        platform: TargetPlatform {
            os: TargetOs::Macos,
            arch: TargetArch::Aarch64,
            install: InstallKind::MacosApp,
        },
        current_version: any_release,
        installed_sha256: None,
        build_channel: config.build_channel,
        feed_channel: &config.feed_channel,
        rollout_bucket: 0,
        preferred_targets: &[ZIP, DMG],
        cache: None,
    };
    let manifest = context.fetch_manifest_cached(
        feed.manifest_url(),
        &[("User-Agent".into(), config.effective_user_agent())],
    )?;
    validate_manifest(&manifest.body)?;
    let FeedOutcome::Available(mut candidate) = feed.parse_body(&manifest.body, &context, false)?
    else {
        return Err(invalid());
    };
    let version = &candidate.offer.version;
    let number = sequence(version)?;
    let current = sequence(&config.current_version)?;
    if number == 0
        || candidate.offer.sequence != Some(number)
        || candidate.target_key != ZIP
        || candidate.fallback_target_key.take().as_deref() != Some(DMG)
        || candidate.required
        || candidate.rollout_percent != 100
    {
        return Err(invalid());
    }
    let zip = candidate.offer.payload.as_ref().ok_or_else(invalid)?;
    let dmg = candidate.fallback.take().ok_or_else(invalid)?;
    if dmg.url != installer(version) || zip.url != asset(version, "zip") {
        return Err(invalid());
    }
    let mut state = store.load()?;
    let mut changed = false;
    for (target_key, payload, scope) in
        [(ZIP, zip, "stable"), (DMG, &dmg, "stable/macos-arm64-dmg")]
    {
        let next = config
            .trust
            .verify_target(
                TargetSigningMeta {
                    app: &candidate.app,
                    artifact: &candidate.artifact,
                    channel: &candidate.channel,
                    sequence: number,
                    version,
                    target_key,
                    size: payload.size,
                    checksum: payload.checksum,
                },
                payload.signature.as_deref(),
                state.sequence_for_channel(scope, "stable"),
            )?
            .ok_or_else(invalid)?;
        changed |= state.record_channel_sequence(scope, "stable", next);
    }
    if changed {
        store.save(&state)?;
    }
    Ok((number > current).then_some(candidate))
}
