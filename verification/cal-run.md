# Phase 5 calibration measurements

December 31, 2026 · Independent specification review · [C++ pin](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e) · [Fork inventory](fork-review.md)

**Verdict.** Preserve the following synthetic cases. The inputs fix the mechanical motion and drift independently of the estimator. The thresholds below are compatibility choices. These cases establish neither the accuracy of a real mount's drift model nor Rust coverage. No hardware, wall clock, or random input is needed for the probes.

## CAL-002 · Fit RA over both legs (#349)

Use `src/calibration_fit.cpp` with 13 positions, indexed 0 through 12. The first eight moves are West at 500 ms each. Four East moves of 1000 ms return the signed command to zero. Time in ms is `t = 1500i + 50i²`. For slack B in ms the axis consumes the first B ms after reversal without moving.

| Samples | Signed command in ms | Axis displacement A in equivalent pulse ms |
|---|---|---|
| i = 0…8 | 500i | 500i |
| i = 8+j, j = 1…4 | 4000 − 1000j | 4000 − max(0, 1000j − B) |

For an axis initially engaged East, subtract `min(500i, B)` from A throughout. Supply the signed command, time and camera position in pixels to the fit. Generate positions as

```text
(x,y) = (100,80) + (0.004,−0.003) A + (0.0001,−0.00005) t
```

West-only displacement includes drift. With B = 800 and initial West engagement the turnaround is at 15200 ms and (117.52,67.24) px. Reversing the pulse changes its contribution's sign while time continues forward. The fit must recover the two coefficient vectors in px/ms, hence rate 0.005 px/ms and West motion angle atan2(−3,4) radians. The run stores the opposite vector's angle atan2(3,−4) because its RA convention points East. For **both** initial engagements expect B = 0, 800 and 2000 recovered and B = 2400 refused. Half the return pulse budget is allowed. These values land exactly on the 80 ms coarse grid. Allow 1e−12 px/ms absolute for coefficient rounding at this coordinate scale, with exact grid durations and decisions. For an off-grid value the fine grid spacing here is 3.2 ms. Do not apply the exact grid test to an arbitrary fit.

Also refuse an empty series, a series cut after i = 10 (two East observations), or a stopped clock. Replacing drift with (0.001,0) moves the star 15.2 px against a 20 px nominal West displacement, over the half-distance limit. A refused fit retains the provisional West vector and zero fitted drift in the run. This fallback can remain biased. A conclusive fit under varying periodic error would need independent timing and motion measurements.

## CAL-003 · Frame and pulse accounting (#137, #148, #349)

Drive `src/calibration_run.cpp` with a simulated pulse-capable probe, unavailable coordinates and rates, no declination, step 500 ms, target 16 px, Dec off. Use default fast recenter limits. Start at (100,80) px. At frame i = 0…12, time 2000i ms, let the star be (100 + 0.004P,80) with P the signed command above. Check ordered effects, integer times, directions and failure reasons exactly.

- Expect eight West moves and four East moves. Frame 8 logs the end of West and the start of East but contributes one fit sample. Frame 12 reports RA once at 0.004 px/ms and angle π modulo 2π, enters Complete and returns Continue. Frame 13 with unchanged position first reports completion. Subsequent frames cannot publish another new result. Switching Dec to Auto immediately before frame 13 instead fails with DecModeChanged.
- Insert consecutive frames 2000 ms apart after the first request, holding P at zero for each **definite refusal**. Each of refusals 1…9 reissues West 500 ms without logging a step or advancing the sample history. Refusal 10 fails with PulsesFailed and no move. A success resets the count. On a lost reply with actual motion, observe the new position and advance normally. Reissuing would double the movement. Clear before a pending retry must fail as Cleared with no further pulse.
- Skip 10 frame numbers after the first move, advancing elapsed time accordingly but issuing no extra pulses. Continue the leg. Skip 11 instead and return East by the issued 500 ms before restarting West with fresh samples. A second long gap cannot force another repeat of that same leg. North has its own single repeat and must clear backlash again after returning South.
- For a separate Dec Auto run use 1250 ms per frame, drift (0.0001,−0.00005) px/ms from frame zero, the same West response and North response (0.00075,−0.004) px/ms, reversing for opposite pulses. The measured North interval is 10000 ms and 4000 ms of pulses. A raw camera displacement (4,−16.5) px with fitted drift (0.0001,−0.00005) px/ms leaves (3,−16) px. The stored North direction is atan2(−16,3), or −π/2 if constrained orthogonal. Only the perpendicular 16 px contributes to the rate, 0.004 px/ms. Changing the North response to (0.004,0) gives raw displacement (17,−0.5) px and leaves no perpendicular motion and must fail DecDidNotMove. Allow 1e−12 radians modulo 2π or 1e−12 px/ms for rounding of these short vectors.

## CAL-004 · Confirm Dec backlash (#350, PR #377)

This is the separate Guiding Assistant measurement in `src/backlash_measure.cpp` and `BacklashTool::CheckTrial` in `src/backlash_comp.cpp`. It is distinct from clearing the gears before measuring North.

Use 16 equal 1000 ms pulses per leg, no drift, and North-positive Dec in px. North positions are 0,2,…,32. South positions are 32,31,29,…,3,L. The first South pulse travels half a step. Three full steps follow. At South step 4 the star travelled 7 px, equivalent to 3500 ms out of 4000 ms. Expect a provisionally valid 500 ms (1 px) measurement in every row. Exclude the late stall from the rate estimate. With 2 arcsec/px the trial tolerance is 1 px.

| L (px) | Position after South trial (px) | Expected verdict |
|---|---|---|
| 1 | 0 | Confirmed, back at start |
| 2 | 2 | Confirmed, combined lag equals one step |
| 2.5 | 2.5 | TrialMissed, combined lag exceeds one step |

For the last row, the last full command loses 1.5 px and the trial loses 1 px. Their sum exceeds 2 px even though the miss remains inside the reference margin of approximately 2.67 px. Checking only the endpoint would wrongly confirm this result. Check exact outcomes and durations. Independently test an overshoot beyond both tolerance and margin, and equality at tolerance, which must pass. A zero estimate still needs the endpoint check.

## Reproduction and limits

The pin's 148 tests across 19 suites passed, including the simulated closed loop, refused pulses, lost replies, fit and late stalls. A temporary direct call to `FitRaLegs` for the eight engagement/slack combinations and to `Measure` and `TrialMissed` for the three rows above reproduced the stated decisions. A simulated probe and sink confirmed RA angle π and first completion on frame 13. The Dec Auto runs returned North angles −1.38545 and −1.57080 radians (rounded here), and the pure RA motion variant failed DecDidNotMove. The stock suites exercise related scenarios. The custom inputs above are specifications for regression tests. The workspace check `python3 scripts/check.py` also passed, including the expected GA-001 timeout.

From the project root with the local fork mirror, Bash, GNU timeout and GoogleTest installed, reproduce the stock suites in isolation.

```bash
set -eo pipefail
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git --git-dir=target/fork.git archive c6a483dcfeceb6f2a3ebb637c4a261530a821b4e src tests | tar -x -C "$tmp"
cd "$tmp"
g++ -std=c++20 -include tests/include/phd.h -Itests/include -Isrc tests/closed_loop/*.cpp tests/closed_loop/legacy/*.cpp \
  tests/guiding/test_backlash_measure.cpp src/{backlash_measure,alpaca_errors,calibration_fit,calibration_run,calibration_sanity,calibration_transform,json_parser}.cpp \
  -lgtest_main -lgtest -pthread -o "$tmp/suites" && timeout 60 "$tmp/suites" --gtest_brief=1
```
