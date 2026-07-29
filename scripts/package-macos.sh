#!/usr/bin/env bash

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

npm run prepare:sidecars:mac

tauri_args=(build --config src-tauri/tauri.package.conf.json --bundles app,dmg)
if [[ -n "${TAURI_TARGET:-}" ]]; then
  tauri_args+=(--target "$TAURI_TARGET")
fi
npm run tauri -- "${tauri_args[@]}"

echo "macOS package output: src-tauri/target/release/bundle"
