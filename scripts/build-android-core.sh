#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
JNILIBS_DIR="$ROOT/mobile/android/app/src/main/jniLibs"
KOTLIN_OUT_DIR="$ROOT/mobile/android/app/src/main/java"
PROFILE="${PROFILE:-release}"
TARGETS="${TARGETS:-arm64-v8a}"

cd "$ROOT"

if ! command -v cargo-ndk >/dev/null 2>&1; then
  echo "cargo-ndk is required. Install with: cargo install cargo-ndk" >&2
  exit 1
fi

if [[ -z "${ANDROID_NDK_HOME:-}" ]]; then
  SDK_ROOT="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
  NDK_PARENT="$SDK_ROOT/ndk"
  if [[ -d "$NDK_PARENT" ]]; then
    LATEST_NDK="$(ls -1 "$NDK_PARENT" | sort -V | tail -n 1 || true)"
    if [[ -n "$LATEST_NDK" && -d "$NDK_PARENT/$LATEST_NDK" ]]; then
      export ANDROID_NDK_HOME="$NDK_PARENT/$LATEST_NDK"
      echo "Auto-detected ANDROID_NDK_HOME=$ANDROID_NDK_HOME"
    fi
  fi
fi

IFS=',' read -r -a ABI_LIST <<< "$TARGETS"
NDK_ARGS=()
CLEAN_ABIS=()
for raw_abi in "${ABI_LIST[@]}"; do
  abi="$(echo "$raw_abi" | xargs)"
  if [[ -n "$abi" ]]; then
    CLEAN_ABIS+=("$abi")
    NDK_ARGS+=(-t "$abi")
  fi
done

if [[ "${#CLEAN_ABIS[@]}" -eq 0 ]]; then
  echo "No Android ABI targets specified." >&2
  exit 1
fi

NDK_ARGS+=(-o "$JNILIBS_DIR" build -p sd-ffi --lib)
if [[ "$PROFILE" == "release" ]]; then
  NDK_ARGS+=(--release)
fi

echo "Building sd-ffi Android .so libraries ($PROFILE: ${CLEAN_ABIS[*]})..."
PAGE_FLAG="-C link-arg=-Wl,-z,max-page-size=16384"
RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }$PAGE_FLAG" cargo ndk "${NDK_ARGS[@]}"

FIRST_ABI="${CLEAN_ABIS[0]}"
LIB_PATH="$JNILIBS_DIR/$FIRST_ABI/libsd_ffi.so"
if [[ ! -f "$LIB_PATH" ]]; then
  echo "Expected compiled library not found at $LIB_PATH" >&2
  exit 1
fi

mkdir -p "$KOTLIN_OUT_DIR"
echo "Generating Kotlin UniFFI bindings into $KOTLIN_OUT_DIR..."
cargo run -p sd-ffi --bin uniffi-bindgen -- generate \
  --library "$LIB_PATH" \
  --language kotlin \
  --out-dir "$KOTLIN_OUT_DIR"

if [[ "$PROFILE" == "release" && -n "${ANDROID_NDK_HOME:-}" ]]; then
  STRIP_BIN="$(find "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt" -type f -name llvm-strip 2>/dev/null | head -n 1 || true)"
  if [[ -n "$STRIP_BIN" ]]; then
    for abi in "${CLEAN_ABIS[@]}"; do
      abi_lib="$JNILIBS_DIR/$abi/libsd_ffi.so"
      if [[ -f "$abi_lib" ]]; then
        "$STRIP_BIN" --strip-unneeded "$abi_lib"
      fi
    done
    echo "Stripped release .so binaries with llvm-strip."
  fi
fi

echo "Android core build complete: $JNILIBS_DIR & $KOTLIN_OUT_DIR"
