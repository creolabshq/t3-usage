# Release t3-usage

The [Release workflow](../.github/workflows/release.yml) publishes one version of t3-usage for macOS on Apple Silicon, from `main`. It makes the installer and the update from the same signed app. There is no server: the latest GitHub release holds the signed `latest.json` that installed copies read. Ubuntu and Windows have no release yet.

## What the workflow does

1. **Build.** A runner without secrets finds the highest `vX.Y.Z` tag, increases it and writes the version into `Cargo.toml`. It builds the app, Rune's signing tool and the `verify-manifest` example, and records the SHA-256 of the archive.
2. **Sign.** This job starts only after you approve the `release` environment. It signs the app with the Developer ID certificate, then notarizes and staples it. That exact app goes into the ZIP and the DMG. The job signs, notarizes and staples the DMG too. It signs `latest.json` with the update key and writes `SHA256SUMS`.
3. **Check.** On macOS 15 and macOS 26, [`scripts/check-release`](../scripts/check-release) checks the checksums, the signature and contents of the manifest, the notarized DMG, and that the DMG and the ZIP hold the same app. It also checks the signature, libraries, entitlements and Gatekeeper approval of that app.
4. **Publish.** This job can write to the repository but has no signing secrets. It stops if the version exists. It uploads a draft and compares GitHub's size and SHA-256 of each file with the signed files. It publishes the release without making it latest, downloads the public files and checks them again. Only then does it mark the release latest.

| File | Purpose | Target in `latest.json` |
| --- | --- | --- |
| `t3-usage-mac-arm64.dmg` | First installation, and reinstallation if an update fails | `macos-arm64-dmg` |
| `t3-usage-mac-arm64.zip` | The app for updates | `darwin-aarch64` |
| `latest.json` | The signed update manifest | |
| `SHA256SUMS` | Manual checks of the other three files | |

### Versions

The first release is 0.0.1, 0.1.0 or 1.0.0, for `patch`, `minor` or `major`. The update sequence is major × 1,000,000 + minor × 1,000 + patch, so the workflow refuses a minor or patch of 1000 or more.

The `Cargo.toml` in the repository keeps its version. Only the release build changes it.

### Every release keeps every target

A copy of t3-usage reads only the targets of its own system and ignores the others. You can thus add Ubuntu and Windows to the same `latest.json` later.

But a copy on macOS refuses a `latest.json` without `darwin-aarch64` and `macos-arm64-dmg`. **After a target is published, every later release must contain it**, even if nothing changed for that system. Without it, those copies get no updates until a release has it again.

## Set up the repository

Do these steps once, from a folder outside the repository.

1. Create the `release` environment. You approve each release, and only `main` can use it.

   ```sh
   gh api -X PUT repos/creolabshq/t3-usage/environments/release --input - <<JSON
   {
     "reviewers": [{ "type": "User", "id": $(gh api user --jq .id) }],
     "deployment_branch_policy": { "protected_branches": false, "custom_branch_policies": true }
   }
   JSON
   gh api repos/creolabshq/t3-usage/environments/release/deployment-branch-policies -f name=main
   ```

2. Add the Apple values. `gh` asks for each value that the command does not contain.

   ```sh
   base64 -i DeveloperID.p12 | gh secret set DEVELOPER_ID_CERTIFICATE --env release -R creolabshq/t3-usage
   gh secret set DEVELOPER_ID_CERTIFICATE_PASSWORD --env release -R creolabshq/t3-usage
   gh secret set APP_STORE_CONNECT_KEY --env release -R creolabshq/t3-usage < AuthKey_ABC123.p8
   gh secret set APP_STORE_CONNECT_KEY_ID --env release -R creolabshq/t3-usage
   gh secret set APP_STORE_CONNECT_ISSUER_ID --env release -R creolabshq/t3-usage
   gh variable set APPLE_TEAM_ID -R creolabshq/t3-usage
   ```

   | Name | Value |
   | --- | --- |
   | `DEVELOPER_ID_CERTIFICATE` | A `.p12` export of the Developer ID Application certificate and its private key, in Base64 |
   | `DEVELOPER_ID_CERTIFICATE_PASSWORD` | The password of that `.p12` file |
   | `APP_STORE_CONNECT_KEY` | The contents of the App Store Connect API key |
   | `APP_STORE_CONNECT_KEY_ID` | The ID of that key |
   | `APP_STORE_CONNECT_ISSUER_ID` | The issuer ID of that key |
   | `APPLE_TEAM_ID` | The 10-character Team ID of the certificate |

