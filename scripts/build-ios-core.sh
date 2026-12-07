#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
IOS_DIR="$ROOT/mobile/ios"
GENERATED_DIR="$IOS_DIR/Generated"
FRAMEWORK_OUT="$IOS_DIR/Frameworks/SuperDownloaderCore.xcframework"
PROFILE="${PROFILE:-release}"
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-16.0}"

cd "$ROOT"

CARGO_FLAGS=()
if [[ "$PROFILE" == "release" ]]; then
  CARGO_FLAGS+=(--release)
fi

echo "Building sd-ffi for iOS device (aarch64-apple-ios) and simulator (aarch64-apple-ios-sim)..."
cargo build -p sd-ffi --lib --target aarch64-apple-ios ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"}
cargo build -p sd-ffi --lib --target aarch64-apple-ios-sim ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"}

DEVICE_LIB="$ROOT/target/aarch64-apple-ios/$PROFILE/libsd_ffi.a"
SIM_LIB="$ROOT/target/aarch64-apple-ios-sim/$PROFILE/libsd_ffi.a"

rm -rf "$GENERATED_DIR" "$FRAMEWORK_OUT"
mkdir -p "$GENERATED_DIR" "$IOS_DIR/Frameworks"

echo "Generating Swift UniFFI bindings..."
cargo run -p sd-ffi --bin uniffi-bindgen -- generate \
  --library "$DEVICE_LIB" \
  --language swift \
  --out-dir "$GENERATED_DIR"

HEADERS_DIR="$GENERATED_DIR/headers"
mkdir -p "$HEADERS_DIR"
mv "$GENERATED_DIR/sd_ffiFFI.h" "$HEADERS_DIR/"
mv "$GENERATED_DIR/sd_ffiFFI.modulemap" "$HEADERS_DIR/module.modulemap"

echo "Creating XCFramework at $FRAMEWORK_OUT..."
xcodebuild -create-xcframework \
  -library "$DEVICE_LIB" -headers "$HEADERS_DIR" \
  -library "$SIM_LIB" -headers "$HEADERS_DIR" \
  -output "$FRAMEWORK_OUT"

echo "iOS core build complete: $FRAMEWORK_OUT"
