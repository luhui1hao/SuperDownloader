# SuperDownloader

SuperDownloader is a Windows desktop media downloader built with Tauri, React,
TypeScript, Rust, and yt-dlp.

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