3. Create the update key. See the next section.
4. Turn on release immutability, so that nobody can replace a published file.

   ```sh
   gh api -X PUT repos/creolabshq/t3-usage/immutable-releases
   ```

### Create the update key

t3-usage has its own Ed25519 key. Do not use the key of another app.

1. In the repository, install Rune's signing tool from the revision that the app uses.

   ```sh
   cargo install --locked --git https://github.com/anomalyco/rune \
     --rev "$(grep -o 'anomalyco/rune?rev=[0-9a-f]*' Cargo.lock | sort -u | cut -d = -f 2)" \
     rune-update --no-default-features --features manifest-sign --bin rune-update-sign
   ```

2. In a folder outside the repository, create the key. The command writes the seed to the file and prints only the public key.

   ```sh
   rune-update-sign keygen --out t3-usage-update.seed
   ```

3. Save `t3-usage-update.seed` in 1Password as **t3-usage update signing seed**.
4. Add the seed as a secret and the public key as a variable. When `gh` asks for the variable, paste the `public_key_base64` value that `keygen` printed.

   ```sh
   gh secret set UPDATE_SIGNING_SEED --env release -R creolabshq/t3-usage < t3-usage-update.seed
   gh variable set UPDATE_PUBLIC_KEY -R creolabshq/t3-usage
   ```

5. Delete `t3-usage-update.seed`.

Installed copies accept only updates signed with this key. If the seed is lost, no update can reach them, and every user must reinstall t3-usage from a DMG that trusts a new key. Keep the copy in 1Password.

## Publish a release

1. Start the workflow on `main`.

   ```sh
   gh workflow run release.yml -R creolabshq/t3-usage -f bump=patch -f notes="$(cat notes.md)"
   ```

2. When the **sign** job waits, open the run in **Actions** and approve the `release` environment. Do not merge into `main` until the workflow ends: if a workflow file changes in between, GitHub refuses the release.
3. When the workflow is green, the release is latest. Installed copies find it within an hour.

### If a release stops

Published files cannot be replaced. To fix a bad release, publish a higher version.

| Where it stops | Result | Next step |
| --- | --- | --- |
| Build, sign or check | Nothing is published. | Fix the cause and start the workflow again. |
| Upload | A draft can remain. The latest release does not change. | If there is a draft, delete it with `gh release delete vX.Y.Z -R creolabshq/t3-usage`. Then start again. |
| Check of the published files | The release is public but not latest. | Publish a higher version with the fix. |
| Check of the latest links | The release is latest, but a link does not lead to it yet. | Open the links. If one still fails, publish a higher version. |

## What an installed copy checks

A copy looks for a release soon after it starts, then every hour. If it refuses a release, it waits a day. Before it offers an update, it checks that:

- the update key signed the manifest, for t3-usage, the `stable` channel, this version and these two files;
- the version is not older than one that it already accepted;
- the ZIP has the signed size and SHA-256;
- the app has the bundle ID, the version and the Apple team of t3-usage, and Gatekeeper accepts it.

It checks the app again before it installs it. If the new version does not open after **Restart to update**, the previous version comes back and no longer installs that release when it quits. Nothing watches an update installed on quit: if that version does not open, the user must reinstall t3-usage from a DMG.
