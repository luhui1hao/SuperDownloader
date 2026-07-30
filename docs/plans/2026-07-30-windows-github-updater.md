# Windows GitHub Updater Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Publish signed Windows updater packages to GitHub Releases from a version tag and let SuperDownloader install them from Settings.

**Architecture:** Keep Tauri's existing updater plugin and move its endpoint from the local test server to the repository's latest GitHub Release. Add one release-version tool as the authority for synchronized versions, then use a tag-triggered GitHub Actions workflow to validate, sign, build, and publish NSIS updater artifacts.

**Tech Stack:** Tauri 2, Rust 2021, React 19, TypeScript, Node.js test runner, PowerShell, GitHub Actions, `tauri-apps/tauri-action`.

---

### Task 1: Add synchronized release-version tooling

**Files:**
- Create: `scripts/release-version.mjs`
- Create: `scripts/release-version.test.mjs`
- Modify: `package.json`

**Step 1: Write failing release-version tests**

Create temporary fixture copies for the five version files. Assert that a valid
version updates all copies, `--check` detects a mismatch without writing, and
invalid or `v`-prefixed versions are rejected.

**Step 2: Run the focused test and verify failure**

Run: `node --test scripts/release-version.test.mjs`

Expected: FAIL because `release-version.mjs` does not exist.

**Step 3: Implement the minimal version tool**

Use `JSON.parse`/`JSON.stringify` for JSON files. Limit TOML replacement to the
`version` field in the package block whose `name` is `super-downloader`. Export
pure helpers for tests and expose `write` plus `--check` CLI modes.

**Step 4: Add package scripts and rerun tests**

Add `release:prepare` and `test:release` scripts. Run:

```powershell
npm run test:release
npm run release:prepare -- --check 0.2.2
```

Expected: all tests pass and the current checkout reports synchronized `0.2.2`.

**Step 5: Commit**

```powershell
git add package.json scripts/release-version.mjs scripts/release-version.test.mjs
git commit -m "build: add synchronized release versions"
```

### Task 2: Configure the production updater signing identity

**Files:**
- Modify: `.gitignore`
- Modify: `src-tauri/tauri.conf.json`
- Local only: `.cache/super-downloader-updater.key`

**Step 1: Generate a password-protected updater key**

Run Tauri's signer generator with a randomly generated password and write the
private key only below `.cache`. Capture the public key for application config.

**Step 2: Replace the development updater configuration**

Set the GitHub latest-release endpoint and production public key. Remove
`dangerousInsecureTransportProtocol`; retain passive Windows installation.

**Step 3: Assert that no private key is tracked**

Run:

```powershell
git check-ignore .cache/super-downloader-updater.key
git grep -n "TAURI_SIGNING_PRIVATE_KEY"
```

Expected: the key is ignored and only documentation/workflow variable names are
tracked, never the secret value.

**Step 4: Commit**

```powershell
git add .gitignore src-tauri/tauri.conf.json
git commit -m "build: configure GitHub app updates"
```

### Task 3: Add the tag-triggered Windows release workflow

**Files:**
- Create: `.github/workflows/release-windows.yml`
- Create: `scripts/release-workflow.test.mjs`
- Modify: `package.json`

**Step 1: Write failing workflow contract tests**

Assert that the workflow triggers only on `v*` tags, grants `contents: write`,
runs the version check, passes both updater signing secrets, builds only NSIS,
and publishes a non-draft release.

**Step 2: Run the focused test and verify failure**

Run: `node --test scripts/release-workflow.test.mjs`

Expected: FAIL because the workflow does not exist.

**Step 3: Implement the workflow**

Use checkout, Node setup with npm caching, Rust setup, `npm ci`, sidecar
verification, and `tauri-apps/tauri-action`. Validate the tag before any build
and publish stable updater JSON with NSIS preferred.

**Step 4: Rerun contract tests**

Run: `npm run test:release`

Expected: release-version and workflow contract tests pass.

**Step 5: Commit**

```powershell
git add .github/workflows/release-windows.yml package.json scripts/release-workflow.test.mjs
git commit -m "ci: publish signed Windows releases"
```

### Task 4: Improve the Settings update state

**Files:**
- Modify: `src/components/Settings.tsx`
- Modify: `src/stores/downloadStore.ts`
- Modify: `src/stores/downloadStore.test.ts`

**Step 1: Write failing update-state tests**

Mock the updater plugin and cover no update, available update metadata, progress,
installation completion, check failure, and signature/install failure.

**Step 2: Run the focused test and verify failure**

Run: `npm test -- src/stores/downloadStore.test.ts`

Expected: at least the new metadata/status assertions fail.

**Step 3: Implement the state and Settings UI**

Expose the installed application version, preserve release notes when supplied,
and report distinct checking/downloading/installing/completed/error messages.
Keep installation user initiated and retain the stable control dimensions.

**Step 4: Rerun frontend tests and build**

```powershell
npm test
npm run build
```

Expected: all tests and the production frontend build pass.

**Step 5: Commit**

```powershell
git add src/components/Settings.tsx src/stores/downloadStore.ts src/stores/downloadStore.test.ts
git commit -m "feat: improve application update status"
```

### Task 5: Document and verify the release operation

**Files:**
- Modify: `README.md`

**Step 1: Replace local-only updater guidance**

Document one-time GitHub secret setup, version preparation, commit/tag commands,
release asset expectations, key backup, and recovery/rotation constraints.

**Step 2: Run the complete local verification**

```powershell
npm run test:release
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
git diff --check
```

Expected: all commands pass.

**Step 3: Build a signed NSIS updater locally**

Load the ignored production private key/password into process environment
variables and run `npm run tauri build -- --bundles nsis`.

Expected: an NSIS installer and its updater signature are generated.

**Step 4: Configure GitHub and publish the first release**

Set `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` through
GitHub's encrypted secrets, prepare the next patch version, commit it, and push
the matching tag.

**Step 5: Verify GitHub release assets**

Confirm the workflow succeeds and the published `latest.json` version, platform
URL, and signature match the release. Download the public endpoint and confirm
that every referenced asset returns successfully.

**Step 6: Commit documentation**

```powershell
git add README.md docs/plans/2026-07-30-windows-github-updater-design.md docs/plans/2026-07-30-windows-github-updater.md
git commit -m "docs: document Windows release management"
```
