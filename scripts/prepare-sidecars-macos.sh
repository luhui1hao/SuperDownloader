#!/usr/bin/env bash

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
sidecars_dir="$root/src-tauri/sidecars"
cache_dir="${CACHE_DIR:-$root/.cache/sidecars}"
version="${YTDLP_VERSION:-2026.07.04}"
release_url="https://github.com/yt-dlp/yt-dlp/releases/download/$version"
binary_name="yt-dlp_macos"
checksum_name="SHA2-256SUMS"
binary_path="$cache_dir/$binary_name-$version"
checksum_path="$cache_dir/$checksum_name-$version"

download() {
  local url="$1"
  local destination="$2"
  curl --fail --location --retry 3 --silent --show-error "$url" --output "$destination"
}

sha256() {
  shasum -a 256 "$1" | awk '{print $1}'
}

mkdir -p "$sidecars_dir" "$cache_dir"

if [[ ! -f "$checksum_path" ]]; then
  echo "Downloading yt-dlp $version checksums..."
  download "$release_url/$checksum_name" "$checksum_path"
fi

expected_hash="$(awk '$2 == "yt-dlp_macos" || $2 == "*yt-dlp_macos" { print $1; exit }' "$checksum_path")"
if [[ ! "$expected_hash" =~ ^[0-9a-fA-F]{64}$ ]]; then
  echo "Unable to find a SHA-256 checksum for $binary_name in $checksum_path" >&2
  exit 1
fi
expected_hash="$(printf '%s' "$expected_hash" | tr '[:upper:]' '[:lower:]')"

if [[ ! -f "$binary_path" ]] || [[ "$(sha256 "$binary_path")" != "$expected_hash" ]]; then
  rm -f "$binary_path"
  echo "Downloading yt-dlp $version for macOS..."
  download "$release_url/$binary_name" "$binary_path"
fi

actual_hash="$(sha256 "$binary_path")"
if [[ "$actual_hash" != "$expected_hash" ]]; then
  echo "yt-dlp checksum mismatch: expected $expected_hash, got $actual_hash" >&2
  exit 1
fi

for target in yt-dlp-x86_64-apple-darwin yt-dlp-aarch64-apple-darwin yt-dlp-universal-apple-darwin; do
  install -m 755 "$binary_path" "$sidecars_dir/$target"
done

echo "Prepared verified macOS yt-dlp $version in $sidecars_dir"
