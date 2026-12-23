"""Sample the standalone demo in a real, visible Rune window. No Spotify service or audio."""

import argparse
import json
import os
from pathlib import Path
import platform
import selectors
import statistics
import subprocess
import time

BINARY = Path(__file__).resolve().parent / "target/release/spotty-demo"
FIELDS = ("visible_ms", "rss_mib", "sampled_peak_mib", "cpu_percent_one_core")
SCENES = ("paused", "playing", "browse")


def read_process(pid):
    if platform.system() == "Linux":
        # stat starts with pid (name) state. utime and stime are fields 14
        # and 15 in clock ticks. RSS (24) is measured in pages.
        fields = Path(f"/proc/{pid}/stat").read_text().rsplit(") ", 1)[1].split()
        cpu = (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")
        rss = int(fields[21]) * os.sysconf("SC_PAGE_SIZE")
    else:
        elapsed, size = subprocess.check_output(["ps", "-p", str(pid), "-o", "time=,rss="], text=True).split()
        cpu = 0.0
        for component in elapsed.split(":"):
            cpu = cpu * 60 + float(component)
        rss = int(size) * 1024
    return time.monotonic(), cpu, rss / (1024 * 1024)


def sample(scene, seconds):
    start = time.monotonic()
    with subprocess.Popen([BINARY, "--scene", "measure-" + scene, "--size", "1220x780"],
                          stdout=subprocess.PIPE, text=True) as app:
        try:
            with selectors.DefaultSelector() as selector:
                selector.register(app.stdout, selectors.EVENT_READ)
                if not selector.select(30) or app.stdout.readline().strip() != f"SPOTTY_VISIBLE {scene}":
                    raise RuntimeError(f"{scene}: no visible playlist. Check display and renderer availability.")
            visible_ms = (time.monotonic() - start) * 1000
            time.sleep(2)
            # Cumulative process CPU deltas avoid the startup-biased percentages
            # reported by ps. The sampler and the window server are separate PIDs.
            samples = [read_process(app.pid)]
            for i in range(1, 4 * seconds + 1):
                time.sleep(max(0, samples[0][0] + i / 4 - time.monotonic()))
                if app.poll() is not None:
                    raise RuntimeError(f"{scene} exited before measurement finished")
                samples.append(read_process(app.pid))
        finally:
            if app.poll() is None:
                app.terminate()
                try:
                    app.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    app.kill()
    wall = samples[-1][0] - samples[0][0]
    cpu = samples[-1][1] - samples[0][1]
    memory = [s[2] for s in samples]
    return dict(visible_ms=round(visible_ms, 1), rss_mib=round(statistics.median(memory), 2),
                sampled_peak_mib=round(max(memory), 2), cpu_percent_one_core=round(100 * cpu / wall, 2),
                wall_seconds=round(wall, 3), cpu_seconds=round(cpu, 3), samples=len(samples))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seconds", default=18, type=int, choices=range(6, 121), metavar="6..120")
    parser.add_argument("--runs", default=3, type=int, choices=range(1, 11), metavar="1..10")
    parser.add_argument("--output", default=BINARY.parent.parent / "measurements.json", type=Path)
    args = parser.parse_args()
    result = {
        "os": platform.system(), "os_release": platform.release(), "arch": platform.machine(),
        "window": "1220x780", "tracks": 1000, "warmup_seconds": 2, "sample_period_ms": 250,
        "cpu_first": os.getenv("RUNE_CPU_FIRST", "auto"), "demo_bytes": BINARY.stat().st_size,
        "runs": {s: [] for s in SCENES},
    }
    for i in range(args.runs):
        for scene in SCENES:
            row = sample(scene, args.seconds)
            print(i + 1, scene, row, flush=True)
            result["runs"][scene].append(row)
    result["summary"] = {
        scene: {key: statistics.median(r[key] for r in runs) for key in FIELDS}
        for scene, runs in result["runs"].items()
    }
    args.output.write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
