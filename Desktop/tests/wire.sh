#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
scratch="$(mktemp -d "${TMPDIR:-/tmp}/spotty-wire.XXXXXXXX")"
trap 'rm -rf -- "$scratch"' EXIT
flags=(-module-cache-path "$scratch/cache" -swift-version 6 -warnings-as-errors -package-name Spotty -parse-as-library -I "$scratch" -L "$scratch")
for name in SpottyDomain SpottyRuntimeContracts; do
    swiftc "${flags[@]}" -module-name "$name" -emit-library -static -emit-module \
        -emit-module-path "$scratch/$name.swiftmodule" "Sources/$name/"*.swift -o "$scratch/lib$name.a"
done
swiftc "${flags[@]}" -lSpottyRuntimeContracts -lSpottyDomain Sources/Spotty/Desktop/DesktopProtocol.swift \
    Desktop/tests/Wire.swift -o "$scratch/wire"
"$scratch/wire"
