# Douyin Note Image Support Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Make Douyin short links that resolve to `/note/<id>` downloadable as current-image or all-image tasks.

**Architecture:** Add a trusted yt-dlp extractor plugin dedicated to Douyin note URLs. It maps the authenticated detail API's image list into the existing image-playlist contract, allowing the Rust task manager and React image controls to remain unchanged.

**Tech Stack:** yt-dlp extractor plugins (Python), Rust/Tauri, React/TypeScript, Vitest, Cargo tests.

---

### Task 1: Lock down the failure

**Files:**
- Modify: `src-tauri/src/downloader.rs`

**Steps:**
1. Add a regression assertion that the bundled plugin directory is always passed to parse and download commands.
2. Run the reported short URL through yt-dlp and capture the current `Unsupported URL: .../note/...` failure.
3. Record the direct note ID and expected image count of two.

### Task 2: Add the Douyin note extractor

**Files:**
- Create: `src-tauri/yt-dlp-plugins/superdownloader/yt_dlp_plugins/extractor/superdownloader_douyin_note.py`

**Steps:**
1. Match only canonical Douyin `/note/<numeric-id>` URLs.
2. Request `aweme/v1/web/aweme/detail` with the existing yt-dlp cookie jar and Douyin Referer.
3. Validate `status_code`, `aweme_detail`, and a non-empty image list.
4. Return a playlist whose entries expose one `image` format, original dimensions, thumbnail, author metadata, and playlist index.
5. Run yt-dlp against the reported short URL and verify it now returns two image entries.

### Task 3: Verify current and all-image downloads

**Files:**
- Modify: `src-tauri/src/downloader.rs` only if a generic image-task gap is exposed
- Test: `src-tauri/src/downloader.rs`

**Steps:**
1. Parse the short URL and assert image media type, count two, and current index one.
2. Download playlist items one and two independently using the same parameters as the app.
3. Verify both files have valid image headers, distinct numbered paths, and the API-reported dimensions.
4. Preserve the existing Instagram image behavior.

### Task 4: Full verification and packaging

**Files:**
- Modify: `README.md`

**Steps:**
1. Document Douyin image-note support next to Instagram image support.
2. Run `npm test` and `npm run build`.
3. Run `cargo test --manifest-path src-tauri/Cargo.toml`.
4. Run `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings`.
5. Build or inspect release resources and verify the Douyin plugin is bundled byte-for-byte.

No commit is included because the workspace already contains unrelated user changes and the user did not request a commit.
