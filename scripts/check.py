"""Run the shared CI suite or select additional local reference checks."""
import argparse
from dataclasses import dataclass
import os
from pathlib import Path
import subprocess
import sys

from oracle import ROOT, require_assertions

PY = sys.executable


@dataclass(frozen=True)
class Oracle:
    cmd: tuple[str, ...]
    needs: str
    setup: tuple[tuple[str, ...], ...] = ()
    manual: bool = False


DAEMON = (("cargo", "build", "--locked", "-p", "guider-daemon"),)
ROUTINE = (
    Oracle((PY, "scripts/test_verification.py"), "verification runner"),
    Oracle((PY, "verification/fixtures/shadow/daemon/test_ack.py"), "observer acknowledgements"),
    Oracle(("cargo", "fmt", "--all", "--", "--check"), "rustfmt"),
    Oracle(("cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"), "Clippy"),
    Oracle(("cargo", "test", "--workspace", "--locked"), "workspace tests"),
    Oracle((PY, "scripts/baseline.py"), "historical pilots, C++17"),
    Oracle((PY, "verification/fixtures/image/selection.py"), "ordered defect maps"),
    Oracle((PY, "verification/fixtures/shadow/capture.py", "--boundary"), "observer boundary"),
    Oracle((PY, "scripts/check_negative.py"), "deliberate mismatches and recovery"),
)

ORACLES = {
    "phase2": Oracle((PY, "scripts/phase2_reference.py"), "historical fork, clang++ or CXX, Eigen3"),
    "image": Oracle((PY, "scripts/image_reference.py"), "historical fork"),
    "star": Oracle((PY, "scripts/star_reference.py"), "current pinned fork"),
    "calibration": Oracle((PY, "scripts/calibration_reference.py"), "current pinned fork"),
    "phd2": Oracle((PY, "scripts/phd_star_reference.py"), "PHD2 sources or --fetch"),
    "session": Oracle((PY, "verification/fixtures/session/check.py"), "current pinned fork"),
    "rc51": Oracle((PY, "scripts/rc51.py"), "current pinned fork, historical log"),
    "simulation": Oracle((PY, "verification/fixtures/simulation/check.py"), "current pinned fork, release build"),
    "http": Oracle((PY, "verification/fixtures/http/check.py"), "pkg-config, CFITSIO, libjpeg, cc", DAEMON),
    "insight": Oracle((PY, "verification/fixtures/insight/check.py"), "Guide Insight, wx-config", DAEMON),
    "migration": Oracle((PY, "verification/fixtures/migration/check.py"), "NumPy, Astropy"),
    "shadow": Oracle((PY, "verification/fixtures/shadow/check.py"), "fork, x86_64 Linux musl, cc, libseccomp"),
    "desi": Oracle((PY, "scripts/desi.py"), "NumPy, Astropy, DESI and C++ sources or --fetch"),
    "long-pec": Oracle((PY, "scripts/ignored_test.py", "guider-algorithms", "long_pec",
                        "changing_worm_period_with_feedback", "--release"),
                       "three long simulated PEC sequences", manual=True),
    "samples": Oracle((PY, "scripts/image_samples.py"), "Zenodo CCD archives or --fetch", manual=True),
    "bridge": Oracle((PY, "verification/fixtures/bridge/run.py"), "clean pinned Bridge checkout and isolated fake server", manual=True),
    "package": Oracle((PY, "verification/fixtures/package/check.py"), "temporary services, see package/README.md",
                      setup=(("bash", "scripts/package_trial.sh"),), manual=True),
}


def arguments(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    select = parser.add_mutually_exclusive_group()
    select.add_argument("--list", action="store_true", help="show checks and prerequisites")
    select.add_argument("--only", nargs="+", choices=ORACLES, help="run selected extra checks only")
    select.add_argument("--oracles", action="store_true", help="run routine and non-manual checks")
    parser.add_argument("--fetch", action="store_true", help="allow Cargo and checksum-verified downloads")
    return parser.parse_args(argv)


def selected(args):
    if args.only:
        yield from (ORACLES[name] for name in args.only)
        return
    yield from ROUTINE
    if args.oracles:
        yield from (step for step in ORACLES.values() if not step.manual)


def commands(args):
    prepared = set()
    for step in selected(args):
        for setup in step.setup:
            if setup not in prepared:
                yield list(setup)
                prepared.add(setup)
        yield list(step.cmd)


def describe(name, step):
    group = "manual" if step.manual else "optional" if name else "routine"
    print(f"{group:12} {name:12} {' '.join(step.cmd)} ({step.needs})")
    for setup in step.setup:
        print(" " * 26 + "requires " + " ".join(setup))


def main():
    args = arguments(sys.argv[1:])
    if args.list:
        for step in ROUTINE:
            describe("", step)
        for name, step in ORACLES.items():
            describe(name, step)
        return
    require_assertions()
    env = dict(os.environ, GUIDER_FETCH=str(int(args.fetch)), GIT_NO_LAZY_FETCH="1")
    env["PYTHONPATH"] = os.pathsep.join(filter(None, (str(ROOT / "scripts"), env.get("PYTHONPATH"))))
    if not args.fetch:
        env["CARGO_NET_OFFLINE"] = "true"
    env["PATH"] += os.pathsep + str(Path.home() / ".cargo/bin")
    for cmd in commands(args):
        print("+", *cmd, flush=True)
        try:
            result = subprocess.run(cmd, cwd=ROOT, env=env)
        except FileNotFoundError:
            raise SystemExit(f"Missing {cmd[0]}. See README.md for prerequisites.")
        if result.returncode:
            raise SystemExit(result.returncode)
    print("Selected checks passed.")


if __name__ == "__main__":
    main()
