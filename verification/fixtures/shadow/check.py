"""SHADOW-006. Isolate the static observer and replay fresh C++ observations."""

import json
from pathlib import Path
import subprocess as sp
import tempfile
from capture import compile_reference

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
TARGET = "x86_64-unknown-linux-musl"


def sequence(tmp, expected):
    # Independent, low-amplitude four-minute input. No pulse can reach a cap.
    reference = compile_reference(Path(tmp))
    header = json.loads(expected.splitlines()[0])
    header.update(profile="Identity", frames=120)
    images = []
    for k in range(120):
        pixels = [0] * 1089
        if k not in (80, 81):
            dx, dy = 1 if k % 3 else -1, 33 if k % 5 else -33
            x, y = k % 7, k % 8
            for i, v in [
                (0, (10 - x) * (10 - y)),
                (dx, x * (10 - y)),
                (dy, (10 - x) * y),
                (dx + dy, x * y),
            ]:
                pixels[544 + i] = v * 100
        images.append(pixels)
    frames = "".join(f"{k} " + " ".join(map(str, a)) + "\n" for k, a in enumerate(images))
    raw = sp.check_output([reference, "--simulation"], input=frames, text=True, timeout=10)
    rows = [header]
    pulses = 0
    for k, (pixels, line) in enumerate(zip(images, raw.splitlines(), strict=True)):
        index, ok, x, y, ra, dec, _ = line.split()
        assert int(index) == k and bool(int(ok)) == (k not in (80, 81))
        centroid = [16 + float(x), 16 + float(y)] if int(ok) else None
        pair = [int(ra), int(dec)]
        assert abs(pair[0]) < 300 and abs(pair[1]) < 250
        ready = t = k * 2000 + 1100 + k % 17
        ends = []
        for ms in pair:
            if ms:
                t += abs(ms) + 50
                pulses += 1
            ends.append(t if ms else None)
        rows.append(
            dict(
                frame=k + 1,
                ready_ms=ready,
                centroid=centroid,
                requested_ms=pair,
                pulse_ms=pair,
                complete_ms=ends,
                pixels=pixels,
            )
        )
    rows.append({"end": 120})
    return "".join(json.dumps(row) + "\n" for row in rows).encode(), pulses


def verify(command, data, frames=6, lost=1, pulses=8):
    result = sp.run(command, input=data, capture_output=True, timeout=5, check=True)
    summary = json.loads(result.stdout)
    elapsed = summary.pop("max_decision_ns")
    assert summary == dict(status="match", frames=frames, lost=lost, pulses=pulses)
    print("Isolated match", frames, "frames", pulses, "pulses, max decision time", elapsed, "ns")


with tempfile.TemporaryDirectory() as tmp:
    launcher = Path(tmp) / "isolate"
    sp.run(
        ["cc", "-Wall", "-Werror", HERE / "isolate.c", "-lseccomp", "-o", launcher],
        check=True,
        timeout=30,
    )
    sp.run(
        [
            "cargo",
            "build",
            "--locked",
            "-p",
            "guider-shadow",
            "--release",
            "--target",
            TARGET,
            "--config",
            f'target.{TARGET}.linker="rust-lld"',
        ],
        cwd=ROOT,
        check=True,
        timeout=180,
    )
    command = [launcher, ROOT / "target" / TARGET / "release/guider-shadow"]
    expected = (HERE / "session.ndjson").read_bytes()
    verify(command, expected)
    stream, pulses = sequence(tmp, expected)
    verify(command, stream, 120, 2, pulses)
    with sp.Popen(command, stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE) as stalled:
        stalled.stdin.write(expected[:500])
        stalled.stdin.flush()
        capture = sp.check_output(
            ["python3", HERE / "capture.py"], cwd=ROOT, text=True, timeout=110
        )
        print(capture.splitlines()[0])
        assert stalled.poll() is None
        stalled.kill()
        stalled.wait(timeout=5)
    data = Path(capture.splitlines()[-1]).read_bytes()
    assert data == expected
    verify(command, data)
    broken = sp.run(command, input=data[500:], capture_output=True, timeout=5)
    assert broken.returncode == 1 and json.loads(broken.stdout)["status"] == "incomplete"
    print(
        "Denied socket and file open, rejected partial reconnect, recovered from a complete capture"
    )
