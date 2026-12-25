<div align="center">
  <img src="src-tauri/icons/icon.png" alt="SuperDownloader 图标" width="112" height="112" />

  <h1>SuperDownloader</h1>

  <p>
    一款基于统一 <strong>Rust</strong> 核心、<strong>Tauri 2</strong>、<strong>React</strong>、<strong>Jetpack Compose</strong>、<strong>SwiftUI</strong> 与 <strong>yt-dlp</strong> 构建的桌面与移动端万能媒体下载器。
  </p>

  <p>
    <a href="README.md">English</a> | 简体中文
  </p>

  <p>
    <a href="https://github.com/luhui1hao/SuperDownloader/releases/latest">
      <img src="https://img.shields.io/github/v/release/luhui1hao/SuperDownloader?label=Release&color=c96442&style=flat-square" alt="最新版本" />
    </a>
    <img src="https://img.shields.io/badge/App-v0.4.3-d97757?style=flat-square" alt="桌面端版本 v0.4.3" />
    <img src="https://img.shields.io/badge/Extension-v2.3.3-3f7d58?style=flat-square" alt="浏览器扩展版本 v2.3.3" />
    <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android%20%7C%20iOS-4b5563?style=flat-square" alt="支持平台" />
    <img src="https://img.shields.io/badge/Tauri-2.0-24c8db?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2" />
    <img src="https://img.shields.io/badge/UniFFI-Android%20%7C%20iOS-7c3aed?style=flat-square" alt="UniFFI 移动端" />
    <img src="https://img.shields.io/badge/React-19-61dafb?style=flat-square&logo=react&logoColor=black" alt="React 19" />
    <img src="https://img.shields.io/badge/Rust-Stable-dea584?style=flat-square&logo=rust&logoColor=black" alt="Rust" />
  </p>
</div>

---

## 项目简介

**SuperDownloader** 是一款覆盖 **桌面端（Windows / macOS）** 与 **移动端（Android / iOS）** 的全能媒体与文件下载工具，底层由统一的 Cargo Workspace Rust 核心（`crates/sd-core` + `crates/sd-ffi`）驱动。

- **桌面端（Tauri 2 + React 19）**：安装包内置经过校验的 **yt-dlp**、**FFmpeg** 与 **Deno**（以及原图提取插件），并复用共享 Rust 核心，开箱支持 1800+ 媒体站点、多线程直链文件、BT 磁力下载与 Chrome 扩展一键静默下载。
- **移动端（Android Jetpack Compose & iOS SwiftUI 原生）**：通过 Mozilla **UniFFI** 直接链接 Rust 核心，**100% 手机纯本地运行（不依赖服务器或桌面端）**，内置纯 Rust 站点解析器、多线程直链与 HLS（`.m3u8`）并发下载、零 FFmpeg 系统原生无损混流（`MediaMuxer` / `AVMutableComposition`）、系统分享半屏直下、内置 WebView 会话登录以及直接保存到系统相册（含实况图）。

## 应用截图

<p align="center">
  <img src="docs/screenshots/main-downloads.png" alt="SuperDownloader 主下载界面" width="100%" />
  <br />
  <em>链接自动识别与画质解析、多分片并行进度追踪与图集分组管理</em>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/file-downloads.png" alt="直链文件与 BT 下载界面" width="100%" />
      <br />
      <em>多线程 HTTP/HTTPS 文件直链下载与 BT / 磁力链接支持</em>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/settings.png" alt="设置工作区" width="100%" />
      <br />
      <em>设置中心：下载目录、命名模板、并发数、代理、浏览器扩展桥接与自动更新</em>
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/browser-extension.png" alt="Chrome 浏览器扩展弹窗" width="320" />
  <br />
  <em>配套 Chrome 扩展（v2.2.0）：网页内一键静默下载、实时队列、流媒体嗅探与自动会话同步</em>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/mobile-android-home.png" alt="SuperDownloader Android 主界面" width="260" />
      <br />
      <em>Android（Jetpack Compose）：与桌面端一脉相承的暖纸编辑风界面与分享口令自动提取</em>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/mobile-android-share.png" alt="SuperDownloader Android 分享半屏卡片" width="260" />
      <br />
      <em>Android 系统分享半屏弹窗：不离开当前 App，解析后一键保存原图/视频到系统相册</em>
    </td>
  </tr>
</table>

## 核心特性

