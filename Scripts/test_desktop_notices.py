"""Exercise the same toolchain-free verifier used by bundle validation."""

import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("notices", Path(__file__).resolve().parents[1] / "Desktop/notices.py")
notices = importlib.util.module_from_spec(spec)
spec.loader.exec_module(notices)


class DesktopNotices(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = Path(directory.name)
        # This suite also runs on hosts without Cargo or Blood. Exercise
        # rendering and validation against a tiny local toolchain instead.
        rune = root / "rune"
        crate = rune / "crates/rune"
        crate.mkdir(parents=True)
        fonts = rune / "crates/rune-text-fonts/assets"
        fonts.mkdir(parents=True)
        for path in [root / "LICENSE", root / "UNICODE-LICENSE.txt", root / "THIRD-PARTY-NOTICES.md",
                     rune / "LICENSE", rune / "THIRD_PARTY_NOTICES.md", fonts / "Font-LICENSE.txt"]:
            path.write_bytes(b"  original text with whitespace  \r\n")
        packages = [dict(name="rune", version="0.0.0", license="MIT", repository=None,
                         source="git+https://github.com/anomalyco/rune?rev=test",
                         manifest_path=str(crate / "Cargo.toml"))]
        with patch.object(notices, "dependencies", return_value=packages), \
             patch.object(notices.shutil, "which", return_value=root / "blood"):
            self.markdown, self.data = notices.render()
        pin = root / "notices.sha256"
        pin.write_text(notices.digest(self.data))
        override = patch.object(notices, "PIN", pin)
        override.start()
        self.addCleanup(override.stop)
        self.dest = root / "DesktopNotices.md"
        self.dest.write_bytes(self.markdown)
        self.manifest = self.dest.with_suffix(".json")
        self.manifest.write_bytes(self.data)

    def test_complete_inventory_is_verifiable_without_build_tools(self):
        with patch.object(notices, "cargo", side_effect=AssertionError):
            notices.verify(self.dest)
        self.assertIn(b"  original text with whitespace  \r\n", self.markdown)
        manifest = json.loads(self.data)
        self.assertEqual(manifest["edges"], "normal,build")
        self.assertTrue(all(p["licenses"] and p["source"] for p in manifest["packages"]))

    def test_truncated_text_and_missing_dependency_fail_verification(self):
        self.dest.write_bytes(self.markdown[:1])
        with self.assertRaises(ValueError):
            notices.verify(self.dest)
        self.dest.write_bytes(self.markdown)
        shortened = json.loads(self.data)
        shortened["packages"].pop()
        self.manifest.write_text(json.dumps(shortened, indent=2, sort_keys=True) + "\n")
        with self.assertRaises(ValueError):
            notices.verify(self.dest)
