"""Demonstrate real fixture mismatches and recovery in a disposable workspace."""

import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

from ignored_test import require_one_pass
from oracle import ROOT


def check(work, fixture, test, diagnostic, change):
    path = work / "verification" / fixture
    original = path.read_bytes()
    if path.suffix in (".csv", ".ndjson"):
        changed = original.decode().splitlines()
        change(changed)
        path.write_text("\n".join(changed) + "\n")
    else:
        changed = json.loads(original)
        change(changed)
        path.write_text(json.dumps(changed))
    command = ["cargo", "test", "--locked", "--offline", "--test", *test, "--", "--exact"]
    env = dict(os.environ, GA_001_CHILD="0")
    failure = subprocess.run(
        command, cwd=work, env=env, capture_output=True, text=True, timeout=300
    )
    if failure.returncode == 0 or diagnostic not in failure.stdout:
        raise SystemExit(f"Expected {diagnostic}\n{failure.stdout}\n{failure.stderr}")
    print(f"Detected {diagnostic}", flush=True)
    path.write_bytes(original)
    recovered = subprocess.run(
        command, cwd=work, env=env, text=True, stdout=subprocess.PIPE, timeout=300
    )
    require_one_pass(recovered, fixture)
    print(f"Recovered {fixture}", flush=True)


def change_hysteresis(data):
    data["HYS-001"]["corrections_px"][6] = 0.13482


def change_resist_switch(data):
    data["switch-and-veto"][10][4] = False


def corrupt_correction(step):
    def change(rows):
        fields = rows[step - 1].split(",")
        fields[4] = "99"
        rows[step - 1] = ",".join(fields)

    return change


def change_star(data):
    data["pair"]["observed"][1] = 16.5


def change_dark(data):
    data["pedestal"]["corrected"][1] = 31


def change_selection(data):
    data["aspen"]["0/100"][0] = 1


def change_gap(data):
    data[3]["dec_px"] = 0.25


def change_axis(rows):
    rows[1] = rows[1].replace(",4,-3,", ",4,3,")


def change_dispatch(rows):
    rows[3] = rows[3].replace("W100@3", "W101@3")


def change_pixel(data):
    data[2] = 31


def change_state(data):
    data[0][1]["result"] = "Guiding"


def change_pulse(rows):
    rows[35] = "7,35,-12,-2"


def change_shadow(rows):
    sample = json.loads(rows[4])
    sample["requested_ms"][0] = 300
    rows[4] = json.dumps(sample)


def change_trial(rows):
    fields = rows[8].split(",")
    fields[7] = "-421"
    rows[8] = ",".join(fields)


def change_desi(rows):
    rows[0][1][1] += 1


CASES = (
    (
        "reference/observed.json",
        ["hysteresis", "reproduces_reviewed_cpp_trace"],
        "HYS-001 step 7: expected 0.13482 px",
        change_hysteresis,
    ),
    (
        "fixtures/assistant-gap/expected.json",
        ["assistant", "reviewed_signals"],
        "GA-001 dec_px: expected 0.25",
        change_gap,
    ),
    (
        "fixtures/resist-switch/observed.json",
        ["resist_switch", "reproduces_resist_switch_trace"],
        "RS-001 switch-and-veto step 11",
        change_resist_switch,
    ),
    (
        "fixtures/filters/observed.csv",
        ["filters", "pinned_outputs"],
        "row 11 expected 99",
        corrupt_correction(11),
    ),
    (
        "fixtures/predictive-pec/observed.csv",
        ["predictive_pec", "pinned_predictions"],
        "PEC step 91 expected 99",
        corrupt_correction(91),
    ),
    (
        "fixtures/image/observed.json",
        ["corpus", "dark_correction"],
        "pedestal corrected pixel (1,0) expected 31 got 30",
        change_dark,
    ),
    (
        "fixtures/image/selection.json",
        ["corpus", "ordered_defect_maps"],
        "aspen at 0/100",
        change_selection,
    ),
    (
        "fixtures/stars/observed.json",
        ["stars", "fork_measurements"],
        "STAR-001 pair x expected 16.5 got 16.4",
        change_star,
    ),
    (
        "fixtures/calibration/axes.csv",
        ["axes", "reviewed_axes"],
        "CAL-001 row 1 expected 3 got -",
        change_axis,
    ),
    (
        "fixtures/session/timeline.csv",
        ["timeline", "recorded_timeline"],
        "SESSION-003 at 2000 expected tracking:0 plan:100:120:100:120 W101@3 got tracking:0 plan:100:120:100:120 W100@3",
        change_dispatch,
    ),
    (
        "fixtures/alpaca/rows.json",
        ["device", "sensor_coordinates"],
        "ALPACA-001 row mismatch",
        change_pixel,
    ),
    ("fixtures/rpc/idle.json", ["rpc", "idle_contract"], "RPC-001 exchange 1", change_state),
    (
        "fixtures/simulation/pulses.csv",
        ["feedback", "closed_loop"],
        "SIM-002 seed 7 cycle 35 expected 7,35,-12,-2 got 7,35,12,-2",
        change_pulse,
    ),
    (
        "fixtures/shadow/session.ndjson",
        ["observer", "recorded_session"],
        '"field":"requested_ms","frame":4',
        change_shadow,
    ),
    (
        "fixtures/shadow/daemon/moves.csv",
        ["daemon", "daemon_decisions"],
        "SHADOW-007 frame 9 request",
        change_trial,
    ),
    (
        "fixtures/desi/fork.json",
        ["desi", "guide_star_sequence"],
        'DESI-001 "GUIDE0_0/1" x expected',
        change_desi,
    ),
)


def main():
    if not shutil.which("cargo"):
        os.environ["PATH"] += os.pathsep + str(Path.home() / ".cargo/bin")
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        for file in ["Cargo.toml", "Cargo.lock"]:
            shutil.copyfile(ROOT / file, work / file)
        for folder in ["crates", "verification/reference", "verification/fixtures"]:
            shutil.copytree(ROOT / folder, work / folder)
        for case in CASES:
            check(work, *case)


if __name__ == "__main__":
    main()
