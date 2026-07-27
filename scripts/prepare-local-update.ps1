param(
  [string]$BundleDir = "src-tauri/target/debug/bundle/nsis",
  [string]$OutputDir = "dist-updater",
  [string]$BaseUrl = "http://127.0.0.1:1422",
  [string]$Version = ""
)

$ErrorActionPreference = "Stop"

$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
$BundlePath = Resolve-Path (Join-Path $Root $BundleDir)
$OutputPath = Join-Path $Root $OutputDir

$installer = Get-ChildItem -LiteralPath $BundlePath -Filter "SuperDownloader_*_x64-setup.exe" |
  Sort-Object LastWriteTime -Descending |
  Select-Object -First 1

if (-not $installer) {
  throw "No NSIS installer found in $BundlePath. Run a signed Tauri build first."
}

$signaturePath = "$($installer.FullName).sig"
if (-not (Test-Path -LiteralPath $signaturePath)) {
  throw "No updater signature found for $($installer.Name). Run the Tauri build with TAURI_SIGNING_PRIVATE_KEY."
}

if ([string]::IsNullOrWhiteSpace($Version)) {
  $config = Get-Content -LiteralPath (Join-Path $Root "src-tauri/tauri.conf.json") -Raw -Encoding UTF8 |
    ConvertFrom-Json
  $Version = [string]$config.version
}

New-Item -ItemType Directory -Force -Path $OutputPath | Out-Null
Copy-Item -LiteralPath $installer.FullName -Destination (Join-Path $OutputPath $installer.Name) -Force
Copy-Item -LiteralPath $signaturePath -Destination (Join-Path $OutputPath "$($installer.Name).sig") -Force

$signature = Get-Content -LiteralPath $signaturePath -Raw -Encoding UTF8
$manifest = [ordered]@{
  version = $Version
  notes = "Local SuperDownloader update build"
  pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = [ordered]@{
    "windows-x86_64" = [ordered]@{
      signature = $signature.Trim()
      url = "$BaseUrl/$($installer.Name)"
    }
  }
}

$manifest |
  ConvertTo-Json -Depth 5 |
  Set-Content -LiteralPath (Join-Path $OutputPath "latest.json") -Encoding UTF8

Write-Host "Local updater files written to $OutputPath"
Write-Host "Serve with: npx http-server $OutputDir -p 1422"
