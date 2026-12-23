"""Count physical first-party application lines against a Git baseline.

Run from a checkout of the rewrite. Counts file contents, including whitespace,
comments and inline conditional blocks, not macro expansions or generated code.
"""

import argparse
import io
from pathlib import Path
import re
import subprocess
import tarfile


ROOT = Path(__file__).resolve().parents[1]


def count(paths):
    buckets = {"Swift desktop": 0, "Other Swift services": 0, "Rune (Rust)": 0, "Blood": 0}
    for name, source in paths:
        if name.startswith("Sources/") and name.endswith(".swift"):
            group = "Swift desktop" if name.startswith(("Sources/Spotty/", "Sources/SpottyApp/")) else "Other Swift services"
        elif name.startswith("Desktop/src/") and name.endswith(".rs"):
            if name.startswith("Desktop/src/demo") or name.endswith("/tests.rs"):
                continue
            group = "Rune (Rust)"
        elif name.startswith("Desktop/core/") and name.endswith(".blood"):
            if Path(name).parent != Path("Desktop/core") or name.endswith(("_tests.blood", "package.blood")):
                continue
            group = "Blood"
        else:
            continue
        buckets[group] += len(source.splitlines())
    buckets["App total"] = sum(buckets.values())
    buckets["Desktop subtotal"] = buckets["App total"] - buckets["Other Swift services"]
    return buckets


def current_sources():
    # Read the same explicit exclusions used to build the shipping Swift host.
    manifest = (ROOT / "Package.swift").read_text()
    block = manifest.split("private func desktopExclusions()", 1)[1].split("\n}", 1)[0]
    exclusions = re.findall(r'"([^"]+)"', block.rsplit("return common + [", 1)[1])
    omitted = [ROOT / "Sources/Spotty" / path for path in exclusions]
    if not omitted or not all(path.exists() for path in omitted):
        raise ValueError("Check SwiftPM desktop exclusions")
    for directory in ("Sources", "Desktop/src", "Desktop/core"):
        for path in (ROOT / directory).rglob("*"):
            if path.suffix in (".swift", ".rs", ".blood") and path.is_file():
                if not any(path.is_relative_to(prefix) for prefix in omitted):
                    yield str(path.relative_to(ROOT)), path.read_bytes()


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("baseline", help="Git revision of the SwiftUI application")
    base = args.parse_args().baseline
    data = subprocess.check_output(["git", "archive", "--format=tar", base, "Sources"], cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(data)) as files:
        before = count((f.name, files.extractfile(f).read()) for f in files if f.isfile() and f.name.endswith(".swift"))
    after = count(current_sources())
    print(f"{'Source':24} {'Before':>8} {'After':>8} {'Change':>8}")
    for name, old in before.items():
        print(f"{name:24} {old:8,d} {after[name]:8,d} {after[name] - old:+8,d}")


if __name__ == "__main__":
    main()
