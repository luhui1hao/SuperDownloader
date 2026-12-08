[CmdletBinding()]
param(
  [switch]$Release,
  [string[]]$Targets = @("arm64-v8a")
)

$ErrorActionPreference = "Stop"
$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$JniLibsDir = Join-Path $Root "mobile\android\app\src\main\jniLibs"
$KotlinOutDir = Join-Path $Root "mobile\android\app\src\main\java"

Push-Location $Root
try {
  if (-not (Get-Command cargo-ndk -ErrorAction SilentlyContinue)) {
    throw "cargo-ndk is required. Install with: cargo install cargo-ndk"
  }

  if ([string]::IsNullOrWhiteSpace($env:ANDROID_NDK_HOME)) {
    $sdkRoot = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } elseif ($env:ANDROID_SDK_ROOT) { $env:ANDROID_SDK_ROOT } else { Join-Path $env:LOCALAPPDATA "Android\Sdk" }
    $ndkParent = Join-Path $sdkRoot "ndk"
    if (Test-Path -LiteralPath $ndkParent) {
      $latestNdk = Get-ChildItem -LiteralPath $ndkParent -Directory | Sort-Object Name -Descending | Select-Object -First 1
      if ($latestNdk) {
        $env:ANDROID_NDK_HOME = $latestNdk.FullName
        Write-Host "Auto-detected ANDROID_NDK_HOME=$($env:ANDROID_NDK_HOME)"
      }
    }
  }

  $Targets = @($Targets | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
  $profile = if ($Release) { "release" } else { "debug" }
  $ndkArgs = @()
  foreach ($abi in $Targets) {
    $ndkArgs += @("-t", $abi)
  }
  $ndkArgs += @("-o", $JniLibsDir, "build", "-p", "sd-ffi", "--lib")
  if ($Release) {
    $ndkArgs += "--release"
  }

  Write-Host "Building sd-ffi Android .so libraries ($profile)..."
  $prevRustFlags = $env:RUSTFLAGS
  $pageFlag = "-C link-arg=-Wl,-z,max-page-size=16384"
  $env:RUSTFLAGS = if ([string]::IsNullOrWhiteSpace($prevRustFlags)) { $pageFlag } else { "$prevRustFlags $pageFlag" }
  try {
    & cargo ndk @ndkArgs
    if ($LASTEXITCODE -ne 0) {
      throw "cargo ndk build failed."
    }
  } finally {
    $env:RUSTFLAGS = $prevRustFlags
  }

  # Use the first built .so (or host lib) to generate Kotlin UniFFI bindings
  $firstAbi = $Targets[0]
  $libPath = Join-Path $JniLibsDir "$firstAbi\libsd_ffi.so"
  if (-not (Test-Path -LiteralPath $libPath)) {
    throw "Expected compiled library not found at $libPath"
  }

  New-Item -ItemType Directory -Force -Path $KotlinOutDir | Out-Null
  Write-Host "Generating Kotlin UniFFI bindings into $KotlinOutDir..."
  & cargo run -p sd-ffi --bin uniffi-bindgen -- generate --library $libPath --language kotlin --out-dir $KotlinOutDir
  if ($LASTEXITCODE -ne 0) {
    throw "uniffi-bindgen Kotlin generation failed."
  }

  if ($Release -and $env:ANDROID_NDK_HOME) {
    $stripExe = Get-ChildItem (Join-Path $env:ANDROID_NDK_HOME "toolchains\llvm\prebuilt") -Recurse -Filter "llvm-strip.exe" -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
    if ($stripExe) {
      foreach ($abi in $Targets) {
        $abiLib = Join-Path $JniLibsDir "$abi\libsd_ffi.so"
        if (Test-Path -LiteralPath $abiLib) {
          & $stripExe --strip-unneeded $abiLib
        }
      }
      Write-Host "Stripped release .so binaries with llvm-strip."
    }
  }

  Write-Host "Android core build complete: $JniLibsDir & $KotlinOutDir"
} finally {
  Pop-Location
}
