#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bundle_dir="${BUNDLE_DIR:-src-tauri/target/release/bundle/macos}"
output_dir="${OUTPUT_DIR:-dist-updater}"
base_url="${BASE_URL:-http://127.0.0.1:1422}"
version="${VERSION:-}"
bundle_path="$root/$bundle_dir"
output_path="$root/$output_dir"

shopt -s nullglob
archives=("$bundle_path"/SuperDownloader*.app.tar.gz)
if (( ${#archives[@]} == 0 )); then
  echo "No macOS updater archive found in $bundle_path. Run a signed Tauri app build first." >&2
  exit 1
fi

archive="${archives[0]}"
for candidate in "${archives[@]:1}"; do
  if [[ "$candidate" -nt "$archive" ]]; then
    archive="$candidate"
  fi
done

signature_path="$archive.sig"
if [[ ! -f "$signature_path" ]]; then
  echo "No updater signature found for $(basename "$archive"). Set TAURI_SIGNING_PRIVATE_KEY before building." >&2
  exit 1
fi

if [[ -z "$version" ]]; then
  version="$(node -p "require('$root/src-tauri/tauri.conf.json').version")"
fi

platform="${PLATFORM:-}"
if [[ -z "$platform" ]]; then
  case "$(uname -m)" in
    arm64) platform="darwin-aarch64" ;;
    x86_64) platform="darwin-x86_64" ;;
    *) echo "Unsupported macOS architecture: $(uname -m)" >&2; exit 1 ;;
  esac
fi

mkdir -p "$output_path"
cp "$archive" "$output_path/"
cp "$signature_path" "$output_path/"

archive_name="$(basename "$archive")"
node -e '
  const fs = require("fs");
  const [output, version, platform, signaturePath, url] = process.argv.slice(1);
  const signature = fs.readFileSync(signaturePath, "utf8").trim();
  const manifest = {
    version,
    notes: "Local SuperDownloader macOS update build",
    pub_date: new Date().toISOString().replace(/\.\d{3}Z$/, "Z"),
    platforms: { [platform]: { signature, url } },
  };
  fs.writeFileSync(output, `${JSON.stringify(manifest, null, 2)}\n`);
' "$output_path/latest.json" "$version" "$platform" "$signature_path" "$base_url/$archive_name"

echo "Local updater files written to $output_path"
echo "Serve with: npx http-server $output_dir -p 1422"
