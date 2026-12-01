[CmdletBinding()]
param(
    [switch]$VerifyOnly,
    [string]$Destination,
    [string]$CacheDirectory
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

if (-not $Destination) {
    $Destination = Join-Path $PSScriptRoot "..\src-tauri\sidecars"
}
if (-not $CacheDirectory) {
    $CacheDirectory = Join-Path $PSScriptRoot "..\.cache\sidecars"
}

$manifestPath = Join-Path $PSScriptRoot "..\src-tauri\sidecars\manifest.json"
$manifest = Get-Content -Raw -Encoding UTF8 $manifestPath | ConvertFrom-Json
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
$cachePath = [System.IO.Path]::GetFullPath($CacheDirectory)

function Get-Sha256([string]$Path) {
    $algorithm = [System.Security.Cryptography.SHA256]::Create()
    $stream = [System.IO.File]::OpenRead($Path)
    try {
        return (($algorithm.ComputeHash($stream) | ForEach-Object { $_.ToString("x2") }) -join "")
    }
    finally {
        $stream.Dispose()
        $algorithm.Dispose()
    }
}

function Test-ExpectedFile($File, [string]$Root) {
    $path = Join-Path $Root $File.target
    return (Test-Path -LiteralPath $path -PathType Leaf) -and
        ((Get-Sha256 $path) -eq $File.sha256.ToLowerInvariant())
}

function Install-VerifiedFile([string]$Source, [string]$Target, [string]$ExpectedHash) {
    $temporary = "$Target.$([guid]::NewGuid().ToString('N')).tmp"
    Copy-Item -LiteralPath $Source -Destination $temporary
    if ((Get-Sha256 $temporary) -ne $ExpectedHash.ToLowerInvariant()) {
        Remove-Item -LiteralPath $temporary -Force
        throw "Extracted file checksum mismatch: $([System.IO.Path]::GetFileName($Target))"
    }

    if (Test-Path -LiteralPath $Target) {
        [System.IO.File]::Replace($temporary, $Target, $null, $true)
    } else {
        Move-Item -LiteralPath $temporary -Destination $Target
    }
}

New-Item -ItemType Directory -Force -Path $destinationPath | Out-Null

$invalidFiles = @()
foreach ($artifact in $manifest.artifacts) {
    foreach ($file in $artifact.files) {
        if (-not (Test-ExpectedFile $file $destinationPath)) {
            $invalidFiles += $file.target
        }
    }
}

if ($VerifyOnly) {
    if ($invalidFiles.Count -gt 0) {
        throw "Missing or invalid sidecars: $($invalidFiles -join ', ')"
    }
    Write-Host "Verified $($manifest.artifacts.Count) sidecar artifacts in $destinationPath"
    exit 0
}

if ($invalidFiles.Count -eq 0) {
    Write-Host "Sidecars are already prepared and verified."
    exit 0
}

New-Item -ItemType Directory -Force -Path $cachePath | Out-Null

foreach ($artifact in $manifest.artifacts) {
    $artifactNeedsInstall = @($artifact.files | Where-Object {
        -not (Test-ExpectedFile $_ $destinationPath)
    }).Count -gt 0
    if (-not $artifactNeedsInstall) {
        continue
    }

    $downloadPath = Join-Path $cachePath $artifact.download_file
    if ((-not (Test-Path -LiteralPath $downloadPath -PathType Leaf)) -or
        ((Get-Sha256 $downloadPath) -ne $artifact.sha256.ToLowerInvariant())) {
        if (Test-Path -LiteralPath $downloadPath) {
            Remove-Item -LiteralPath $downloadPath -Force
        }
        Write-Host "Downloading $($artifact.name) $($artifact.version)..."
        Invoke-WebRequest -UseBasicParsing -Uri $artifact.url -OutFile $downloadPath
    }

    if ((Get-Sha256 $downloadPath) -ne $artifact.sha256.ToLowerInvariant()) {
        throw "Downloaded artifact checksum mismatch: $($artifact.name)"
    }

    $extractPath = $null
    try {
        if ($artifact.archive_type -eq "zip") {
            $extractPath = Join-Path ([System.IO.Path]::GetTempPath()) "super-downloader-$([guid]::NewGuid().ToString('N'))"
            Add-Type -AssemblyName System.IO.Compression.FileSystem
            [System.IO.Compression.ZipFile]::ExtractToDirectory($downloadPath, $extractPath)
        }

        foreach ($file in $artifact.files) {
            if (Test-ExpectedFile $file $destinationPath) {
                continue
            }

            if ($artifact.archive_type -eq "file") {
                $sourcePath = $downloadPath
            } else {
                $matches = @(Get-ChildItem -LiteralPath $extractPath -Recurse -File | Where-Object {
                    $_.Name -eq $file.source
                })
                if ($matches.Count -ne 1) {
                    throw "Expected one '$($file.source)' in $($artifact.download_file), found $($matches.Count)"
                }
                $sourcePath = $matches[0].FullName
            }

            $targetPath = Join-Path $destinationPath $file.target
            Install-VerifiedFile $sourcePath $targetPath $file.sha256
        }
    } finally {
        if ($extractPath -and (Test-Path -LiteralPath $extractPath)) {
            Remove-Item -LiteralPath $extractPath -Recurse -Force
        }
    }
}

& $PSCommandPath -VerifyOnly -Destination $destinationPath -CacheDirectory $cachePath
