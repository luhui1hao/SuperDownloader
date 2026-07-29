# SuperDownloader

SuperDownloader is a desktop media downloader built with Tauri, React,
TypeScript, Rust, and yt-dlp. Windows and macOS installers bundle yt-dlp, so
end users can download media immediately after installation.

## Requirements

- Windows 10 or later
- Node.js and npm
- Rust with the `x86_64-pc-windows-msvc` toolchain
- PowerShell 5.1 or later

## Development

```powershell
npm install
npm run prepare:sidecars
npm run tauri dev
```

The sidecar preparation script downloads fixed releases of yt-dlp, Deno, and
FFmpeg, then validates both archives and extracted files with SHA256. Downloads
are cached under `.cache/sidecars` and executable files remain ignored by Git.

Use `npm run verify:sidecars` to validate an existing checkout without network
access.

## Build

```powershell
npm run tauri build
```

Tauri runs `prepare:sidecars` before development and production builds, so a
clean checkout can produce the same sidecar set described by
`src-tauri/sidecars/manifest.json`.

### Release packages

Windows release packages include the verified `yt-dlp.exe` sidecar:

```powershell
npm run package:windows
```

Use `npm run package:windows -- -Bundles msi` or
`npm run package:windows -- -Bundles both` to choose the installer format.
Output is written below `src-tauri/target/release/bundle`. These release
scripts skip updater artifacts, so an update signing key is not required for a
normal installable package.

On macOS, the package script downloads the pinned official universal yt-dlp
binary, verifies it against the release checksum list, and includes it in both
the `.app` and `.dmg` outputs. Homebrew is not needed on an end user's Mac.

```bash
npm run package:mac
```

The first macOS build still needs the native Tauri/Xcode prerequisites. Run
`npm run bootstrap:mac` to install the development dependencies.

To create a universal macOS build on a Mac with both Rust targets installed:

```bash
TAURI_TARGET=universal-apple-darwin npm run package:mac
```

## Local App Updates

The Tauri updater is wired to a local endpoint while the real server URL is
pending:

```text
http://127.0.0.1:1422/latest.json
```

For local signed NSIS updater artifacts:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY=(Get-Content -LiteralPath ".cache/updater-dev.key" -Raw)
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD="dev-password"
npm run tauri build -- --debug --bundles nsis
npm run prepare:local-update
npx http-server dist-updater -p 1422
```

When switching to a real update server, replace the updater endpoint and
development public key in `src-tauri/tauri.conf.json` with the production URL
and signing public key.

## Verification

```powershell
npm run build
npm run verify:sidecars
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
```

Third-party license texts bundled with the application are stored in
`src-tauri/sidecars`.
