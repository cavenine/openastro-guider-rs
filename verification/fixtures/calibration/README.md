# Phase 5 · Calibration evidence

The [fork revision](../../fork-review.md) is c6a483dcfeceb6f2a3ebb637c4a261530a821b4e. Run `cargo test --locked -p guider-calibration` from the workspace. No hardware or UI is involved.

| Case | Scope | Evidence |
|---|---|---|
| CAL-001 | Preserve the #348 square transform, signed directions and unbounded demand before session policy. | [Independent axes](../../cal-transform.md) · [Reviewed inputs](axes.csv) · [Tests](../../../crates/guider-calibration/tests/axes.rs) |
| CAL-002 | Fit drift and mechanical slack across both RA legs (#349). | [Synthetic inputs](../../cal-run.md) · [Tests](../../../crates/guider-calibration/tests/fit.rs) |
| CAL-003 | Compare each pulse, final measurement and failure class. | [C++ traces](runs.txt) · [Rust replay](../../../crates/guider-calibration/tests/run.rs) · [Review](../../cal-run-review.md) |
| CAL-004 | Check the Dec backlash trial independently of North calibration (#350, #377). | [Inputs and thresholds](../../cal-run.md) · [Tests](../../../crates/guider-calibration/tests/backlash.rs) |
| CAL-005 | Adjust and restore saved axes (#346, #357, #252, #255). | [Independent decisions](../../cal-adjust.md) · [Tests](../../../crates/guider-calibration/tests/adjust.rs) |

## Reference replay

Set GUIDER_CPP to a local Git repository containing the pin, including a bare mirror. Run `python3 scripts/calibration_reference.py` with a C++17 compiler. The [driver](../../reference/calibration.cpp) compiles only isolated kernels in a temporary directory. Review numerical differences across compiler and math library versions before changing captures. The Rust replay compares directions and durations exactly and angles and rates within 1e−12 radians or px/ms. This permits roundoff in these small examples. The deliberate CAL-001 mutation in [the negative controls](../../../scripts/check_negative.py) swaps the first Dec sign and requires failure and recovery.

The two simulators use 500 ms steps, a 16 px target and one frame per 2000 ms. Start at (100,80) px. For net West and North commands W and N in ms, set X to 100 − 0.004 W + 0.0005 N + d and Y to 80 + 0.004 N − d. Drift d grows by 0.1 px per frame. Case 0 disables drift, case 1 reverses the Y response, case 2 uses slow recentering, case 3 constrains the Dec angle, case 4 stalls North and case 5 holds both coordinates fixed. Each row contains the case number and ordered direction/duration pairs followed by RA angle, Dec angle, RA rate and Dec rate or the fork failure number (1 for RA, 3 for Dec). Four runs completed and both stalls failed as expected.

For CAL-004 the unrounded reference margin depends on the final step. A direct call to the pinned Measure with the reviewed positions yields 2.670583952803329 px for L = 1 and 2.670438443600781 px for L = 2 and 2.5. The regression allows 1e−12 px for rounding and compares trial decisions exactly.

## Compatibility decisions and remaining work

- An angle that changes only because the client reset the sky coordinate must leave both axes unchanged. The adapter supplies the mechanical position where available. Rust declines automatic reuse when it sees only a sky angle or lacks an initial mechanical anchor. The fork can fall back to sky coordinates or adopt a missing anchor. The [sync counterexample](../../cal-adjust.md) shows why a sky change alone is insufficient. A temporary read failure retains the old anchor and sets a warning.
- Scale invalidation takes precedence over a flip. Adjusting for declination changes only the effective rate. Keep saved and effective axes separate. Settings use radians for a run and degrees for pointing and rotation. Profile reversal applies to raw mechanical readings. Legacy manually specified direction and saved profile migration need separate checks.
- The pulse engine consumes measured positions and returns one request or outcome. The session must enforce actuator limits, match replies to requests and implement cancellation, intermediate reports and ordered step events. The tests inject known parity and device state for adjustment. They omit coordinate polling, AO calibration, calibration sanity advisories and real device I/O.
- Keep physical skew, high-declination accuracy, non-linear drift and off-axis rotator direction under investigation. Reproduce them using motion and timing measurements independent of the guide log before changing the model. The six simulated runs establish bounded compatibility.
