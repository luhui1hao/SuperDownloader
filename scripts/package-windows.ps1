[CmdletBinding()]
param(
  [ValidateSet("nsis", "msi", "both")]
  [string]$Bundles = "nsis"
)

$ErrorActionPreference = "Stop"
$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

Push-Location $Root
try {
  & npm.cmd run verify:sidecars
  if ($LASTEXITCODE -ne 0) {
    throw "Sidecar verification failed."
  }

  $bundleArguments = if ($Bundles -eq "both") { "nsis,msi" } else { $Bundles }
  & npm.cmd run tauri -- build --config src-tauri/tauri.package.conf.json --bundles $bundleArguments
  if ($LASTEXITCODE -ne 0) {
    throw "Tauri package build failed."
  }
} finally {
  Pop-Location
}

Write-Host "Windows installer output: src-tauri/target/release/bundle"
