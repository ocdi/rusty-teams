#!/usr/bin/env bash
# Run from Git Bash with jq, rustup (MSVC), the Visual C++ build tools and Windows SDK.
# Mirrors .github/actions/setup-windows for a native Windows test build.
set -euo pipefail
cd "$(dirname "$0")/.."
for tool in git cargo rustc cygpath jq; do
    command -v "$tool" >/dev/null || { echo "Missing $tool. Use Git Bash with jq and Rust installed." >&2; exit 1; }
done
host=$(rustc -vV | sed -n 's/^host: //p' | tr -d '\r')
case "$host" in
    x86_64-pc-windows-msvc|aarch64-pc-windows-msvc) ;;
    *) echo "Select a native Windows MSVC toolchain (found $host)." >&2; exit 1 ;;
esac

root=$(cygpath -am "$PWD")
export CARGO_TARGET_DIR=$(cygpath -am "${CARGO_TARGET_DIR:-$root/target}")
export CARGO_INCREMENTAL=0
export TEAMS_BUILD_COMMIT=$(git rev-parse --short HEAD)
manifest=$(cargo metadata --locked --format-version 1 --filter-platform "$host" |
    jq -er '.packages[] | select(.name == "gpui-pre-windows") | .manifest_path' | tr -d '\r')
source_dir=$(dirname "$(cygpath -u "$manifest")")
test -f "$source_dir/Cargo.toml"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp -R "$source_dir" "$stage/gpui-pre-windows"
chmod -R u+w "$stage/gpui-pre-windows"
for patch in scripts/gpui-windows-patches/*.patch; do
    git -C "$stage/gpui-pre-windows" apply -p1 "$root/$patch"
done
patched=$(cygpath -m "$stage/gpui-pre-windows")

(cd tools/onnxruntime-dll && RUSTFLAGS="-C target-feature=-crt-static" cargo build --release --locked)
export CALLING_ONNXRUNTIME_DLL="$CARGO_TARGET_DIR/release/onnxruntime.dll"
test -f "$CALLING_ONNXRUNTIME_DLL"

# A local Cargo patch changes the registry entry in Cargo.lock. Restore the input
# lockfile even if compilation fails. Run only one build in this checkout.
cp Cargo.lock "$stage/Cargo.lock"
trap 'cp "$stage/Cargo.lock" Cargo.lock; rm -rf "$stage"' EXIT
cargo build -p app --release --config "patch.crates-io.gpui-pre-windows.path=\"$patched\""
echo "Build $TEAMS_BUILD_COMMIT: $CARGO_TARGET_DIR/release/teams.exe"
sha256sum "$CARGO_TARGET_DIR/release/teams.exe"
