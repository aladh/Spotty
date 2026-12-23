#!/bin/zsh
# A separate, sandboxed synthetic executable for measuring both Mac scenes.
# No request is sent to Launch Services and no installed app is replaced.
set -euo pipefail
project_root="${0:A:h:h}"
cd "$project_root"
work="$project_root/.build/scene-comparison"
mkdir -p "$work"
# The previous pair remains in its run directory. Only expose a summary
# for the current invocation after both processes have succeeded.
rm -f -- "$work/summary.json"
source Scripts/swiftpm-env.sh
source Scripts/embed-sparkle.sh
if [[ "${GITHUB_ACTIONS:-}" == "true" ]]; then
    identity=-
else
    identity="${SPOTTY_DEVELOPMENT_SIGNING_IDENTITY:?Set SPOTTY_DEVELOPMENT_SIGNING_IDENTITY to your existing Apple Development identity}"
fi
if [[ "${SPOTTY_PREBUILT_DESKTOP:-0}" != 1 ]]; then
    ./Desktop/build.sh release
fi
out="$(mktemp -d "$work/run.XXXXXXXX")"
app="$out/SceneComparison.app"
export SPOTTY_BUILD_BROWSING_HARNESS=1
flags=(--disable-sandbox --sdk "$SDKROOT" --scratch-path "$work/build" --configuration release
       -Xswiftc -O -Xswiftc -enable-testing -Xswiftc -DSPOTTY_BROWSING_OPTIMIZED)
swift build "${flags[@]}" --product SpottyBrowsingHarness "${spotty_swiftc_warnings_as_errors[@]}"
bin="$(swift build "${flags[@]}" --show-bin-path)"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin/SpottyBrowsingHarness" "$app/Contents/MacOS/SceneComparison"
cp -R "$bin/Spotty_SpottyBrowsingSupport.bundle" "$app/Contents/Resources/"
cp Tests/BrowsingHarness/demo.json "$app/Contents/Resources/scenario.json"
spotty_embed_sparkle "$app" "$identity" --scratch-path "$work/build" --timestamp=none
# A single code signature keeps the sandbox identity stable for both launches.
python3 - "$out" "$app" "$identity" <<'PY'
from pathlib import Path
import plistlib
import sys

out, app = map(Path, sys.argv[1:3])
(app / "Contents/Info.plist").write_bytes(plistlib.dumps({
    "CFBundleIdentifier": "dev.spotty.scene-comparison",
    "CFBundleExecutable": "SceneComparison", "CFBundlePackageType": "APPL",
    "CFBundleName": "Scene Comparison", "LSMinimumSystemVersion": "27.0",
    "NSPrincipalClass": "NSApplication",
}))
entitlements = {"com.apple.security.app-sandbox": True}
if sys.argv[3] == "-":
    # The CI identity has no Apple team. Apply the same hardened-runtime
    # exception as the ad-hoc package so dyld can load embedded libraries.
    entitlements.update(plistlib.loads(Path("Packaging/AdHoc.entitlements").read_bytes()))
(out / "entitlements.plist").write_bytes(plistlib.dumps(entitlements))
PY
lib="$app/Contents/Frameworks/libspotty_desktop.dylib"
cp Desktop/target/package/release/libspotty_desktop.dylib "$lib"
codesign --force --options runtime --timestamp=none --sign "$identity" "$lib"
codesign --force --options runtime --timestamp=none --sign "$identity" \
    --entitlements "$out/entitlements.plist" "$app"
codesign --verify --deep --strict "$app"
if [[ "${GITHUB_ACTIONS:-}" != "true" ]]; then
    codesign --verify --strict -R '=anchor apple generic' "$app"
fi
# Keep independent evidence from either process on failure. Publish only a
# complete matching pair and fail this command when either launch fails.
result=0
for renderer in swiftui rune; do
    python3 Desktop/compare.py "$app" "$renderer" "$out" || result=1
done
if (( result != 0 )); then exit "$result"; fi
cp "$out/summary.json" "$out/publish.json"
mv "$out/publish.json" "$work/summary.json"
