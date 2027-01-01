# Independent review of CAL-001 through CAL-003

December 31, 2026 · Codex cal_verify · Rust e198d30 and correction a77682c · [C++ c6a483dc](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src)

**Pass after two corrections** for simulated pulse decisions and final measurements on accepted frames. The [transform cases](cal-transform.md) and [measurement cases](cal-run.md) specify the inputs, units, clock and tolerances. No random seed or equipment was used.

- **CAL-001.** With RA at 90° the positive RA unit vector points down. Dec at 6° selects the rightward normal, so (−3, −4) px requires East 400 ms and North 150 ms. The tie probes switch handedness only outside ±π/2 by 1e−9 rad. The 30° pure RA offset has zero normal component despite measured skew.
- **CAL-002.** Both initial engagements recover 0, 800 and 2000 ms slack. Losing 2400 of the 4000 return ms leaves less than half for measuring motion and the fit refuses it. The tests compare both components of response and drift independently. The reviewed 1e−12 px/ms bound applies to the specified grid examples.
- **CAL-003.** All six [simulated traces](fixtures/calibration/runs.txt) reproduced exactly from the pin. Rust matched each pulse and terminal outcome, with 1e−12 absolute tolerance on radians and px/ms. A temporary extra drive of the 1250 ms cadence in CAL-003 recovered 0.004 px/ms and atan2(−16,3) or −π/2 with square axes. Pure RA motion failed as expected. Nine definite refusals allow retries and the tenth ends the run.

## Rechecked findings

1. At frame 2 of `rejected_and_unknown_replies`, clearing before a refused East retry returned Stopped. The pin reports Cleared. The corrected run returns Failed(Cleared) and sends no pulse.
2. With a non-finite declination, 500 ms step and 0.004 px/ms rate, the initial implementation gave 2000 ms and a 120 px clearing threshold. The pin ignores unavailable declination. The correction restored 500 ms and 1.2 px for NaN and both infinities.

The [oracle](reference/calibration.cpp) records Move effects and terminal results only. Session verification still needs the ordered step logs at frame 8 and RA report at frame 12, distinct from first completion on frame 13. Rust stops after one terminal delivery. This review makes no claim about repeated C++ callbacks, device motion, or coverage percentages.

## Reproduction

Run with Cargo on PATH and the pinned fork mirror available.

```sh
cargo test --locked -p guider-calibration --test axes --test fit --test run
GUIDER_CPP="$PWD/target/fork.git" python3 scripts/calibration_reference.py
python3 scripts/check.py
```

All 18 focused tests passed. An isolated workspace check with the corrections passed, including the known GA-001 timeout. As a negative control, changing the first W500 in a temporary copy of runs.txt to W501 failed at scenario 0 frame 0 with actual W500. The original fixture passed.
