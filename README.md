<div align="center">
  <img src="src-tauri/icons/icon.png" alt="SuperDownloader Icon" width="112" height="112" />

  <h1>SuperDownloader</h1>

  <p>
    A fast, modern desktop &amp; mobile media downloader built with a unified <strong>Rust</strong> core, <strong>Tauri 2</strong>, <strong>React</strong>, <strong>Jetpack Compose</strong>, <strong>SwiftUI</strong>, and <strong>yt-dlp</strong>.
  </p>

  <p>
    English | <a href="README.zh-CN.md">简体中文</a>
  </p>

  <p>
    <a href="https://github.com/luhui1hao/SuperDownloader/releases/latest">
      <img src="https://img.shields.io/github/v/release/luhui1hao/SuperDownloader?label=Release&color=c96442&style=flat-square" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/App-v0.4.3-d97757?style=flat-square" alt="App Version v0.4.3" />
    <img src="https://img.shields.io/badge/Extension-v2.3.3-3f7d58?style=flat-square" alt="Browser Extension v2.3.3" />
    <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android%20%7C%20iOS-4b5563?style=flat-square" alt="Platforms" />
    <img src="https://img.shields.io/badge/Tauri-2.0-24c8db?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2" />
    <img src="https://img.shields.io/badge/UniFFI-Android%20%7C%20iOS-7c3aed?style=flat-square" alt="UniFFI Mobile" />
    <img src="https://img.shields.io/badge/React-19-61dafb?style=flat-square&logo=react&logoColor=black" alt="React 19" />
    <img src="https://img.shields.io/badge/Rust-Stable-dea584?style=flat-square&logo=rust&logoColor=black" alt="Rust" />
  </p>
</div>

---

## Overview

**SuperDownloader** is an all-in-one media &amp; file downloader across **Desktop (Windows / macOS)** and **Mobile (Android / iOS)** powered by a shared Cargo workspace (`crates/sd-core` + `crates/sd-ffi`).

- **Desktop (Tauri 2 + React 19)**: Bundles verified **yt-dlp**, **FFmpeg**, and **Deno** sidecars (plus built-in image extractor plugins) alongside the shared Rust core, supporting 1800+ sites, multi-lane direct files, BT/magnet links, and a companion Chrome extension.
- **Mobile (Native Android Jetpack Compose &amp; iOS SwiftUI)**: Runs **100% on-device** with zero server or desktop dependency via Mozilla **UniFFI**, featuring pure-Rust extractors, concurrent direct &amp; HLS (`.m3u8`) transfer, native lossless muxing (`MediaMuxer` / `AVMutableComposition`), system Share Sheet integration, built-in WebView session login, and direct Gallery / Photos (including Live Photo) saving.

## Screenshots

<p align="center">
  <img src="docs/screenshots/main-downloads.png" alt="SuperDownloader Main Download Interface" width="100%" />
  <br />
  <em>Media URL parsing, quality selection, multi-fragment progress tracking, and collapsible task groups</em>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/file-downloads.png" alt="Direct File and BT Downloads" width="100%" />
      <br />
      <em>Multi-lane parallel HTTP/HTTPS direct file &amp; BT downloads</em>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/settings.png" alt="Settings Workspace" width="100%" />
      <br />
      <em>Settings workspace: storage, concurrency, proxy, browser sync &amp; updates</em>
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/browser-extension.png" alt="Chrome Browser Extension Popup" width="320" />
  <br />
  <em>Bundled Chrome Extension (v2.2.0): one-click silent downloads, live queue, stream sniffing &amp; automatic login session sync</em>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/mobile-android-home.png" alt="SuperDownloader Android Main Workspace" width="260" />
      <br />
      <em>Android (Jetpack Compose): unified warm editorial UI with smart share-text URL extraction</em>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/mobile-android-share.png" alt="SuperDownloader Android Share Sheet" width="260" />
      <br />
      <em>Android Share Sheet: translucent bottom sheet parsing &amp; saving straight to Gallery</em>
    </td>
  </tr>
</table>

## Highlights & Supported Platforms

