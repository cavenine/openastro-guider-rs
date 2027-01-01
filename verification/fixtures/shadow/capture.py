"""Capture the isolated reference into a new private file, never a live device."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE.parent / "session"))
from check import compile_reference, compare


def boundary(directory):
    tree = subprocess.check_output(
        ["cargo", "tree", "--locked", "-p", "guider-shadow", "--edges", "normal"],
        cwd=ROOT,
        text=True,
    )
    for forbidden in ["guider-alpaca", "guider-equipment", "guider-daemon", "guider-protocol"]:
        if forbidden in tree:
            raise SystemExit(f"Forbidden observer dependency: {forbidden}")
    pressure = directory / "pressure"
    subprocess.run(
        [
            os.getenv("CXX", "c++"),
            "-std=c++17",
            "-O2",
            "-pthread",
            "-I",
            ROOT / "verification/reference",
            HERE / "pressure.cpp",
            "-o",
            pressure,
        ],
        check=True,
        timeout=30,
    )
    subprocess.run([pressure], check=True, timeout=5)


def capture(directory):
    boundary(directory)
    exe = compile_reference(directory)
    case = HERE.parent / "session"
    frames = (case / "frames.txt").read_bytes()
    baseline = subprocess.check_output([exe], input=frames, timeout=5).decode()
    compare((case / "observed.txt").read_text(), baseline)
    data = subprocess.check_output([exe, "--shadow"], input=frames, timeout=5)
    header, *rows, footer = map(json.loads, data.splitlines())
    assert header["profile"] == "SESSION-001" and footer == {"end": 6}
    assert len(rows) == 6 and rows[-1]["centroid"] is None
    for n, (frame, row) in enumerate(zip(frames.splitlines(), rows, strict=True), 1):
        assert row["frame"] == n
        assert [row["ready_ms"], *row["pixels"]] == list(map(int, frame.split()))
        if n < 6:
            fields = baseline.splitlines()[n - 1].split()
            assert row["centroid"] == list(map(float, fields[1:3]))
            expected = list(map(int, fields[-2:])) if n > 1 else [0, 0]
            assert row["pulse_ms"] == expected
            assert row["requested_ms"] == (list(map(int, fields[5:7])) if n > 1 else [0, 0])
    return data


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        if sys.argv[1:] == ["--boundary"]:
            boundary(Path(tmp))
            sys.exit(0)
        data = capture(Path(tmp))
    path = ROOT / "verification/replay/local"
    path.mkdir(mode=0o700, parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path, suffix=".ndjson", delete=False) as out:
        out.write(data)
        print(out.name)
