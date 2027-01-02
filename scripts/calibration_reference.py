"""Compare isolated pin results with the checked-in simulated calibration traces."""
from pathlib import Path
import subprocess
import tempfile

from oracle import REF, ROOT, compile_cpp, export


def capture():
    with tempfile.TemporaryDirectory() as directory:
        build = Path(directory)
        names = [f"src/{kernel}.{ext}" for kernel in ("calibration_fit", "calibration_transform", "calibration_run")
                 for ext in ("h", "cpp")]
        sources = export("fork", build, [*names, "src/guide_move_plan.h"])
        exe = build / "run"
        compile_cpp(exe, REF / "calibration.cpp", *sources, includes=[build])
        return subprocess.check_output([exe], text=True, timeout=10)


def main():
    expected = (ROOT / "verification/fixtures/calibration/runs.txt").read_text()
    actual = capture()
    if actual != expected:
        raise SystemExit(f"Calibration reference changed. Captured\n{actual}")
    print("Six calibration runs reproduced")


if __name__ == "__main__":
    main()
