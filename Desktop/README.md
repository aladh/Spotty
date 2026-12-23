# Spotty desktop

[Architecture decision](../docs/architecture/adrs/ADR-011-rune-blood-desktop.md) ·
[Product contracts](../docs/product/README.md) · [Safe testing](../docs/product/safe-testing.md)

The packaged app starts the window in this directory. Rune provides the native scene and
input system. Blood compiles the window and interaction logic into a static library linked
into the renderer. Its `ui.tokens` and `ui.authority` packages supply text measurement,
contrast checks and validation for delayed actions. Swift supplies the live services.

## Window layouts

[Wide playlist, 1728 × 1080](../Assets/RunePlaylist.png) ·
[Queue at the minimum size, 960 × 640](../Assets/RuneQueue.png) ·
[Previous Mac window](../Assets/PlaylistScreenshot.jpg)

The two Rune images use the same synthetic playlist and playback state. They are direct
scene captures at 1× without system window decorations. The playlist keeps the same
56-point rows as the previous scene. Opening the queue at the minimum width reduces
the cover size and leaves the title and duration columns visible.
In wide Liked Songs and Search song tables, drag the header dividers or focus
one and use the arrow keys. Home on either divider restores both default widths.
Blood's `ui.tokens.Area` splits the available width once for both headers and rows.

## Toolchains

Install [Rustup](https://rustup.rs/) and [Blood 0.0.19](https://github.com/anomalyco/blood/releases/tag/v0.0.19).
Keep the complete Blood distribution, including its standard library and license files.
One way to install it from the repository root is to use the pinned upstream installer.

```bash
mkdir -p .build
curl -fsSL https://raw.githubusercontent.com/anomalyco/blood/v0.0.19/tools/install/install.sh -o .build/install-blood.sh
sh .build/install-blood.sh --version 0.0.19
export PATH="$HOME/.blood/bin:$PATH"
cd Desktop
blood --version
cargo --version
```

Rustup reads the desktop's [toolchain](rust-toolchain.toml) in this directory. Cargo pins
[Rune](https://github.com/anomalyco/rune) by revision. The first build needs access to
GitHub and crates.io. [build.rs](build.rs) checks Blood's package lock and compares its C
header to [core.h](core.h). After changing an export, check the declarations and safety
comments in [core.rs](src/core.rs) and regenerate the header from this directory.

```bash
mkdir -p target
(cd core && blood build spotty --dev --emit staticlib --emit-header ../core.h -o ../target/libspotty_core.a)
```

## Build the Mac app

Follow [development setup](../docs/development/setup.md) and
[packaging](../docs/development/releases.md#package-sign-and-notarize). From the repository root,
`./Scripts/package-app.sh --release` compiles the Swift host, builds the renderer, includes
dependency notices and signs the bundle. A Swift-only build checks the service host but
cannot launch the window. `./script/build_and_run.sh --demo` uses the separately signed,
network-denied Mac Demo and synthetic services. The existing automated reference workloads
continue to use the SwiftUI scene.

## Verify licenses

`notices.py` inventories Cargo normal and build dependencies for Apple Silicon along with
Blood, the native UI packages and embedded fonts. Packaging includes the original license
texts in `DesktopNotices.md` and records package sources, input digests and license hashes
in `DesktopNotices.json`. Both are checked against the reviewed `notices.sha256` pin.

After changing a lockfile or toolchain, run the following from this directory. Inspect both
generated files and the dependency diff before committing the new pin.

```bash
mkdir -p target
python3 notices.py --update-pin target/DesktopNotices.md
python3 notices.py --verify target/DesktopNotices.md
```

## Test the desktop

Run from this directory with Swift 6.4 available for the protocol test.

```bash
(cd core && blood pkg fetch && blood check && blood test --release)
cargo fmt --all --check
cargo clippy --locked --lib -- -D warnings
cargo clippy --locked --features demo --all-targets -- -D warnings
cargo test --locked --features demo --lib
cargo test --locked --features demo --test wire
```

The input tests send pointer and keyboard events to a Rune runtime. The wire test exchanges
real Swift and Rust messages in both directions.

On macOS, run the service adapter tests against synthetic artist, release and playback data.
The [verification wrapper](../docs/development/verification.md) selects the full Swift package
at the repository root and enables the browsing harness. None of these checks launches the live app.

```bash
(cd .. && python3 Scripts/verify.py test --filter SpottyBrowsingHarnessTests.DesktopBrowsingChecks)
```

The renderer paints directly with partial damage. The pinned Rune revision can reuse the
wrong paint data when switching between several virtual lists
([anomalyco/rune#11867](https://github.com/anomalyco/rune/issues/11867)). Before enabling
`retained-paint` on a future revision, run `search_to_discography_with_both_rails_visible`
and compare the same scenes and CPU samples.

To inspect a rendered scene, build the fixture-only executable. It has no service host, Spotify login
or audio. Its fixture art comes from the repository's synthetic browsing harness.

```bash
cargo build --locked --release --features demo --bin spotty-demo
target/release/spotty-demo --scene playlist --snap target/playlist.png --size 1220x780 --scale 1
```

See [scenes.rs](src/demo/scenes.rs) for other states. Omit `--snap` for a window. On a Linux
test host use a C compiler, X11 development libraries, fontconfig, and a display for window
tests. The standalone executable is a development tool. The app targets Apple Silicon.

## Compare performance

On a Mac with a visible desktop and the [Demo signing identity](../docs/development/signing.md),
run `./compare.sh`. Leave the window visible. This builds a separate sandboxed executable
and runs both scenes in fresh processes with the same synthetic services. It samples
Home while paused, invokes Play/Pause from the app menu and samples Home while playing.
It then opens the same 1,000-song playlist, samples it while playing, invokes Play/Pause
again and samples the paused table. Each phase lasts 10 seconds after warm-up. The
harness checks the visible 1220 × 672 content area, display scale, playlist load state
and simulated playback at every sample. Both playlist phases include retained Home data.
The summary and per-run samples are under `../.build/scene-comparison/`.
The Desktop workflow runs three pairs and saves the measured app sizes and
available samples in `desktop-measurements`. Only use runs with both renderer
entries in that run's `summary.json`. The top-level summary repeats the most
recent pair and is only published after both processes complete with matching
window sizes and display scales. The separate
`desktop-scenes` artifact contains 1× images from the fixture executable.

To isolate rendering, build the release demo above and run `python3 measure.py` on a visible
display. This measures the standalone process on a 1,000-row playlist, including a scripted
browse workload. Results go to `target/measurements.json`. CPU uses one logical core as 100%.
Compare like OS, hardware, build profile, display scale, window size and workload. Neither
experiment measures audio decoding or authorizes live-account operations.

`python3 lines.py 855daac` compares physical application source lines against the SwiftUI
baseline. It counts comments, whitespace and inline conditional blocks. It omits the separate
engine, third-party dependencies, generated interfaces, harness-only Swift files in the new
build, standalone fixtures, test files and build scripts.
