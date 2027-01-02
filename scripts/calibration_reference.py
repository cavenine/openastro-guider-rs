"""Compare isolated pin results with the checked-in simulated calibration traces."""
from pathlib import Path
import subprocess
import tempfile

from oracle import REF, ROOT, compile_cpp, pinned


def capture():
    with tempfile.TemporaryDirectory() as directory:
        build = Path(directory)
        sources = []
        for name in ["calibration_fit", "calibration_transform", "calibration_run", "guide_move_plan"]:
            (build / f"{name}.h").write_bytes(pinned("fork", f"src/{name}.h"))
            if name != "guide_move_plan":
                path = build / f"{name}.cpp"
                path.write_bytes(pinned("fork", f"src/{name}.cpp"))
                sources.append(path)
        exe = build / "run"
        compile_cpp(exe, REF / "calibration.cpp", *sources, includes=[build])
        return subprocess.check_output([exe], text=True, timeout=10)


if __name__ == "__main__":
    expected = (ROOT / "verification/fixtures/calibration/runs.txt").read_text()
    actual = capture()
    if actual != expected:
        raise SystemExit(f"Calibration reference changed. Captured\n{actual}")
    print("Six calibration runs reproduced")
