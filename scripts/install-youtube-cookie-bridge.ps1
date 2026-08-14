param(
  [string]$ProjectRoot = (Split-Path -Parent $PSScriptRoot),
  [string]$HostExecutable = ""
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath $ProjectRoot).Path
$extensionId = "ddbacnjabnldknjepmocklfbheeogbim"
$hostName = "com.luhui.super_downloader.cookie_host"
$configDirectory = Join-Path $env:APPDATA "SuperDownloader"
$manifestPath = Join-Path $configDirectory "chrome-native-host.json"

if ([string]::IsNullOrWhiteSpace($HostExecutable)) {
  $candidates = @(
    (Join-Path $root "src-tauri\target\release\super-downloader-cookie-host.exe"),
    (Join-Path $root "src-tauri\target\debug\super-downloader-cookie-host.exe"),
    (Join-Path $root "src-tauri\target\release\super-downloader-cookie-host.exe")
  )
  $HostExecutable = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
}

if (-not $HostExecutable -or -not (Test-Path -LiteralPath $HostExecutable)) {
  throw "super-downloader-cookie-host.exe was not found. Run cargo build --release --bin super-downloader-cookie-host first."
}

$HostExecutable = (Resolve-Path -LiteralPath $HostExecutable).Path
New-Item -ItemType Directory -Force -Path $configDirectory | Out-Null

$manifest = [ordered]@{
  name = $hostName
  description = "SuperDownloader YouTube cookie bridge"
  path = $HostExecutable
  type = "stdio"
  allowed_origins = @("chrome-extension://$extensionId/")
}
$json = $manifest | ConvertTo-Json -Depth 4
$utf8 = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($manifestPath, $json, $utf8)

$registryPath = "HKCU:\Software\Google\Chrome\NativeMessagingHosts\$hostName"
New-Item -Path $registryPath -Force | Out-Null
Set-Item -Path $registryPath -Value $manifestPath

Write-Host "Native Messaging host registered: $manifestPath"
Write-Host "Extension directory: $(Join-Path $root 'browser-extension')"
Write-Host "Open chrome://extensions, enable Developer mode, and load the directory above."
Start-Process "chrome://extensions" -ErrorAction SilentlyContinue
