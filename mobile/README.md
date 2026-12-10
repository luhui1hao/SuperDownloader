# SuperDownloader Mobile (iOS & Android)

Native mobile clients powered by the shared Rust core (`crates/sd-core`) via Mozilla UniFFI (`crates/sd-ffi`).

- **Zero server / desktop dependency**: 100% on-device extraction, multi-connection download, HLS (`.m3u8`) segment download, and native lossless video+audio muxing.
- **Shared Core (`crates/sd-core`)**: 哔哩哔哩 (B站), YouTube, Instagram (Reels, posts, carousels, Stories), Threads, X (Twitter), 小红书 (incl. Live Photo), 抖音, 微博 (incl. Live Photo), TikTok, 快手, Pinterest, Reddit, 知乎, and direct media links — shared directly with the desktop Tauri app.
- **Native UI & OS Integration**:
  - **iOS (`mobile/ios/`)**: SwiftUI + in-place Share Extension + `WKWebView` cookie/JS bridge + `AVMutableComposition` muxing + `PHPhotoLibrary` (Photos / Videos / Live Photos).
  - **Android (`mobile/android/`)**: Jetpack Compose + translucent Share Sheet Activity + `WebView` cookie/JS bridge + `MediaMuxer` + `MediaStore` + Foreground Service progress notifications.

---

## Build Android (Windows / macOS / Linux)

1. Install Android NDK & Rust Android targets + `cargo-ndk`:
   ```powershell
   rustup target add aarch64-linux-android x86_64-linux-android
   cargo install cargo-ndk
   ```
2. Compile 16 KB page-aligned `libsd_ffi.so` (`arm64-v8a` for phones, `x86_64` for emulators) and regenerate Kotlin bindings:
   ```powershell
   # Windows
   powershell -ExecutionPolicy Bypass -File scripts/build-android-core.ps1 -Release -Targets "arm64-v8a,x86_64"
   ```
   ```bash
   # macOS / Linux
   TARGETS="arm64-v8a,x86_64" bash scripts/build-android-core.sh
   ```
3. Build the APK via Gradle wrapper or open `mobile/android` in **Android Studio**:
   ```powershell
   cd mobile/android
   .\gradlew.bat assembleDebug
   ```

---

## Build iOS (macOS + Xcode)

1. Install iOS Rust targets and XcodeGen:
   ```bash
   rustup target add aarch64-apple-ios aarch64-apple-ios-sim
   brew install xcodegen
   ```
2. Compile `SuperDownloaderCore.xcframework` and regenerate Swift bindings:
   ```bash
   bash scripts/build-ios-core.sh
   ```
3. Generate the Xcode project and open it:
   ```bash
   cd mobile/ios
   xcodegen generate
   open SuperDownloaderMobile.xcodeproj
   ```
4. Select your Apple ID / Team in Signing & Capabilities for both `SuperDownloader` and `ShareExtension` targets, then run on your iPhone (or archive for TestFlight / SideStore).
