"""Compare paired, instrumented trials with and without an attached reader."""

if not __debug__:
    raise SystemExit("Verification requires Python assertions")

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

if (live / "isolate").exists():
    # One changed pre-limit sign must be caught before acknowledging frame 9.
    count = len(results[1])
    command = [
        live / "isolate",
        here.parents[3] / "target/x86_64-unknown-linux-musl/release/examples/daemon_probe",
        str(count),
    ]
    changed = bytearray()
    with (live / "live").open("rb") as source:
        for n in range(1, count + 1):
            changed.extend(source.readline())
            changed.extend(source.read(640 * 480 * 2))
            fields = source.readline().split()
            if n == 9:
                assert int(fields[15]) != 0
                fields[15] = str(-int(fields[15])).encode()
            changed.extend(b" ".join(fields) + b"\n")
    failed = sp.run(command, input=changed, capture_output=True, timeout=10)
    assert failed.returncode != 0 and b"SHADOW-007 frame 9 request" in failed.stderr, failed.stderr
    assert failed.stdout.splitlines() == [f"matched {i}".encode() for i in range(1, 9)]
    print("Isolated stream control failed at changed frame 9, eight prior matches")
