"""Run one named, synthetic Mac process with a deadline. Preserve its raw samples."""

import json
from pathlib import Path
from statistics import median
import subprocess
import sys

app, renderer, root = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3])
executable = app / "Contents/MacOS/SceneComparison"
if app != root / "SceneComparison.app" or renderer not in ("swiftui", "rune"):
    raise SystemExit("Expected a generated synthetic comparison bundle")
# Write directly to the run directory. Even a timeout or a signal then leaves
# every complete sample and partial line that the comparison process emitted.
raw = root / f"{renderer}.stdout"
errors = root / f"{renderer}.log"
try:
    with raw.open("wb") as stdout, errors.open("wb") as stderr:
        completed = subprocess.run([executable, renderer], stdout=stdout, stderr=stderr, timeout=90)
except subprocess.TimeoutExpired:
    print(errors.read_text(errors="replace")[-2000:], file=sys.stderr)
    raise
if completed.returncode:
    print(errors.read_text(errors="replace")[-2000:], file=sys.stderr)
    raise SystemExit(f"{renderer} comparison exited with {completed.returncode}")
output = root / "summary.json"
summaries = json.loads(output.read_text()) if output.is_file() else {}
measurements = {}
for row in raw.read_text().splitlines():
    if not row.startswith(f"SPOTTY_SAMPLE {renderer} "):
        continue
    _, _, phase, size, payload = row.split(" ", 4)
    samples = json.loads(payload)
    (root / f"{renderer}-{phase}.json").write_text(json.dumps(samples, indent=2))
    samples_seen = samples[-1]["playbackSampleCount"] - samples[0]["playbackSampleCount"]
    duration = samples[-1]["elapsedSeconds"] - samples[0]["elapsedSeconds"]
    if len(samples) != 21 or samples_seen < 45 or duration < 9.5:
        raise SystemExit("Incomplete synthetic playback sample")
    measurements[phase] = {
        "window": size,
        "runtime_seconds": round(duration, 3),
        "playback_updates": samples_seen,
        "rss_mib": round(median(s["residentBytes"] for s in samples) / 2**20, 2),
        "footprint_mib": round(median(s["physicalFootprintBytes"] for s in samples) / 2**20, 2),
        "peak_sampled_rss_mib": round(max(s["residentBytes"] for s in samples) / 2**20, 2),
        "main_thread_cpu_percent": round((samples[-1]["mainThreadCPUSeconds"] - samples[0]["mainThreadCPUSeconds"]) * 100 / duration, 2),
        "cpu_percent_one_core": round((samples[-1]["cpuSeconds"] - samples[0]["cpuSeconds"]) * 100 / duration, 2),
    }
if set(measurements) != {"paused", "playing"}:
    raise SystemExit(f"No complete {renderer} measurements")
if renderer == "rune":
    for phase, values in measurements.items():
        if summaries["swiftui"][phase]["window"] != values["window"]:
            raise SystemExit("The two windows have different sizes or display scales")
summaries[renderer] = measurements
output.write_text(json.dumps(summaries, indent=2) + "\n")
print(renderer, json.dumps(measurements, sort_keys=True))
