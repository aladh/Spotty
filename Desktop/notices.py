"""Inventory the locked Apple Silicon desktop independently of the playback engine."""

import argparse
from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import subprocess

ROOT = Path(__file__).resolve().parent
TARGET = "aarch64-apple-darwin"
EDGES = "normal,build"
INPUTS = ("Cargo.lock", "Cargo.toml", "rust-toolchain.toml", "core/package.blood", "core/package.lock")
PIN = ROOT / "notices.sha256"


def digest(data):
    return sha256(data).hexdigest()


def inputs():
    return {name: digest((ROOT / name).read_bytes()) for name in INPUTS}


def cargo(*arguments):
    return subprocess.check_output(["cargo", *arguments, "--locked"], cwd=ROOT, text=True)


def dependencies():
    metadata = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))
    tree = cargo("tree", "--target", TARGET, "--edges", EDGES, "--prefix", "none", "--format", "{p}")
    required = {tuple(row.split()[:2]) for row in tree.splitlines()}
    packages = {}
    for package in metadata["packages"]:
        identity = package["name"], "v" + package["version"]
        if identity in required:
            if identity in packages:
                raise ValueError(f"Ambiguous package source for {identity}")
            packages[identity] = package
    missing = required.difference(packages)
    if missing:
        raise ValueError(f"Missing license metadata for {sorted(missing)}")
    return [p for identity, p in sorted(packages.items()) if identity[0] != "spotty-desktop"]


def blood_packages():
    # Blood locks are record literals. Fail on unfamiliar records rather than
    # attributing a new package to the compiler distribution by default.
    lock = (ROOT / "core/package.lock").read_text()
    records = []
    for body in re.findall(r"LockedDep\s*\{([^{}]+)\}", lock):
        record = dict(re.findall(r'(\w+):\s*"([^"]+)"', body))
        if record.get("url") != "https://github.com/anomalyco/blood.git" or record.get("ref") != "refs/tags/v0.0.19":
            raise ValueError("Review the new Blood dependency and its license")
        records.append(record)
    if sorted(r["name"] for r in records) != ["ui.authority", "ui.tokens"] or len(records) != lock.count("LockedDep"):
        raise ValueError("Review changes to the Blood dependency list")
    return records


def render():
    sections = ["# Spotty desktop notices", "", "## Components", ""]
    texts = defaultdict(list)
    manifest = {"target": TARGET, "edges": EDGES, "inputs": inputs(), "packages": []}

    def append(owner, files):
        if not files:
            raise ValueError(f"Missing license for {owner}")
        hashes = {}
        for path in sorted(set(files)):
            data = path.read_bytes()
            text = data.decode("utf-8")
            if not text.strip():
                raise ValueError(f"Empty license for {owner}")
            texts[text].append(f"{owner} / {path.name}")
            hashes[path.name] = digest(data)
        return hashes

    tool = Path(shutil.which("blood")).resolve().parent
    licenses = append("Blood", [tool / name for name in ("LICENSE", "UNICODE-LICENSE.txt", "THIRD-PARTY-NOTICES.md")])
    manifest["blood"] = {"version": "0.0.19", "packages": blood_packages(), "licenses": licenses}
    sections.append("- Blood 0.0.19, ui.tokens and ui.authority (MIT) — https://github.com/anomalyco/blood")
    rune = None
    for package in dependencies():
        name = f'{package["name"]} {package["version"]}'
        source = package["source"]
        sections.append(f'- {name} ({package["license"]}) — {package["repository"] or source}')
        folder = Path(package["manifest_path"]).parent
        files = [
            path for path in folder.iterdir()
            if path.is_file() and path.name.lower().startswith(("license", "licence", "copying", "copyright", "notice"))
        ]
        if source.startswith("git+https://github.com/anomalyco/rune?"):
            rune = folder.parent.parent
            files.append(rune / "LICENSE")
        entry = {key: package[key] for key in ("name", "version", "source", "license")}
        entry["licenses"] = append(name, files)
        manifest["packages"].append(entry)
    if rune is None:
        raise ValueError("Missing Rune checkout")
    manifest["rune_notices"] = append("Rune", [rune / "THIRD_PARTY_NOTICES.md"])
    manifest["fonts"] = append("Rune fonts", list((rune / "crates/rune-text-fonts/assets").glob("*-LICENSE.txt")))
    for text, owners in texts.items():
        sections += ["", "## " + ", ".join(sorted(owners)), "", text]
    markdown = ("\n".join(sections) + "\n").encode()
    manifest["markdown_sha256"] = digest(markdown)
    return markdown, (json.dumps(manifest, indent=2, sort_keys=True) + "\n").encode()


def verify(dest):
    # Also runs in the signing lane, which deliberately has no Rust or Blood.
    data = dest.with_suffix(".json").read_bytes()
    if digest(data) != PIN.read_text().strip():
        raise ValueError("Desktop notice inventory does not match the reviewed digest")
    manifest = json.loads(data)
    if manifest["inputs"] != inputs() or manifest["target"] != TARGET or manifest["edges"] != EDGES:
        raise ValueError("Desktop dependency inputs changed")
    if digest(dest.read_bytes()) != manifest["markdown_sha256"]:
        raise ValueError("Desktop license text is missing or changed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--verify", action="store_true")
    mode.add_argument("--update-pin", action="store_true")
    args = parser.parse_args()
    dest = args.destination
    if dest.suffix != ".md":
        parser.error("Pass the path to DesktopNotices.md")
    if not args.verify:
        markdown, data = render()
        dest.write_bytes(markdown)
        dest.with_suffix(".json").write_bytes(data)
        if args.update_pin:
            PIN.write_text(digest(data) + "\n")
    verify(dest)
    print(f"Verified desktop licenses in {dest.name} and {dest.with_suffix('.json').name}")


if __name__ == "__main__":
    main()
