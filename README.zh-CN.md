# SuperDownloader

[English](README.md) | 简体中文

SuperDownloader 是一款基于 Tauri、React、TypeScript、Rust 和 yt-dlp 的桌面媒体下载工具。
Windows 和 macOS 安装包均内置 yt-dlp，安装后即可下载媒体。

应用支持下载 Instagram 视频和图片。对于多图帖子，应用会根据分享链接中的
`img_index` 定位当前图片，并提供 **下载当前图片** 和 **下载全部图片** 两个选项。
每张图片都会创建独立的下载任务，并使用带有唯一序号的文件名。

如果 Instagram 帖子仅对部分用户可见，可以使用浏览器登录状态或导入 Cookie 文件后重试。
请先确认登录账号有权查看帖子，应用会沿用该账号的访问权限。
点击 **连接 Chrome** 会注册本机同步组件，并打开 Chrome 扩展页面和扩展文件夹。
首次加载扩展后，只要 Chrome 保持打开，Instagram 和 YouTube 的登录状态就会同步到本机。
扩展也支持通过 X 的登录 Cookie 和 CSRF Cookie 同步 X 的会话。
从 1.2.0 以前的版本升级时，请重新加载扩展并允许访问 X。
也可以导入 Cookie 文件或选择其他浏览器。

如果 Reddit 拒绝匿名访问 `/s/` 分享短链，可以在登录后用同样的方式重试。
请重新加载随应用附带的 1.3.0 版扩展，允许其访问 Reddit，并在 Chrome 中登录 Reddit。

应用支持抖音图文笔记的短分享链接和标准 `/note/` 链接。图文笔记沿用 **下载当前图片**
和 **下载全部图片** 的操作，也复用应用现有的抖音匿名会话。

下载列表、文件列表和历史记录均提供 **清除失效记录** 功能。确认后，应用会移除失败、
已取消的记录，以及本地文件已丢失的已完成记录。清除时会重新检查本地文件是否存在，
并保留现有文件、进行中的任务和已暂停的任务。

## 环境要求

- Windows 10 或更高版本
- Node.js 和 npm
- 已安装 `x86_64-pc-windows-msvc` 工具链的 Rust
- PowerShell 5.1 或更高版本

## 开发

```powershell
npm install
npm run prepare:sidecars
npm run tauri dev
```

依赖准备脚本会下载固定版本的 yt-dlp、Deno 和 FFmpeg，并使用 SHA256 校验下载的压缩包
和解压后的文件。下载内容会缓存到 `.cache/sidecars`，可执行文件由 Git 忽略。

可运行 `npm run verify:sidecars`，离线校验当前工作区中已准备的依赖。

## 构建

```powershell
npm run tauri build
```

Tauri 会在开发和正式构建前运行 `prepare:sidecars`，全新检出的工作区也能按
`src-tauri/sidecars/manifest.json` 准备同一套依赖。

`src-tauri/yt-dlp-plugins` 下的受信任 Instagram 和抖音图片提取扩展也会作为应用资源一起打包。
这些扩展为 yt-dlp 提供原图格式，用户无需另装 Python、gallery-dl 或扩展。

### 安装包

Windows 安装包包含经过校验的 `yt-dlp.exe`。

```powershell
npm run package:windows
```

可通过 `npm run package:windows -- -Bundles msi` 生成 MSI 安装包，或通过
`npm run package:windows -- -Bundles both` 同时生成两种格式。产物位于
`src-tauri/target/release/bundle` 下。打包脚本会跳过更新产物，生成普通安装包无需更新签名密钥。

在 macOS 上，打包脚本会下载固定版本的官方通用版 yt-dlp，根据发布版本的校验和清单验证，
并将其打包到 `.app` 和 `.dmg` 中。用户的 Mac 无需安装 Homebrew。

```bash
npm run package:mac
```

首次构建 macOS 版需要准备 Tauri 和 Xcode 的原生构建环境。可运行
`npm run bootstrap:mac` 安装开发依赖。

在已安装两种架构 Rust 编译目标的 Mac 上，可以用以下命令构建通用版安装包。

```bash
TAURI_TARGET=universal-apple-darwin npm run package:mac
```

## Windows 发布与应用更新

Windows 更新通过 GitHub Releases 发布。推送稳定版标签后，
`.github/workflows/release-windows.yml` 会校验项目各处的版本号、构建带签名的 NSIS 安装包，
并发布安装包、更新签名和 `latest.json`。

在设置中点击 **检查应用更新** 时，应用会访问以下地址。

```text
https://github.com/luhui1hao/SuperDownloader/releases/latest/download/latest.json
```

### 首次配置签名

正式发布使用的私钥和密码保存在以下由 Git 忽略的本地文件中。

```text
.cache/super-downloader-updater.key
.cache/super-downloader-updater.password
```

登录 GitHub CLI 后，将它们写入仓库的加密 Secrets。

```powershell
gh auth login
Get-Content -LiteralPath ".cache/super-downloader-updater.key" -Raw |
  gh secret set TAURI_SIGNING_PRIVATE_KEY --repo luhui1hao/SuperDownloader
Get-Content -LiteralPath ".cache/super-downloader-updater.password" -Raw |
  gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo luhui1hao/SuperDownloader
```

请将两个本地文件备份到安全的密码管理器或加密归档中。GitHub Secrets 上传后无法读回。
丢失其中任一项，都将无法发布现有应用可以接受的更新。

### 发布版本

使用不带 `v` 前缀的稳定版语义化版本号。发布准备命令会同步更新 `package.json`、
`package-lock.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` 和 `src-tauri/tauri.conf.json`。

```powershell
npm run release:prepare -- 0.2.3
npm run test:release
npm test
npm run build
git add package.json package-lock.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json
git commit -m "chore: release v0.2.3"
git push origin master
git tag v0.2.3
git push origin v0.2.3
```

标签必须与项目各处的版本号一致，否则工作流会在构建前停止。工作流成功后，
请检查 GitHub Release 是否包含 `latest.json`、NSIS 安装程序和对应的 `.sig` 签名文件。
草稿和预发布版本不会成为应用获取的 `latest` 更新。

### 本地签名构建

发布前可在本地构建 NSIS 安装包，确认正式发布所用的签名密钥。

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY=(Get-Content -LiteralPath ".cache/super-downloader-updater.key" -Raw)
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD=(Get-Content -LiteralPath ".cache/super-downloader-updater.password" -Raw)
npm run tauri build -- --bundles nsis
```

常规发布应继续使用现有的更新签名密钥。已安装的应用信任安装时内置的公钥。
如需轮换密钥，先用旧私钥签署一个内置新公钥的过渡版本，后续版本再用新私钥签署。

## 验证

```powershell
npm run build
npm run verify:sidecars
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
```

Instagram、X、Reddit 和 YouTube 提取器的离线回归测试需要固定版本的 Python 测试依赖
`yt-dlp==2026.8.19`。可以分别运行 `python scripts/test-instagram-extractor.py`、
`python scripts/test-twitter-extractor.py`、`python scripts/test-reddit-extractor.py` 和
`python scripts/test-youtube-extractor.py`。安装和使用已打包的应用无需 Python。

随应用分发的第三方许可证文本位于 `src-tauri/sidecars`。
