# SuperDownloader Hardening And Release Optimization Implementation Plan

> **For Codex:** Implement this plan task-by-task in the current working tree and verify each task before continuing.

**Goal:** Make releases reproducible, make process and parsing lifecycles deterministic, and remove the user-facing regressions found in the current working-tree review.

**Architecture:** Keep the existing Tauri command boundary and Zustand store. Introduce small Rust modules for sidecar lifecycle and task persistence, use explicit cancellation tokens for parse processes, serialize access while yt-dlp updates, and keep the URL input as an explicit form action with optional paste-triggered parsing.

**Tech Stack:** Rust 2021, Tokio, Tauri 2, React 19, TypeScript, Zustand, PowerShell 5.1, Node test runner.

---

### Task 1: Reproducible sidecar provisioning

**Files:**
- Create: `scripts/prepare-sidecars.ps1`
- Create: `src-tauri/sidecars/manifest.json`
- Modify: `package.json`
- Replace: `README.md`

**Steps:**
1. Record fixed yt-dlp, Deno, and FFmpeg artifact URLs plus SHA256 values.
2. Implement cache download, checksum validation, archive extraction, and final-file validation in PowerShell 5.1-compatible syntax.
3. Add `npm run prepare:sidecars` and `npm run verify:sidecars` commands.
4. Run verification against the existing binaries.
5. Test a clean temporary destination populated only through the script.

### Task 2: Download process shutdown

**Files:**
- Modify: `src-tauri/src/downloader.rs`
- Modify: `src-tauri/src/lib.rs`

**Steps:**
1. Add a failing test for enumerating and draining active process IDs.
2. Add `kill_on_drop(true)` to Tokio child commands.
3. Expose an async manager shutdown method that sends cancellation and terminates every active process tree.
4. Connect Tauri exit handling to manager shutdown without blocking the UI event loop indefinitely.
5. Run focused Rust tests and Clippy.

### Task 3: Deterministic URL parsing

**Files:**
- Modify: `src-tauri/src/downloader.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src/components/UrlInput.tsx`
- Modify: `src/stores/downloadStore.ts`

**Steps:**
1. Replace change-only auto parsing with an explicit form submit and Enter support; paste may submit immediately.
2. Track one parse process in the manager and terminate it before starting the next request.
3. Add a `cancel_parse` command used when input is cleared or replaced.
4. Keep request generation checks in the store as a second line of defense.
5. Add Rust cancellation tests and frontend state tests.

### Task 4: Browser authentication fallback

**Files:**
- Modify: `src-tauri/src/downloader.rs`
- Modify: `src/stores/downloadStore.ts`
- Test: `src/stores/downloadStore.test.ts`

**Steps:**
1. Preserve the authentication marker when a browser-backed retry still needs login.
2. Keep the attempted browser and authentication URL in UI state after failures.
3. Ensure users can switch from Chrome to Edge without editing the URL.
4. Add tests for initial auth failure, browser failure, and successful fallback.

### Task 5: Atomic and serialized yt-dlp updates

**Files:**
- Create: `src-tauri/src/sidecar.rs`
- Modify: `src-tauri/src/downloader.rs`
- Modify: `src-tauri/src/lib.rs`

**Steps:**
1. Move sidecar discovery and version handling into `sidecar.rs`.
2. Replace direct managed-binary copies with temporary-file validation and atomic rename.
3. Guard yt-dlp update, parse, and download process creation with a shared read/write lock.
4. Prevent concurrent manual and startup update commands.
5. Add tests for failed copies and version selection.

### Task 6: Playlist identity

**Files:**
- Modify: `src-tauri/src/downloader.rs`
- Modify: `src/stores/downloadStore.ts`

**Steps:**
1. Add separate playlist title and first-entry title fields to `VideoInfo`.
2. Display the correct title for single-item and entire-playlist actions.
3. Persist the playlist title for batch task history.
4. Update playlist parsing tests.

### Task 7: Persistence and regression coverage

**Files:**
- Create: `src-tauri/src/task_store.rs`
- Create: `src/stores/downloadStore.test.ts`
- Modify: `src-tauri/src/downloader.rs`
- Modify: `package.json`

**Steps:**
1. Move task history reads and writes into a focused module.
2. Write through a temporary file and atomically replace history/config data.
3. Add the Node TypeScript test setup using the existing TypeScript toolchain.
4. Cover parse generations, authentication state, reparse behavior, and event refresh ordering.
5. Run all frontend and Rust tests.

### Task 8: Release and UI verification

**Files:**
- Modify only files required by failures found during verification.

**Steps:**
1. Run `npm run build` and frontend tests.
2. Run `cargo fmt --check`, strict Clippy, and all Rust tests.
3. Run sidecar verification and a debug NSIS build.
4. Launch the Tauri application and verify URL submit, same-URL reparse, authentication controls, settings, and task actions.
5. Confirm tracked changes do not include generated binaries, caches, or build output.