- **开箱支持 1800+ 媒体站点**：内置 yt-dlp、FFmpeg 与 Deno，支持 YouTube、Bilibili、Instagram、X (Twitter)、TikTok、抖音、小红书、Reddit 等平台的 4K/高帧率音视频合并与播放列表下载。
- **深度图文与多图帖支持**：
  - **Instagram**：支持视频、Reels、单图、多图轮播帖、`/share/...` 分享短链以及登录后快拍（Stories）；自动识别分享链接中的 `img_index`，提供 **下载当前图片** 与 **下载全部图片**，每张图片独立编号保存。
  - **X (Twitter)**：支持视频下载以及原图（`name=orig`）/ GIF 极速直链提取与自动分组归档。
  - **抖音 / 小红书**：支持短分享链接与标准 `/note/` 图文笔记，沿用当前图片 / 全部图片下载体验（移动端同时支持实况图保存）。
- **桌面端进阶媒体与批量工作流**：
  - **音视频后处理**：支持纯音频提取（`MP3` / `M4A` / `FLAC`）、字幕下载与内嵌（含自动生成字幕）、时间片段裁剪、SponsorBlock 广告片段跳过以及高兼容 MP4 优先选项。
  - **批量、选集与自动订阅**：支持多链接批量导入、播放列表选集下载、剪贴板链接自动识别浮窗、重复下载检测、任务诊断面板以及频道/合集定时 **自动订阅**。
  - **桌面体验完善**：支持系统托盘实时进度与最小化驻留、系统原生完成通知、浅色/深色/跟随系统主题以及中英双语界面切换。
- **配套 Chrome 浏览器扩展（`v2.2.0`）**：
  - 在 YouTube、Instagram、X、Reddit、抖音、B站、小红书等页面自动注入原生风格下载按钮，其他媒体网站提供右下角快捷悬浮按钮。
  - 默认点击即后台静默直下，按住 `Option` / `Alt` 点击可唤起桌面端自由选择画质或单张图片。
  - 支持接管浏览器大文件多线程下载与网页 `.m3u8` / MP4 流媒体嗅探，并在 Chrome 保持打开时自动于本机同步 YouTube、Instagram、X、Reddit、B站、抖音、小红书登录会话。
- **多线程文件与 BT 下载**：支持 HTTP/HTTPS 直链多线程并发加速、随时暂停/继续，并支持磁力链接（qBittorrent / aria2 协同）。
- **智能任务与历史管理**：
  - 支持多图与批量任务的折叠分组，一键打开分组文件夹或重试失败项。
  - 支持展开查看下载文件详细信息与任务诊断，并在下载、文件、历史列表均提供 **清除失效记录**（自动重新校验本地文件是否存在，安全保留有效文件、进行中及已暂停任务）。
- **签名自动更新与引擎维护**：支持通过 GitHub Releases 一键检测并安装签名更新，同时支持代理环境下的 yt-dlp 在线更新。
- **桌面 + 移动端统一 Rust 核心（Android & iOS 原生）**：
  - **共享核心（`crates/sd-core` + `crates/sd-ffi`）**：统一媒体模型、原子写盘、代理规范化、多线程 Range 直链下载、HLS（`.m3u8`）并发分片下载，以及 **Instagram**、X、小红书（含实况图）、抖音（含口令提取与去水印）、Reddit、知乎、通用直链等纯 Rust 原生解析器。
  - **100% 本地原生体验**：Android（Jetpack Compose，完整兼容 Android 15/16+ 16KB 内存页对齐 + 前台服务保活 + `MediaStore` 入相册）与 iOS（SwiftUI 暖纸编辑风界面 + 原地半屏 Share Extension + `AVFoundation` 无损混流 + Live Photo 写入）均通过 `PlatformBridge` 复用系统 WebView 登录态与硬件混流。

## 工作区结构

```text
SuperDownloader/
├── Cargo.toml                 # 根目录 Cargo Workspace
├── crates/
│   ├── sd-core/               # 跨平台共享 Rust 核心（解析器、直链/HLS 传输、数据模型）
│   └── sd-ffi/                # Mozilla UniFFI 绑定层与 uniffi-bindgen（生成 Swift / Kotlin SDK）
├── src/ & src-tauri/          # 桌面端应用（Tauri 2 + React 19，依赖 sd-core）
├── browser-extension/         # 配套 Chrome 扩展（v2.2.0）
└── mobile/
    ├── android/               # Android 原生工程（Jetpack Compose + MediaMuxer + MediaStore + 分享半屏）
    └── ios/                   # iOS 原生工程（SwiftUI + 原地 Share Extension + AVFoundation + 实况图）
```

## 版本信息

