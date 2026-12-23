"""Collect license texts for the locked Apple Silicon renderer, excluding demo-only features."""

from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
TARGET = "aarch64-apple-darwin"


def cargo(*arguments):
    return subprocess.check_output(["cargo", *arguments, "--locked"], cwd=ROOT, text=True)


def dependencies():
    metadata = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))
    # Include procedural macros conservatively. Never infer the app dependency set
    # from the host platform, Cargo.lock alone, or a developer's target directory.
    tree = cargo("tree", "--target", TARGET, "--edges", "normal", "--prefix", "none", "--format", "{p}")
    required = {tuple(row.split()[:2]) for row in tree.splitlines()}
    for package in metadata["packages"]:
        identity = package["name"], "v" + package["version"]
        if identity in required:
            required.remove(identity)
            if identity[0] != "spotty-desktop":
                yield package
    if required:
        raise ValueError(f"Missing license metadata for {sorted(required)}")


def render():
    sections = ["# Spotty desktop notices", "", "## Components", ""]
    texts = defaultdict(list)

    def append(owner, files):
        if not files:
            raise ValueError(f"Missing license for {owner}")
        for path in sorted(files):
            text = path.read_text(encoding="utf-8").strip()
            if not text:
                raise ValueError(f"Empty license for {owner}")
            texts[text].append(f"{owner} / {path.name}")

    tool = Path(shutil.which("blood")).resolve().parent
    append("Blood", [tool / name for name in ("LICENSE", "UNICODE-LICENSE.txt", "THIRD-PARTY-NOTICES.md")])
    sections.append("- Blood 0.0.19, ui.tokens and ui.authority (MIT) — https://github.com/anomalyco/blood")
    rune = None
    for package in sorted(dependencies(), key=lambda p: (p["name"], p["version"])):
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
        append(name, files)
    if rune is None:
        raise ValueError("Missing Rune checkout")
    append("Rune", [rune / "THIRD_PARTY_NOTICES.md"])
    append("Rune fonts", list((rune / "crates/rune-text-fonts/assets").glob("*-LICENSE.txt")))
    for text, owners in texts.items():
        sections += ["", "## " + ", ".join(sorted(owners)), "", text]
    return "\n".join(sections) + "\n"


if __name__ == "__main__":
    dest = Path(sys.argv[1])
    dest.write_text(render(), encoding="utf-8")
    print(f"{sha256(dest.read_bytes()).hexdigest()}  {dest.name}")
