"""Compare SESSION-001 against the isolated pinned fork without rewriting fixtures."""
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from star_reference import source


def compile_reference(build):
    sources = []
    for name in ("star_find_core", "calibration_transform", "guide_move_plan"):
        for ext in ("h", "cpp"):
            path = build / f"{name}.{ext}"
            path.write_bytes(source("src/" + path.name))
        sources.append(build / f"{name}.cpp")
    (build / "guide_algorithm_identity.cpp").write_bytes(source("src/guide_algorithm_identity.cpp"))
    exe = build / "session"
    reference = ROOT / "verification/reference"
    subprocess.run([os.getenv("CXX", "c++"), "-std=c++17", "-ffp-contract=off", "-O2",
                    "-I", build, "-I", reference, reference / "session.cpp", *sources,
                    "-o", exe], check=True, timeout=60)
    return exe


def capture(build):
    exe = compile_reference(build)
    return subprocess.check_output([exe], input=(HERE / "frames.txt").read_text(),
                                   text=True, timeout=5)


def compare(expected, actual):
    names = "time_ms x y ra_px dec_px ra_request dec_request ra_limited dec_limited".split()
    for i, (saved, captured) in enumerate(zip(expected.splitlines(), actual.splitlines(), strict=True), 1):
        for name, left, right in zip(names, saved.split(), captured.split(), strict=True):
            if name in ("x", "y", "ra_px", "dec_px"):
                match = math.isclose(float(left), float(right), rel_tol=0, abs_tol=1e-12)
            else:
                match = int(left) == int(right)
            if not match:
                raise SystemExit(f"SESSION-001 row {i} {name} expected {left}, got {right}")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        actual = capture(Path(directory))
    compare((HERE / "observed.txt").read_text(), actual)
    print("SESSION-001 reproduced five centroids and one lost frame")