| 组件 | 当前版本 | 说明 |
| --- | --- | --- |
| **桌面客户端** | `v0.4.3` | 提供 Windows (`x64` NSIS)、macOS (`aarch64` `.dmg`) 与 Linux (`.deb` / `AppImage`) |
| **共享 Rust 核心与 CLI** | `v0.4.3` | `crates/sd-core`、`crates/sd-ffi`（UniFFI Swift / Kotlin）与 `crates/sd-cli`（`sd`） |
| **移动端原生工程** | `v0.4.0` | Android（`mobile/android`，16KB 页对齐）与 iOS（`mobile/ios`，XcodeGen） |
| **浏览器扩展** | `v2.3.3` | 位于 `browser-extension/`，随桌面端自动同步 |
| **发布渠道** | [GitHub Releases](https://github.com/luhui1hao/SuperDownloader/releases/latest) | 自动更新源（`latest.json`） |

### 近期更新日志

- **`v0.4.3`**：
  - 修复浏览器扩展（`v2.3.3`）在 X 上的下载按钮撑高推文操作栏，导致 Grok 图标与其他图标错位的问题。

- **`v0.4.2`**：
  - 新增抖音 Argus 解析与 Windows 文件访问重试，改进直链文件名识别和 Cookie 隔离。
  - 改进浏览器扩展的站点处理、下载控件和历史记录。

- **`v0.4.1`**：
  - 修复浏览器扩展（`v2.3.1`）在 YouTube 新版 Shorts（`extract-action-bar` / `reel-action-bar-view-model`）页面的按钮注入，使圆形下载按钮直接挂载在右侧操作纵列（音频封面上方），不再错误回退至右下角悬浮按钮。
  - 修复 Linux（`.deb` / `AppImage`）与 Android（`arm64-v8a` APK）自动发布流水线，并停止在 GitHub Releases 单独上传浏览器扩展压缩包。

- **`v0.4.0`**：
  - `sd-core` 纯 Rust 原生解析器扩展新增 **B站、YouTube、Threads、微博、TikTok、快手、Pinterest**，并支持按站点分流代理规则与内置国内直连预设。
  - 桌面端 → 手机端局域网扫码 Cookie 同步与浏览器扩展（`v2.3.0`）全面对齐 **12 个登录态平台**（B站、YouTube、抖音、小红书、X、Instagram、Threads、微博、TikTok、快手、Pinterest、Reddit），支持点击未同步平台直达浏览器登录页、一键跳转扩展配置，并新增网页批量嗅探采集与多浏览器扩展打包脚本。
  - 新增局域网文件快传与远程推送（`lan_bridge`）、端到端加密本地 / WebDAV 备份恢复（`sync_backup`）、本地 HTTP API 与 Webhook 自动化（`local_api`）、独立命令行工具 `sd-cli` 及 Raycast 快捷扩展。
  - 新增桌面端媒体灯箱预览、可视化裁剪条、FFmpeg 媒体工具箱、B站弹幕下载、Markdown 归档、队列完成后动作策略，以及 Android 快捷磁贴与 iOS 快捷指令 / 灵动岛实时活动支持。
  - 新增 Linux（`.deb` / `AppImage`）、Android（`arm64-v8a` APK）与多浏览器扩展自动构建发布工作流。
- **`v0.3.1`**：
  - 删除下载记录（单条任务、分组子项、整组记录、文件/BT 任务及清空历史）时新增**“同时删除本地原文件”**可选勾选框，支持安全路径校验（保护下载根目录与系统目录）以及自动清理空分组目录。
  - 优化 GitHub Actions 发布流水线：Windows 与 macOS 并行构建、原子生成并发布 `latest.json`，并新增 `master` 分支构建缓存预热工作流。
- **`v0.3.0`**：
  - 新增共享纯 Rust 核心（`crates/sd-core` + UniFFI `crates/sd-ffi`）以及原生 **iOS** 与 **Android** 客户端，支持系统分享面板直下、原生无损音画合并与直存系统相册。
  - 新增 `sd-core` 纯 Rust 原生 **Instagram** 提取器，支持 Reels、图文帖、多图轮播（`img_index`）、`/share/` 分享短链与登录后快拍，公开内容支持免登录解析并优先输出兼容移动端相册的 H.264/AAC MP4。
  - 新增 **桌面端 → 移动端局域网扫码加密同步 Cookie**（一次性 AES-256-GCM 端到端加密），手机扫码即可一键导入桌面浏览器登录态。
  - 全面升级 iOS / Android 客户端界面与稳定性（暖纸编辑风组件库、单站点/全量会话清除、图片格式识别与转存兜底、优化 Android 前台下载服务与离线 WebView 兜底）。
  - 桌面端新增自动订阅、批量导入、播放列表选集、纯音频提取（`MP3` / `M4A` / `FLAC`）、字幕下载/内嵌、片段裁剪、SponsorBlock 去广告、剪贴板自动识别提示、任务诊断、系统托盘、完成通知、深浅主题与中英双语切换。
  - 配套 Chrome 扩展升级至 `v2.2.0`，新增大文件下载接管、网页 `.m3u8` / MP4 流媒体嗅探及更多站点登录态同步。
- **`v0.2.5`**：
  - 新增 X (Twitter) 原图与 GIF 极速直链解析与批量分组下载。
  - 新增浏览器扩展一键后台静默下载、实时队列弹窗以及扩展目录自动同步 / 快速定位。
  - 全新应用与扩展图标、界面视觉升级，以及 macOS 沉浸式标题栏（`Overlay`）。
  - 修复非独立版托管 yt-dlp 更新问题并优化更新状态提示。
- **`v0.2.4`**：
  - 应用更新器自动适配已配置代理或系统代理，并延长更新包下载超时时间。
  - 新增中文说明文档与双语发布安装指引。
- **`v0.2.3`**：
  - 新增 macOS Apple Silicon 自动化构建发布、小红书提取器、多线程直链文件下载、Reddit `/s/` 登录分享链接支持以及一键清除失效记录。

## 安装使用

前往 [**GitHub Releases**](https://github.com/luhui1hao/SuperDownloader/releases/latest) 下载对应平台安装包：

### macOS (Apple Silicon)

1. 下载 `SuperDownloader_*_aarch64.dmg`，打开后将 `SuperDownloader.app` 拖入 **应用程序 (`Applications`)** 文件夹。
2. 由于未进行 Apple 开发者公证，首次打开若提示 **“SuperDownloader.app 已损坏，无法打开”**，请在终端执行以下命令清除隔离属性后重新打开：

   ```bash
   xattr -cr /Applications/SuperDownloader.app
   ```

### Windows (x64)

1. 下载并运行 `SuperDownloader_*_x64-setup.exe`。
2. 如弹出 Windows SmartScreen 提示「Windows 已保护你的电脑」，点击 **更多信息 -> 仍要运行** 即可。

### 连接 Chrome 浏览器扩展

1. 在应用 **设置 -> 网络与登录** 中点击 **连接 Chrome**（或在解析需要登录的链接时按提示点击）。
2. 应用会自动注册本机消息桥接组件，并打开内置的 `browser-extension` 目录。
3. 在 Chrome 地址栏打开 `chrome://extensions`，开启右上角 **开发者模式**，点击 **加载已解压的扩展程序** 并选择刚打开的目录即可。
4. 加载后，只要 Chrome 保持打开，YouTube、Instagram、X、Reddit、B站、抖音、小红书的登录会话就会自动同步到本机；同时也保留导入 Cookie 文件和选择其他浏览器的方式。

> **受限内容说明**：登录同步会沿用对应浏览器账号本身的访问权限，请先确认当前登录账号在网页中可以正常查看目标帖子。

---

## 本地开发

### 环境要求

- **Windows**：Windows 10 或更高版本、Node.js 与 npm、已安装 `x86_64-pc-windows-msvc` 工具链的 Rust、PowerShell 5.1+
- **macOS**：macOS（Apple Silicon / Intel）、Xcode Command Line Tools、Node.js 与 npm、Rust（首次准备环境可运行 `npm run bootstrap:mac`）

### 启动开发模式

**Windows (PowerShell)：**

```powershell
npm install
npm run prepare:sidecars
npm run tauri dev
```

**macOS (Bash/Zsh)：**

```bash
npm install
npm run prepare:sidecars:mac
npm run tauri dev
```

依赖准备脚本会下载固定版本的 `yt-dlp`、`Deno` 和 `FFmpeg`，并使用 SHA256 校验压缩包和解压后的二进制文件。下载缓存位于 `.cache/sidecars`，可执行文件由 Git 忽略。

在 Windows 下可运行 `npm run verify:sidecars` 离线校验已准备的依赖。

## 构建与打包

```powershell
npm run tauri build
```

Tauri 会在开发和正式构建前自动执行依赖准备，全新检出的工作区也能按 `src-tauri/sidecars/manifest.json` 准备同一套依赖。

`src-tauri/yt-dlp-plugins` 下的受信任 Instagram、抖音和小红书提取扩展也会作为应用资源一起打包，用户无需另装 Python 或 `gallery-dl`。

### 生成安装包

**Windows**（内置经过校验的 `yt-dlp.exe`、`ffmpeg.exe`、`deno.exe`）：

```powershell
npm run package:windows
```

可通过 `npm run package:windows -- -Bundles msi` 生成 MSI 安装包，或通过 `npm run package:windows -- -Bundles both` 同时生成两种格式。产物位于 `target/release/bundle` 下。

**macOS**（内置官方通用版 `yt-dlp` 到 `.app` 和 `.dmg` 中，终端用户的 Mac 无需安装 Homebrew）：

```bash
npm run package:mac
```

在已安装双架构 Rust 编译目标的 Mac 上，可构建通用版安装包：

```bash
TAURI_TARGET=universal-apple-darwin npm run package:mac
```

### 移动端构建（Android & iOS）

完整移动端环境配置见 [`mobile/README.md`](mobile/README.md)，常用命令如下：

**Android（Windows / macOS / Linux）：**

```powershell
# 编译支持 16KB 页对齐的 Rust .so 并自动生成 Kotlin UniFFI 绑定
powershell -ExecutionPolicy Bypass -File scripts/build-android-core.ps1 -Release -Targets "arm64-v8a,x86_64"

# 构建 Android APK（输出位于 mobile/android/app/build/outputs/apk/debug/）
cd mobile/android
.\gradlew.bat assembleDebug
```

**iOS（macOS + Xcode）：**

```bash
# 编译 SuperDownloaderCore.xcframework 并自动生成 Swift UniFFI 绑定
bash scripts/build-ios-core.sh

# 生成并打开 Xcode 工程（含主 App 与原地 Share Extension）
cd mobile/ios && xcodegen generate && open SuperDownloaderMobile.xcodeproj
```

## 发布与应用更新

发布流程由 GitHub Actions（`.github/workflows/release-windows.yml`）驱动。推送稳定版 `v*` 标签后，工作流会自动校验项目各处版本号、构建带签名的 Windows (`nsis`) 与 macOS (`aarch64` `app,dmg`) 安装包，并发布安装包、更新签名及 `latest.json`。

在设置中点击 **检查应用更新** 时，应用会请求以下地址：

```text
https://github.com/luhui1hao/SuperDownloader/releases/latest/download/latest.json
```

### 首次配置更新签名

正式发布使用的私钥和密码保存在以下由 Git 忽略的本地文件中：

```text
.cache/super-downloader-updater.key
.cache/super-downloader-updater.password
```

登录 GitHub CLI 后，将其写入仓库的加密 Secrets：

```powershell
gh auth login
Get-Content -LiteralPath ".cache/super-downloader-updater.key" -Raw |
  gh secret set TAURI_SIGNING_PRIVATE_KEY --repo luhui1hao/SuperDownloader
Get-Content -LiteralPath ".cache/super-downloader-updater.password" -Raw |
  gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo luhui1hao/SuperDownloader
```

请将两个本地文件妥善备份至密码管理器或加密归档中。GitHub Secrets 上传后无法读回，丢失任一项将无法为既有安装推送有效更新。

### 发布新版本

使用不带 `v` 前缀的语义化版本号。`release:prepare` 会同步更新 `package.json`、`package-lock.json`、`src-tauri/Cargo.toml`、`crates/sd-core/Cargo.toml`、`crates/sd-ffi/Cargo.toml`、`Cargo.lock` 和 `src-tauri/tauri.conf.json`：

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

标签必须与项目各处的版本号完全一致，否则工作流会在构建前终止。工作流成功后，请确认 GitHub Release 包含 `latest.json`、安装包与 `.sig` 签名文件。

### 本地签名构建

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY=(Get-Content -LiteralPath ".cache/super-downloader-updater.key" -Raw)
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD=(Get-Content -LiteralPath ".cache/super-downloader-updater.password" -Raw)
npm run tauri build -- --bundles nsis
```

常规发布请保持现有签名密钥不变；如需轮换密钥，须先用旧私钥发布内置新公钥的过渡版本。

## 验证与测试

```powershell
npm test
npm run test:release
npm run build
npm run verify:sidecars
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Instagram、X、Reddit 和 YouTube 提取器的离线回归测试需要固定版本的 Python 依赖（`yt-dlp==2026.8.19`），可分别运行：

```bash
python scripts/test-instagram-extractor.py
python scripts/test-twitter-extractor.py
python scripts/test-reddit-extractor.py
python scripts/test-youtube-extractor.py
```

使用已打包的桌面应用无需安装 Python。

## 第三方许可

随应用分发的第三方许可证文本位于 [`src-tauri/sidecars`](src-tauri/sidecars)。
