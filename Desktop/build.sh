#!/bin/bash
# Build the renderer separately. There is no playback workspace or engine
# dependency here. CI transfers this output to the Rust-free signing job.
set -euo pipefail
cd "$(dirname "$0")"
if [[ "$(uname -sm)" != "Darwin arm64" ]]; then
    echo "Spotty.app requires an Apple Silicon Mac. See Desktop/README.md for the standalone demo." >&2
    exit 1
fi
case "${1:-}" in
    debug) options=(--profile dev) ;;
    release) options=(--profile release) ;;
    *) echo "usage: Desktop/build.sh debug|release" >&2; exit 2 ;;
esac
output="target/package/$1"
export CARGO_TARGET_DIR="$PWD/target"
export MACOSX_DEPLOYMENT_TARGET=27.0
cargo build --locked --lib "${options[@]}"
mkdir -p "$output"
cp "target/$1/libspotty_desktop.dylib" "$output/"
python3 notices.py "$output/DesktopNotices.md"
git rev-parse HEAD > "$output/revision"
(cd "$output" && shasum -a 256 revision libspotty_desktop.dylib DesktopNotices.md DesktopNotices.json > SHA256SUMS)
