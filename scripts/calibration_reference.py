"""Compare isolated pin results with the checked-in simulated calibration traces."""
from pathlib import Path
import os
import subprocess
import tempfile

from star_reference import ROOT, source


def capture():
    with tempfile.TemporaryDirectory() as directory:
        build = Path(directory)
        sources = []
        for name in ["calibration_fit", "calibration_transform", "calibration_run", "guide_move_plan"]:
            (build / f"{name}.h").write_bytes(source(f"src/{name}.h"))
            if name != "guide_move_plan":
                path = build / f"{name}.cpp"
                path.write_bytes(source(f"src/{name}.cpp"))
                sources.append(path)
        exe = build / "run"
        subprocess.run([os.getenv("CXX", "c++"), "-std=c++17", "-I", build,
                        ROOT / "verification/reference/calibration.cpp", *sources, "-o", exe],
                       check=True, timeout=60)
        return subprocess.check_output([exe], text=True, timeout=10)


if __name__ == "__main__":
    expected = (ROOT / "verification/fixtures/calibration/runs.txt").read_text()
    actual = capture()
    if actual != expected:
        raise SystemExit(f"Calibration reference changed. Captured\n{actual}")
    print("Six calibration runs reproduced")