- **1800+ Media Sites Out of the Box**: Supports YouTube, Bilibili, Instagram, X (Twitter), TikTok, Douyin, Xiaohongshu, Reddit, and more via bundled yt-dlp + FFmpeg + Deno.
- **Image Posts & Carousels**:
  - **Instagram**: Supports videos, Reels, single photos, carousels, `/share/...` links, and Stories (when signed in). Follows `img_index` in shared URLs and offers **Download current image** and **Download all images**, saving each image as an independent numbered task.
  - **X (Twitter)**: Downloads videos, original-quality images (`name=orig`), and GIFs with fast direct-link queuing and automatic task grouping.
  - **Douyin & Xiaohongshu**: Supports short share links and canonical `/note/` URLs with current-image / all-images workflows (plus Live Photo support on mobile).
- **Advanced Media & Batch Workflows (Desktop)**:
  - **Post-Processing & Extraction**: Audio-only extraction (`MP3` / `M4A` / `FLAC`), subtitle download & embedding (including auto-generated captions), time-range clipping, SponsorBlock segment removal, and compatible MP4 preference.
  - **Batch, Playlist & Subscriptions**: Multi-URL batch import, selective playlist item picker, clipboard link detection toast, duplicate download checks, per-task diagnostics, and periodic channel/playlist **Subscriptions**.
  - **Desktop Experience**: System tray with live download status, native OS completion notifications, Light / Dark / System themes, and bilingual UI (`English` / `简体中文`).
- **Bundled Chrome Extension (`v2.2.0`)**:
  - Injects native-feeling one-click download buttons directly into YouTube, Instagram, X, Reddit, Douyin, Bilibili, and Xiaohongshu pages (plus a floating button on other media pages).
  - Supports silent background downloads by default, or hold `Option` / `Alt` while clicking to open the desktop quality picker.
  - Takes over large browser file downloads into the multi-lane engine, sniffs in-page `.m3u8` / MP4 media streams, and synchronizes Chrome login sessions locally (YouTube, Instagram, X, Reddit, Bilibili, Douyin, and Xiaohongshu) while Chrome is open.
- **Parallel Direct File & BT Downloads**: Multi-lane HTTP/HTTPS file downloading with pause/resume support, plus magnet link handling via qBittorrent / aria2 integration.
- **Smart Task & History Management**:
  - Collapsible task groups for multi-image / batch downloads with quick folder open and group retry.
  - Detailed file metadata inspection, task diagnostics, and one-click **Clear invalid records** across Downloads, Files, and History (rechecks local file existence while preserving active, paused, and valid tasks).
- **Signed Auto-Updates & Managed yt-dlp**: One-click in-app updates via GitHub Releases and built-in yt-dlp self-update with proxy support.
- **Shared Rust Core & Native Mobile Apps (`Android` & `iOS`)**:
  - **Unified Workspace (`crates/sd-core` + `crates/sd-ffi`)**: Shares domain models, atomic file persistence, proxy normalization, multi-connection HTTP transfer, concurrent HLS (`.m3u8`) segment downloader, and pure-Rust extractors (**Instagram**, X, Xiaohongshu incl. Live Photo, Douyin, Reddit, Zhihu, direct media) across Desktop, Android, and iOS.
  - **100% On-Device Mobile Experience**: Native **Android (Jetpack Compose)** and **iOS (SwiftUI warm editorial UI + in-place Share Extension)** apps using `PlatformBridge` for WebView cookie/anti-bot hydration, zero-FFmpeg hardware muxing (`MediaMuxer` / `AVFoundation`), Foreground Service progress notifications (Android), 16 KB ELF page-size alignment, and direct Gallery / Photos saving (including Live Photos).

## Workspace Structure

```text
SuperDownloader/
├── Cargo.toml                 # Root Cargo Workspace
├── crates/
│   ├── sd-core/               # Shared cross-platform Rust core (extractors, direct & HLS transfer, models)
│   └── sd-ffi/                # Mozilla UniFFI bindings + uniffi-bindgen CLI for Swift & Kotlin
├── src/ & src-tauri/          # Desktop app (Tauri 2 + React 19, consumes sd-core)
├── browser-extension/         # Companion Chrome extension (v2.2.0)
└── mobile/
    ├── android/               # Native Android app (Jetpack Compose, MediaMuxer, MediaStore, Share Sheet)
    └── ios/                   # Native iOS app (SwiftUI, in-place Share Extension, AVFoundation, Live Photo)
```

## Version & Releases

