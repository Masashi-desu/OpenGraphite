#!/usr/bin/env bash
# Called by XcodeGen targets. Use a host CLI to stage the same resources for all slices.
set -euo pipefail
cd "$PROJECT_DIR"
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
export CARGO_TARGET_DIR="$PROJECT_DIR/Core/target"
export MACOSX_DEPLOYMENT_TARGET=14.0
host="$(uname -m)"
cargo_args=(build --locked --release --manifest-path Core/Cargo.toml)
cargo "${cargo_args[@]}" -p ogkiln
host_cli="$CARGO_TARGET_DIR/release/ogkiln"
slices=()
helpers=()
mkdir -p "$TARGET_BUILD_DIR" "$DERIVED_FILE_DIR"
for cpu in ${ARCHS:-$host}; do
  case "$cpu" in
    arm64) target="aarch64-apple-darwin" ;;
    x86_64) target="x86_64-apple-darwin" ;;
    *) echo "Unsupported CPU $cpu" >&2; exit 1 ;;
  esac
  output="$CARGO_TARGET_DIR/release"
  options=()
  if [[ "$host" != "$cpu" ]]; then
    options=(--target "$target")
    output="$CARGO_TARGET_DIR/$target/release"
  fi
  if [[ "$1" == "app" ]]; then
    cargo "${cargo_args[@]}" ${options[@]+"${options[@]}"} -p og-ffi
    slices+=("$output/libog_ffi.a")
  else
    cargo "${cargo_args[@]}" ${options[@]+"${options[@]}"} -p ogkiln
    slices+=("$output/ogkiln")
    xcrun swiftc -O -target "$cpu-apple-macosx14.0" Tools/ogcapture/main.swift -o "$DERIVED_FILE_DIR/ogcapture-$cpu"
    helpers+=("$DERIVED_FILE_DIR/ogcapture-$cpu")
  fi
done
if [[ "$1" == "app" ]]; then
  xcrun lipo -create "${slices[@]}" -output "$DERIVED_FILE_DIR/libog_ffi.a"
  python3 Scripts/build_client.py --cli "$host_cli" --output "$TARGET_BUILD_DIR/$UNLOCALIZED_RESOURCES_FOLDER_PATH"
else
  xcrun lipo -create "${slices[@]}" -output "$TARGET_BUILD_DIR/ogkiln"
  xcrun lipo -create "${helpers[@]}" -output "$TARGET_BUILD_DIR/ogcapture"
fi
