# Windows GitHub Updater Design

## Goal

Use GitHub Releases as the single source of Windows installer and updater
artifacts so publishing a version requires only preparing the version, pushing
its commit, and pushing a matching Git tag.

## Release Architecture

Stable releases are triggered by tags matching `v*`. A Windows GitHub Actions
runner validates that the tag matches the versions recorded in `package.json`,
`package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, and
`src-tauri/tauri.conf.json`. It then installs the locked Node and Rust
dependencies, verifies the pinned sidecars, and runs a signed Tauri NSIS build.

`tauri-apps/tauri-action` creates and publishes the GitHub Release. The release
contains the normal NSIS installer, the signed updater artifact, its signature,
and `latest.json`. The application checks the stable-release endpoint:

```text
https://github.com/luhui1hao/SuperDownloader/releases/latest/download/latest.json
```

GitHub Actions stores `TAURI_SIGNING_PRIVATE_KEY` and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` as repository secrets. Only the matching
public key is committed in `src-tauri/tauri.conf.json`. The local backup of the
private key remains under the ignored `.cache` directory and is never printed
or committed.

## Version Management

A Node release script accepts a strict semantic version without the leading
`v`. It updates every application version file as one operation. A `--check`
mode performs no writes and fails if the supplied version differs from any
tracked version; GitHub Actions uses this mode before building.

The intended release sequence is:

```powershell
npm run release:prepare -- 0.2.3
npm test
git add -A
git commit -m "chore: release v0.2.3"
git tag v0.2.3
git push origin master v0.2.3
```

## Client Flow

The existing Settings update control remains user initiated. It checks
`latest.json`, reports when the installed version is current, downloads a newer
signed package with progress updates, and invokes Tauri's passive Windows
installer. Startup does not automatically download or install updates.

The Settings view displays the installed version and separates the checking,
downloading, installing, success, and error states. Network failures and invalid
signatures are shown as actionable messages while leaving the installed build
untouched.

## Verification

Automated tests cover strict version validation, synchronized version writes,
tag/version mismatch detection, and client update results. Local verification
includes frontend tests, TypeScript/Vite build, Rust formatting and tests, and a
signed NSIS build. The final end-to-end check publishes a Windows release and
confirms that its `latest.json` references downloadable assets accepted by the
configured updater public key.
