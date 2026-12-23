#!/bin/bash
# An isolated, checksummed Blood installation for the Apple Silicon CI jobs.
set -euo pipefail
cd "$(dirname "$0")"
[[ "$(uname -sm)" == "Darwin arm64" ]]
toolchain="$(mktemp -d "${RUNNER_TEMP:?}/blood.XXXXXXXX")"
archive="$toolchain/blood-0.0.19-macos-arm64.tar.gz"
curl --fail --silent --show-error --location --retry 3 \
    https://github.com/anomalyco/blood/releases/download/v0.0.19/blood-0.0.19-macos-arm64.tar.gz \
    --output "$archive"
echo "7cbb55dae59d7224e2d1fb1c6a204a4d360105c258f7a8a0e463637ced922128  $archive" | shasum -a 256 -c -
tar -xzf "$archive" -C "$toolchain"
"$toolchain/blood" --version
echo "$toolchain" >> "$GITHUB_PATH"
echo "BLOOD_PKG_CACHE=$toolchain/packages" >> "$GITHUB_ENV"
# rustup reads this crate's rust-toolchain.toml, independently of the playback engine.
cargo --version
rustc --version
