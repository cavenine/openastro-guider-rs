"""Capture the isolated fork star finder. Compare only, never replace reviewed data."""
import json
import math
import os
from pathlib import Path
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CASES = ROOT / "verification/fixtures/stars"
PIN = "c6a483dcfeceb6f2a3ebb637c4a261530a821b4e"


def source(path):
    repo = os.getenv("GUIDER_CPP", ROOT.parent / "openastro-guider")
    return subprocess.check_output(["git", "-C", repo, "show", f"{PIN}:{path}"], timeout=30)


def images():
    def case(name, data, width=33, x=16, y=16, radius=4, peak=0, low=0, high=99,
             limit=65535, bits=16, pedestal=0, raw=None):
        args = [width, len(data)//width, x, y, radius, peak, low, high, limit,
                bits, pedestal, int(raw is not None)]
        return name, dict(args=args, data=data, raw=raw or [])

    blank = [0] * 1089
    yield case("blank", blank)
    yield case("flat", [20]*1089)
    pair = blank.copy()
    pair[544:546] = [60, 40]
    raw = pair.copy()
    raw[545] = 65535
    yield case("pair", pair)
    yield case("dark", pair, raw=raw)
    yield case("peak", pair, raw=raw, peak=1, low=1)
    yield case("low-hfd", pair, low=1)
    yield case("high-hfd", pair, high=0.6)
    yield case("invalid", pair, x=-10)
    yield case("tiny", [500]*25, width=5, x=2, y=2)
    for v in [9, 15, 500]:
        single = blank.copy()
        single[544] = v
        yield case(f"single-{v}", single)
    clipped = blank.copy()
    for i in range(1089):
        d = (i//33-16)**2 + (i%33-16)**2
        if d <= 2:
            clipped[i] = 10
        elif 49 < d <= 144 and i < 544:
            clipped[i] = 4
    yield case("clipped", clipped)
    for bits, top in [(8,255),(16,60000)]:
        plateau = blank.copy()
        plateau[543:546] = [top-1, top, top-1]
        yield case(f"plateau-{bits}", plateau, bits=bits, limit=0)
    for name, x, y in [("palomar",12,12),("field",12,12)]:
        rows = json.loads((CASES.parent / "image" / (name+".json")).read_text())
        yield case(name, sum(rows, []), len(rows[0]), x, y, radius=6)
    fits = source("simimage.fit")
    crop = [p+32768 for row in range(56,97)
            for p in struct.unpack_from(">41h", fits, 2880+2*(800*row+452))]
    yield case("simimage", crop, 41, 20, 20, radius=15, limit=0)


def build(tmp, read=source):
    for filename in ["star_find_core.cpp", "star_find_core.h"]:
        (tmp / filename).write_bytes(read("src/"+filename))
    binary = tmp / "star"
    subprocess.run([os.getenv("CXX", "c++"), "-std=c++17", "-ffp-contract=off", "-O2", "-I", tmp,
                    ROOT / "verification/reference/stars.cpp", tmp / "star_find_core.cpp",
                    "-o", binary], check=True, timeout=60)
    return binary


def capture(tmp):
    binary = build(tmp)
    cases = {}
    for name, obj in images():
        values = obj["args"] + obj["data"] + obj["raw"]
        line = subprocess.check_output([binary], text=True, timeout=5, input=" ".join(map(str, values)))
        status, *numbers = line.split()
        obj["observed"] = [status] + [float(x) if math.isfinite(float(x)) else x for x in numbers]
        cases[name] = obj
    return cases


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        cases = capture(Path(folder))
    report = ROOT / "verification/reports/stars.json"
    report.parent.mkdir(parents=True, exist_ok=True)
    report.write_text(json.dumps(cases) + "\n")
    saved = CASES / "observed.json"
    if not saved.exists() or json.loads(saved.read_text()) != cases:
        raise SystemExit(f"Review {report} against {saved}")
    print(f"Matched {len(cases)} pinned star cases")