| Component | Version | Notes |
| --- | --- | --- |
| **Desktop App** | `v0.4.3` | Signed Windows (`x64` NSIS), macOS (`aarch64` `.dmg`), and Linux (`.deb` / `AppImage`) |
| **Shared Rust Core & CLI** | `v0.4.3` | `crates/sd-core`, `crates/sd-ffi` (UniFFI Swift / Kotlin), and `crates/sd-cli` (`sd`) |
| **Mobile Apps** | `v0.4.0` | Native Android (`mobile/android`, 16 KB aligned) & iOS (`mobile/ios`, XcodeGen) |
| **Browser Extension** | `v2.3.3` | Bundled in `browser-extension/`, synced automatically via Settings |
| **Release Channel** | [GitHub Releases](https://github.com/luhui1hao/SuperDownloader/releases/latest) | Auto-update endpoint (`latest.json`) |

### Recent Changelog

- **`v0.4.3`**:
  - Fixed the browser extension (`v2.3.3`) download button on X stretching the post action row, which left the Grok icon out of line with the other icons.

- **`v0.4.2`**:
  - Added Douyin Argus extraction and Windows file access retries, with improvements to direct download filenames and cookie isolation.
  - Improved browser extension site handling, download controls, and history.

- **`v0.4.1`**:
  - Fixed YouTube Shorts browser extension (`v2.3.1`) button injection for the updated `extract-action-bar` / `reel-action-bar-view-model` UI so the circular download button mounts directly inside the right-hand vertical action column (above the sound thumbnail) instead of falling back to the bottom-right floating button.
  - Fixed Linux (`.deb` / `AppImage`) and Android (`arm64-v8a` APK) GitHub Actions release workflows and stopped publishing standalone browser extension zip archives to GitHub Releases.

- **`v0.4.0`**:
  - Expanded native pure-Rust `sd-core` extractors to cover **Bilibili**, **YouTube**, **Threads**, **Weibo**, **TikTok**, **Kuaishou**, and **Pinterest** alongside existing sites, with per-site proxy routing rules and a built-in CN-direct preset.
  - Expanded desktop → mobile LAN QR Cookie Sync and Browser Extension (`v2.3.0`) to all **12 login-capable platforms** (Bilibili, YouTube, Douyin, Xiaohongshu, X, Instagram, Threads, Weibo, TikTok, Kuaishou, Pinterest, Reddit), with clickable unsynced platform chips opening browser login pages directly and multi-browser packaging (`scripts/build-extensions.mjs`) + in-page batch collector.
  - Added cross-device LAN file sharing & remote push (`lan_bridge`), encrypted local & WebDAV backup/restore (`sync_backup`), local HTTP API & Webhook automation (`local_api`), standalone `sd-cli`, and Raycast quick-download integration.
  - Added desktop media lightbox, visual clip range bar, FFmpeg media tools, Bilibili danmaku download, Markdown archiving, queue policy / post-queue actions, and Android Quick Settings Tile + iOS Shortcuts / Live Activity support.
  - Added GitHub Actions CI workflow for Linux (`.deb` / `AppImage`), Android (`arm64-v8a` APK), and browser extension release packages.
- **`v0.3.1`**:
  - Added an optional **"Also delete local file(s)"** checkbox in removal confirmation dialogs (single task, group item, entire group, file/BT task, and Clear History), with safety guards preventing deletion of the download root or system directories and automatic cleanup of empty group folders.
  - Optimized GitHub Actions releases with parallel Windows & macOS builds, atomic `latest.json` publishing, and `master` branch Rust/npm/sidecar cache warmup.
- **`v0.3.0`**:
  - Added shared pure-Rust core (`crates/sd-core` + UniFFI `crates/sd-ffi`) and native **iOS** & **Android** apps with in-place Share Sheets, lossless video+audio muxing, and system Gallery saving.
  - Added native pure-Rust **Instagram** extractor in `sd-core` (Reels, posts, carousels with `img_index`, `/share/` short links, and logged-in Stories) with anonymous Polaris GraphQL support and H.264/AAC mobile-friendly stream selection.
  - Added **Desktop → Mobile LAN QR Cookie Sync** with one-time AES-256-GCM end-to-end encryption so iOS & Android can import desktop login sessions without re-entering passwords.
  - Refreshed mobile UI across iOS & Android (`SdTheme`, `SdComponents`, per-site session detection & clearing, MediaStore/Photos format fallback, and improved foreground download service).
  - Added desktop Subscriptions, batch URL import, selective playlist picker, audio extraction (`MP3` / `M4A` / `FLAC`), subtitle download/embed, clip range, SponsorBlock removal, clipboard toast, task diagnostics, system tray, native notifications, theme switching, and bilingual i18n.
  - Upgraded the Chrome extension to `v2.2.0` with large-file download takeover, `.m3u8` / MP4 stream sniffing, and expanded site session sync.
- **`v0.2.5`**:
  - Added X (Twitter) direct original-image & GIF extraction and fast direct-link downloads.
  - Added browser extension one-click silent downloads, task grouping, and automatic extension sync / reveal folder.
  - Refreshed app & extension icons, UI polish, and macOS overlay titlebar (`titleBarStyle: "Overlay"`).
  - Repaired non-standalone managed yt-dlp handling and improved update status UI.
- **`v0.2.4`**:
  - Resolved configured or system proxy for the app updater and extended update download timeout.
  - Added bilingual documentation and release install notes.
- **`v0.2.3`**:
  - Added macOS Apple Silicon CI release workflow, Xiaohongshu extractor, parallel direct file downloads, authenticated Reddit `/s/` share links, and one-click invalid record cleanup.

## Installation

Download the latest installer from [**GitHub Releases**](https://github.com/luhui1hao/SuperDownloader/releases/latest):

### macOS (Apple Silicon)

1. Download `SuperDownloader_*_aarch64.dmg`, open it, and drag `SuperDownloader.app` into **Applications**.
2. Because the app is not notarized with an Apple Developer certificate, macOS may show *"SuperDownloader.app is damaged and can't be opened"* on first launch. Run this command in Terminal to clear the quarantine attribute, then launch the app:

   ```bash
   xattr -cr /Applications/SuperDownloader.app
   ```

### Windows (x64)

1. Download and run `SuperDownloader_*_x64-setup.exe`.
2. If Windows SmartScreen appears, click **More info -> Run anyway**.

### Connecting the Chrome Extension

1. Open **Settings -> Network & Login** (or click **Connect Chrome** when prompted by a login-restricted URL).
2. The app registers its local native messaging host and opens the bundled `browser-extension` folder.
3. In Chrome, go to `chrome://extensions`, enable **Developer mode**, click **Load unpacked**, and select the opened folder.
4. Once loaded, Chrome sessions for YouTube, Instagram, X, Reddit, Bilibili, Douyin, and Xiaohongshu sync locally while Chrome stays open. Cookie-file import and other browser selections remain available as fallbacks.

> **Note on restricted posts**: Logging in does not bypass restrictions that the signed-in account itself cannot view. Confirm your account can access the post in the browser first.

---

## Development

### Requirements

- **Windows**: Windows 10+, Node.js & npm, Rust (`x86_64-pc-windows-msvc`), PowerShell 5.1+
- **macOS**: macOS (Apple Silicon / Intel), Xcode Command Line Tools, Node.js & npm, Rust (run `npm run bootstrap:mac` on a fresh Mac)

### Run Locally

**Windows (PowerShell):**

```powershell
npm install
npm run prepare:sidecars
npm run tauri dev
```

**macOS (Bash/Zsh):**

```bash
npm install
npm run prepare:sidecars:mac
npm run tauri dev
```

The sidecar preparation script downloads fixed releases of `yt-dlp`, `Deno`, and `FFmpeg`, then validates both archives and extracted binaries with SHA256. Downloads are cached under `.cache/sidecars` and binaries remain ignored by Git.

Use `npm run verify:sidecars` on Windows to validate an existing checkout offline.

## Build & Packaging

```powershell
npm run tauri build
```

Tauri runs sidecar preparation before development and production builds so a clean checkout produces the exact sidecar set described by `src-tauri/sidecars/manifest.json`.

The trusted Instagram, Douyin, and Xiaohongshu extractor plugins under `src-tauri/yt-dlp-plugins` are bundled as application resources. They provide original-image formats without requiring Python, `gallery-dl`, or separate installations.

### Release Packages

**Windows** (includes verified `yt-dlp.exe`, `ffmpeg.exe`, `deno.exe`):

```powershell
npm run package:windows
```

Use `npm run package:windows -- -Bundles msi` or `npm run package:windows -- -Bundles both` to choose installer formats. Output is written under `target/release/bundle`.

**macOS** (includes verified official universal `yt-dlp` inside `.app` and `.dmg`; no Homebrew required for end users):

```bash
npm run package:mac
```

To build a universal macOS binary when both Rust targets are installed:

```bash
TAURI_TARGET=universal-apple-darwin npm run package:mac
```

### Mobile Builds (Android & iOS)

See [`mobile/README.md`](mobile/README.md) for full mobile toolchain setup. Quick commands:

**Android (Windows / macOS / Linux):**

```powershell
# Compile 16 KB-aligned Rust .so libraries and regenerate Kotlin UniFFI bindings
powershell -ExecutionPolicy Bypass -File scripts/build-android-core.ps1 -Release -Targets "arm64-v8a,x86_64"

# Build the Android APK (output under mobile/android/app/build/outputs/apk/debug/)
cd mobile/android
.\gradlew.bat assembleDebug
```

**iOS (macOS + Xcode):**

```bash
# Build SuperDownloaderCore.xcframework and regenerate Swift UniFFI bindings
bash scripts/build-ios-core.sh

# Generate and open the Xcode project (Main App + Share Extension)
cd mobile/ios && xcodegen generate && open SuperDownloaderMobile.xcodeproj
```

## Releases & App Updates

Releases are built and published via GitHub Actions (`.github/workflows/release-windows.yml`) whenever a stable `v*` tag is pushed. The workflow validates all project version files, builds signed Windows (`nsis`) and macOS (`aarch64` `app,dmg`) packages, and publishes the installers, updater signatures, and `latest.json`.

When a user selects **Check for updates** in Settings, the app checks:

```text
https://github.com/luhui1hao/SuperDownloader/releases/latest/download/latest.json
```

### One-Time Signing Setup

The production private key and password are stored locally as Git-ignored files:

```text
.cache/super-downloader-updater.key
.cache/super-downloader-updater.password
```

Upload them to encrypted repository secrets via GitHub CLI:

```powershell
gh auth login
Get-Content -LiteralPath ".cache/super-downloader-updater.key" -Raw |
  gh secret set TAURI_SIGNING_PRIVATE_KEY --repo luhui1hao/SuperDownloader
Get-Content -LiteralPath ".cache/super-downloader-updater.password" -Raw |
  gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo luhui1hao/SuperDownloader
```

Back up both files in a secure password manager. GitHub Secrets cannot be read back after upload, and losing either key prevents publishing updates accepted by existing installations.

### Publish a Version

Use a stable semantic version without a leading `v`. `release:prepare` updates `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `crates/sd-core/Cargo.toml`, `crates/sd-ffi/Cargo.toml`, `Cargo.lock`, and `src-tauri/tauri.conf.json` together:

```powershell
npm run release:prepare -- 0.4.1
npm run test:release
npm test
npm run build
git add package.json package-lock.json Cargo.lock src-tauri/Cargo.toml crates/sd-core/Cargo.toml crates/sd-ffi/Cargo.toml crates/sd-cli/Cargo.toml src-tauri/tauri.conf.json
git commit -m "chore: release v0.4.1"
git push origin master
git tag v0.4.1
git push origin v0.4.1
```

The tag must match all project versions or CI stops before building. After CI succeeds, confirm the GitHub Release includes `latest.json`, installers, and `.sig` signatures.

### Local Signed Build

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY=(Get-Content -LiteralPath ".cache/super-downloader-updater.key" -Raw)
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD=(Get-Content -LiteralPath ".cache/super-downloader-updater.password" -Raw)
npm run tauri build -- --bundles nsis
```

Do not rotate the updater key during normal releases; key rotation requires a bridge release signed with the old key embedding the new public key.

## Verification

```powershell
npm test
npm run test:release
npm run build
npm run verify:sidecars
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Offline regression tests for the Instagram, X, Reddit, and YouTube extractors require the pinned Python dependency (`yt-dlp==2026.8.19`) and can be run via:

```bash
python scripts/test-instagram-extractor.py
python scripts/test-twitter-extractor.py
python scripts/test-reddit-extractor.py
python scripts/test-youtube-extractor.py
```

Python is not required to use the packaged application.

## Third-Party Licenses

Third-party license texts bundled with the application are stored in [`src-tauri/sidecars`](src-tauri/sidecars).
