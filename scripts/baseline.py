"""Run the two isolated C++ reference cases without changing the reference checkout."""
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import subprocess as sp
import tempfile
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[1]
V = ROOT / "verification"
REF = V / "reference"
PIN = json.loads((REF / "source.json").read_text())
REV = PIN["revision"]


def snapshot(dest):
    checkout = Path(os.environ.get("GUIDER_CPP", ROOT.parent / "openastro-guider"))
    for name, digest in PIN["sha256"].items():
        if checkout.is_dir() and shutil.which("git"):
            data = sp.check_output(["git", "-C", checkout, "show", f"{REV}:src/{name}"])
        else:
            url = f"https://raw.githubusercontent.com/open-astro/openastro-guider/{REV}/src/{name}"
            with urlopen(url, timeout=20) as response:
                data = response.read()
        if hashlib.sha256(data).hexdigest() != digest:
            raise SystemExit(f"Reference source mismatch: {name}")
        (dest / name).write_bytes(data)


def run(binary, mode, lines, timeout=5):
    return sp.check_output([binary, mode], text=True, timeout=timeout,
                           input="\n".join(lines) + "\n").splitlines()


def measure(binary):
    hys = json.loads((V / "fixtures/hysteresis/case.json").read_text())
    ga = json.loads((V / "fixtures/assistant-gap/case.json").read_text())
    header = f"{hys['aggression']} {hys['hysteresis']} {hys['min_move_px']}"
    steps = hys["steps_px"]
    trace = run(binary, "hysteresis", [header, *map(str, steps)])
    if len(trace) != len(steps) - steps.count("reset"):
        raise SystemExit("Incomplete Hysteresis trace")
    start, end = ga["omit_inclusive_s"]
    header = f"{ga['arcsec_per_px']} {ga['fallback_px']}"
    times = range(ga["last_second"] + 1)
    control = [f"{t} {math.sin(t)}" for t in times]
    gap = [control[t] for t in times if not start <= t <= end]
    watchdog = ga["watchdog_s"]
    result, = run(binary, "assistant", [header, *control], watchdog)
    try:
        returned = run(binary, "assistant", [header, *gap], watchdog)
    except sp.TimeoutExpired:
        outcome = "timeout"
    else:
        raise SystemExit(f"GA-001 historical gap unexpectedly returned {returned}")
    return {hys["id"]: {"corrections_px": list(map(float, trace))},
            ga["id"]: {"control_dec_px": float(result), "gap": outcome}}


def compare(expected, actual):
    trace = "corrections_px"
    want, got = expected["HYS-001"][trace], actual["HYS-001"][trace]
    for step, (x, y) in enumerate(zip(want, got), 1):
        if x != y:
            raise SystemExit(f"HYS-001 step {step}: expected {x} px, actual {y} px")
    if len(want) != len(got):
        raise SystemExit(f"HYS-001: expected {len(want)} corrections, actual {len(got)}")
    for key, value in expected["GA-001"].items():
        result = actual["GA-001"][key]
        if result != value:
            raise SystemExit(f"GA-001 {key}: expected {value}, actual {result}")
    if actual != expected:
        raise SystemExit("Historical result schema changed")


def main():
    cxx = os.environ.get("CXX", "c++")
    flags = ["-std=c++17", "-O2", "-ffp-contract=off"]
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        snapshot(work)
        binary = work / "pilots"
        sp.run([cxx, *flags, "-I", work, "-I", REF, REF / "pilots.cpp",
                *sorted(work.glob("*.cpp")), "-o", binary], check=True)
        actual = measure(binary)
    report = {"revision": REV, "compiler": sp.check_output([cxx, "--version"], text=True).splitlines()[0],
              "flags": flags, "observed": actual}
    output = V / "reports" / "baseline.json"
    output.parent.mkdir(exist_ok=True)
    output.write_text(json.dumps(report, indent=2, allow_nan=False) + "\n")
    print(output.read_text())
    expected = json.loads((REF / "observed.json").read_text())
    compare(expected, actual)
    print("Reference reproduced. GA-001 timeout is a known defect.")


if __name__ == "__main__":
    main()
