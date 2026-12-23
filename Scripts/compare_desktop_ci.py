"""Give both desktop scenes the same usable display on a hosted Mac runner."""

from pathlib import Path
import time

import gui_regression as gui


def compare(root):
    # Use the same app-lifetime display mode and restoration checks as the
    # reference GUI suite. The comparison on a developer Mac never enters here.
    gui.hosted_display_environment()
    output = root / ".build/scene-comparison/display"
    output.mkdir(parents=True, exist_ok=False)
    deadline = time.monotonic() + 20 * 60
    executable = gui.compile_display_guardian(root, output, deadline)
    guardian = gui.start_display_guardian(root, output, executable, deadline)
    try:
        for trial in range(1, 4):
            gui.ensure_display_guardian(guardian)
            print(f"Home and playlist pair {trial}", flush=True)
            log = output / f"pair-{trial}.log"
            try:
                gui.bounded_command([str(root / "Desktop/compare.sh")], root, log, deadline)
            finally:
                if log.is_file():
                    print(log.read_text(errors="replace")[-6000:], flush=True)
            gui.ensure_display_guardian(guardian)
    finally:
        result = gui.restore_display_guardian(guardian, root, output, executable)
        if not result["verified"]:
            raise RuntimeError(f"Display restoration failed: {result['failure']}")
        print("Verified original hosted display after comparison", flush=True)


if __name__ == "__main__":
    compare(Path(__file__).resolve().parents[1])
