"""Compare paired, instrumented trials with and without an attached reader."""

import json
import os
from pathlib import Path
import statistics
import subprocess as sp
import sys

here = Path(__file__).resolve().parent
control, live = (Path(arg).resolve() for arg in sys.argv[1:])
assert not (control / "live").exists()
assert (live / "live").is_file() and (live / "partial").is_file()
results = []
for role, work in [("control", control), ("restart", live)]:
    sp.run([sys.executable, here / "inspect_trace.py", work], check=True, timeout=15)
    sp.run(
        [
            "cargo",
            "test",
            "--locked",
            "-p",
            "guider-shadow",
            "--test",
            "daemon",
            "fresh_daemon",
            "--",
            "--ignored",
            "--exact",
        ],
        check=True,
        cwd=here.parents[3],
        timeout=180,
        env=dict(os.environ, SHADOW_TRIAL_DIR=str(work)),
    )
    data = json.loads((work / "timing.json").read_text())
    for key in ("copy_ns", "decision_ns"):
        values = data[key]
        print(
            role,
            key,
            "samples",
            len(values),
            "median",
            statistics.median(values),
            "max",
            max(values),
        )
    results.append(
        [line.split(",")[7:11] for line in (work / "moves.csv").read_text().splitlines()]
    )
for n, (a, b) in enumerate(zip(*results, strict=True), 1):
    assert a == b, f"SHADOW-007 frame {n} control {a} restart {b}"
print("Matched both signed requests and both limited durations on every frame")
