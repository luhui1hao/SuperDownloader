#!/usr/bin/env bash

set -euo pipefail

if ! command -v brew >/dev/null 2>&1; then
  echo "Homebrew is required. Install it from https://brew.sh/, then run this command again." >&2
  exit 1
fi

brew bundle --file="$(cd "$(dirname "$0")/.." && pwd)/Brewfile"
npm ci
npm run tauri dev
