# Instagram Image Support Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add self-contained Instagram single-image and carousel downloads with current-image and download-all actions.

**Architecture:** Extend yt-dlp's built-in Instagram extractor through its official plugin mechanism so image candidates become downloadable formats while existing video behavior remains unchanged. Carry media type and carousel index through the Rust/Tauri API, and create one indexed yt-dlp task per image for batch downloads.

**Tech Stack:** Python yt-dlp extractor plugin, Rust/Tokio/Tauri, React/TypeScript/Zustand, Vitest, Cargo tests.

---

### Task 1: Add the Instagram image extractor plugin

**Files:**
- Create: `src-tauri/yt-dlp-plugins/yt_dlp_plugins/extractor/superdownloader_instagram.py`
- Modify: `src-tauri/src/sidecar.rs`
- Modify: `src-tauri/src/downloader.rs`
- Test: `src-tauri/src/downloader.rs`

**Step 1: Write the failing test**

Add tests asserting that yt-dlp arguments contain `--plugin-dirs` and that an Instagram URL with `img_index=2` produces `--playlist-items 2` rather than `--playlist-end 1`.

**Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml instagram -- --nocapture`

Expected: FAIL because plugin path and indexed playlist argument helpers do not exist.

**Step 3: Write minimal implementation**

Create a plugin subclass of `InstagramIE` with `plugin_name="superdownloader"`. Call the parent `_extract_product_media`; when it returns no formats, map valid `image_versions2.candidates` to formats containing URL, `format_id`, extension, dimensions, `vcodec="none"`, `acodec="none"`, and a stable `format_note="image"`. Add a sidecar helper that locates the bundled/development plugin root and append it to every yt-dlp invocation.

**Step 4: Run test and live parse**

Run the focused Cargo test, then:

`src-tauri/sidecars/yt-dlp-x86_64-pc-windows-msvc.exe --plugin-dirs src-tauri/yt-dlp-plugins --dump-single-json --no-download --playlist-items 1 "https://www.instagram.com/p/DVC9w-nEm2o/"`

Expected: exit 0 with one image entry and at least one `.jpg`/`.webp` format.

### Task 2: Model image media and indexed downloads

**Files:**
- Modify: `src-tauri/src/downloader.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/src/downloader.rs`

**Step 1: Write failing model tests**

Add fixtures for an image entry and a two-item Instagram playlist. Assert `media_type == Image`, `current_index == 2`, and `playlist_count == 2`. Add an argument test asserting an indexed job contains `--playlist-items 2` and downloads a single output.

**Step 2: Run tests to verify failure**

Run: `cargo test --manifest-path src-tauri/Cargo.toml image_media -- --nocapture`

Expected: FAIL because the fields and indexed job data are absent.

**Step 3: Implement the model and commands**

Add a serialized `MediaType` enum (`Video`, `Image`) and `current_index` to `VideoInfo`. Add `playlist_index` to image-capable jobs/tasks with serde defaults for existing task history. Add `start_image_download` accepting `all: bool`; create one task for the current index or one task per index. Reuse yt-dlp execution and pass `--playlist-items` for each task.

**Step 4: Verify focused and full backend tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`

Expected: all tests pass.

### Task 3: Add image-specific UI actions

**Files:**
- Modify: `src/stores/downloadStore.ts`
- Modify: `src/stores/downloadStore.test.ts`
- Modify: `src/components/FormatPicker.tsx`
- Modify: `src/components/TaskItem.tsx`
- Modify: `src/components/History.tsx`

**Step 1: Write failing store tests**

Add image `VideoInfo` and verify `startImageDownload` invokes `start_image_download` with the source URL, current index, item count, and `all` flag. Verify batch response refreshes tasks.

**Step 2: Run tests to verify failure**

Run: `npm test -- src/stores/downloadStore.test.ts`

Expected: FAIL because the action and media fields are missing.

**Step 3: Implement UI behavior**

Extend TypeScript types. For image media, render image count/current position, “下载图片” for single-image posts, and “下载当前图片” plus “下载全部图片” for carousels. Hide video/audio format groups. Give image tasks an image label/icon while preserving task controls.

**Step 4: Verify frontend**

Run: `npm test -- src/stores/downloadStore.test.ts` and `npm run build`.

Expected: tests and TypeScript/Vite build pass.

### Task 4: Bundle the trusted plugin cross-platform

**Files:**
- Modify: `src-tauri/tauri.conf.json`
- Modify: `src-tauri/tauri.macos.conf.json`
- Modify: `README.md`

**Step 1: Add plugin resources**

Bundle `yt-dlp-plugins` as a Tauri resource in Windows and macOS packages. Resolve both development and installed resource layouts without relying on the current working directory.

**Step 2: Document support**

Update the README to state that Instagram single images and carousels are supported and explain current/all behavior.

**Step 3: Verify packaging configuration**

Run: `npm run verify:sidecars` and `npm run tauri -- build --config src-tauri/tauri.package.conf.json --bundles nsis` where build time permits.

Expected: resource paths resolve and the installer contains the plugin.

### Task 5: End-to-end regression and cleanup

**Files:**
- Modify only files required by failures found during verification.

**Step 1: Run the exact regression**

Parse `https://www.instagram.com/p/DVC9w-nEm2o/?img_index=1`, download current, then download all into a temporary directory.

Expected: current creates one original image; all creates two distinct image files; every command exits 0.

**Step 2: Run the full suite**

Run:

- `npm test`
- `npm run build`
- `cargo test --manifest-path src-tauri/Cargo.toml`
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings`
- `npm run verify:sidecars`

Expected: all commands pass.

**Step 3: Inspect changes**

Run `git diff --check` and confirm no unrelated user changes were overwritten. Do not commit unless explicitly requested by the user.
