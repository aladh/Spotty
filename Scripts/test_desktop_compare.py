"""Keep measurements usable when a scene fails or the runner loses its desktop."""

import contextlib
import io
import json
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import compare_desktop_ci


class SceneComparison(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.summary = self.root / "summary.json"

    def test_local_runs_cannot_request_a_display_change(self):
        with patch.dict("os.environ", {}, clear=True), self.assertRaisesRegex(ValueError, "GitHub-hosted"):
            compare_desktop_ci.compare(self.root)
        self.assertFalse((self.root / ".build").exists())

    def test_failed_pair_stops_trials_and_restores_the_display(self):
        with patch.object(compare_desktop_ci, "gui") as gui, contextlib.redirect_stdout(io.StringIO()):
            gui.bounded_command.side_effect = [None, RuntimeError("scene failed")]
            gui.restore_display_guardian.return_value = {"verified": True}
            with self.assertRaisesRegex(RuntimeError, "scene failed"):
                compare_desktop_ci.compare(self.root)
            self.assertEqual(gui.bounded_command.call_count, 2)
            gui.restore_display_guardian.assert_called_once_with(
                gui.start_display_guardian.return_value, self.root, self.root / ".build/scene-comparison/display",
                gui.compile_display_guardian.return_value)

    def test_three_complete_pairs_still_require_verified_restoration(self):
        with patch.object(compare_desktop_ci, "gui") as gui, contextlib.redirect_stdout(io.StringIO()):
            gui.restore_display_guardian.return_value = {"verified": False, "failure": "unexpected mode"}
            with self.assertRaisesRegex(RuntimeError, "unexpected mode"):
                compare_desktop_ci.compare(self.root)
            self.assertEqual(gui.bounded_command.call_count, 3)
            gui.restore_display_guardian.assert_called_once()

    def compare(self, renderer, text, *, exit_code=0, timeout=False):
        app = self.root / "SceneComparison.app"
        script = Path(__file__).resolve().parents[1] / "Desktop" / "compare.py"

        def scene(args, **options):
            self.assertEqual(args, [app / "Contents/MacOS/SceneComparison", "-SpottyComparisonScene", renderer])
            options["stdout"].write(text.encode())
            options["stderr"].write(b"diagnostic")
            if timeout:
                raise subprocess.TimeoutExpired(args, options["timeout"])
            return subprocess.CompletedProcess(args, exit_code)

        with patch.object(sys, "argv", [str(script), str(app), renderer, str(self.root)]), \
             patch.object(subprocess, "run", side_effect=scene), \
             contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
            runpy.run_path(str(script))

    def test_partial_samples_survive_exit_and_timeout(self):
        output = "SPOTTY_SAMPLE rune paused 1220x780@2 [{"
        for error, options in [(SystemExit, {"exit_code": 3}), (subprocess.TimeoutExpired, {"timeout": True})]:
            with self.assertRaises(error):
                self.compare("rune", output, **options)
            self.assertEqual((self.root / "rune.stdout").read_text(), output)
            self.assertEqual((self.root / "rune.log").read_text(), "diagnostic")
            self.assertFalse(self.summary.exists())

    def test_summary_only_compares_complete_runs_at_the_same_scale(self):
        samples = json.dumps([
            dict(checkpoint=str(i), playbackSampleCount=i * 3, elapsedSeconds=i / 2, residentBytes=(20 + i) * 2**20,
                 physicalFootprintBytes=20 * 2**20, cpuSeconds=i / 20, mainThreadCPUSeconds=i / 40)
            for i in range(21)
        ])

        def lines(renderer, scale):
            return "".join(f"SPOTTY_SAMPLE {renderer} {phase} 1220x780@{scale} {samples}\n"
                           for phase in ("paused", "playing", "playlist-playing", "playlist-paused"))

        with self.assertRaisesRegex(SystemExit, "Missing SwiftUI reference"):
            self.compare("rune", lines("rune", 2))
        self.assertFalse(self.summary.exists())
        self.assertTrue((self.root / "rune-playing.json").is_file())
        with self.assertRaises(SystemExit):
            self.compare("swiftui", "\n".join(lines("swiftui", 2).splitlines()[:2]))
        with self.assertRaisesRegex(SystemExit, "Window changed"):
            self.compare("swiftui", lines("swiftui", 2).replace("780@2", "677@2", 1))
        with self.assertRaisesRegex(SystemExit, "Incomplete"):
            self.compare("swiftui", lines("swiftui", 2).replace('"checkpoint": "1"', '"checkpoint": "2"'))
        with self.assertRaisesRegex(SystemExit, "Unexpected"):
            self.compare("swiftui", lines("swiftui", 2) * 2)
        self.assertFalse(self.summary.exists())
        self.compare("swiftui", lines("swiftui", 2))
        with self.assertRaises(SystemExit):
            self.compare("rune", lines("rune", 1))
        self.assertNotIn("rune", json.loads(self.summary.read_text()))
        self.compare("rune", lines("rune", 2))
        data = json.loads(self.summary.read_text())
        self.assertEqual(data["swiftui"], data["rune"])
        self.assertEqual(data["rune"]["playlist-playing"]["rss_mib"], 30.0)
        self.assertEqual(data["rune"]["paused"]["rss_mib"], 30.0)
        self.assertEqual(data["rune"]["playing"]["cpu_percent_one_core"], 10.0)
        self.assertEqual(data["rune"]["playing"]["main_thread_cpu_percent"], 5.0)
