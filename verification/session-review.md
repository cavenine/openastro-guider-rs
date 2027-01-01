# SESSION-001, SESSION-002 and PEC-005 independent review

2026-12-31 · [Fork c6a483dc](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src) · Rust `8ee135d`, `1c37c2a` and the session changes.

**SESSION-001 passes for signed pulse durations and timed settling.** I reproduced [five detections and one blank](fixtures/session/oracle.md) and ran the [core tests](../crates/guider-core/tests/guidance.rs). Positive RA and Dec give West and South. At 6000 ms, (2, −2) px divided by (0.004, 0.005) px/ms requests (500, −400) ms. The limits leave (300, −250) ms. Changing the first of those outputs to 301 in memory failed the comparator at row 4, `ra_limited`. Require exact integers and decisions. Allow 10⁻¹² px for centroid and transform rounding.

**PEC-005 passes for the [gap guard](session-pulses.md#pec-005--investigate-before-integration).** With 40 samples 2 s apart starting at zero, the previous midpoint is 77 s. The fork resets strictly above 5400 s of gear time since then. The [regression](../crates/guider-algorithms/src/predictive_pec/tests.rs) verifies both paths at 5477 and 5478 s and shifts of +2 and −1 s. I separately used default settings with both period thresholds set to 0.1, 0.5 px at SNR 20 and a pending +2 px dither at 1 px/s. An explicit reset at 80 s and automatic reset at 5476 s each matched a fresh model carrying the learned settings. The next 25 two-second outputs and periods matched exactly, both for measurements alone and for dark prediction every third call starting at the first. This does not validate a forecast horizon, grid, fit subset or physical dither sign. Keep PEC out of session control.

## Session probes

I used the [ordered controller](session-spec.md) and [pulse](session-pulses.md) expectations. Additional probes used `Config::reference()`, one 2500-count pixel in a 33 × 33 black frame, a command at 0 ms and the first star at (16,16) px at 1000 ms.

- With zero hold and (16,18) at 2000 ms, the initial implementation continued settling. The fork's `GuideDistanceTracker` gives 0 + 0.3 × 2 = 0.6 px. Recheck yielded successful completion (1 frame, 0 drops), S250 in Auto and North-only modes, and no pulse with Dec off. With Dec off an injected (2,1) px dither now reports (2,0).
- During recalibration with corrections paused before the first frame, the first version sent W750. The recheck issued another exposure. Stop now cancels it and reports calibration failure and one unsuccessful completion with zero frames. Full pause after stop still allows the terminal reply to close the loop.
- At 2000 and 3200 ms with the star at (16,17), North-only and the default hold, the second S200 was initially suppressed. Both commands now issue. The first North correction or settle completion ends the temporary allowance. With corrections paused, good frames at 2000 and 4000 ms now settle successfully without pulses.
- During the default walk with W750 completed at 1750 ms, a first blank at 4000 ms used to end calibration. It now emits StarLost and requests another frame. Transient capture retries no longer advance the walk's image number. The first workspace run failed the synthetic walk at frame 16 with StarLost. The revised test keeps return motion within the selected search radius.

**SESSION-002 passes after correction for these synthetic sequences.** All 18 [session tests](../crates/guider-session/tests/session.rs) passed against session source SHA-256 prefix `2e1f9a6aaa603279`. For the (17,17) px frame at 2000 ms the 250 ms West request must complete successfully before South 200 ms can issue. Stop at 2050 ms suppresses South and the terminal reply finishes the step before guiding stops. This requires one terminal reply per operation.

The scope is one selected primary star, accepted frames, timed settling, serial moves and injected results. The pre-guiding missing-star deadline based on the settle timeout and the 5000 ms history reset are local replay policies. RA-only calibration is refused. Frame-count settling, limit flags and alerts, disabled guide output, automatic selection, AO, fast recentering, transport timing, hardware motion and recorded-session parity remain outside this approval.

## Reproduction

Run in Bash from the Rust root with the pinned fork extracted in `target/cpp4`. The combined C++ suite passed 146 tests. The final workspace check passed with the expected historical GA-001 timeout. Coverage gates are separate.

```bash
export GUIDER_CPP="$PWD/target/fork.git"
python3 verification/fixtures/session/check.py
cargo test --locked -p guider-core --test guidance
cargo test --locked -p guider-session --test session
cargo test --locked -p guider-algorithms reset_after_gap_uses_gear_time_since_previous_midpoint
python3 scripts/check.py
cd target/cpp4
out=$(mktemp -d)
g++ -std=c++20 -Itests/include -Isrc -include tests/include/phd.h \
  tests/guiding/test_{guide_distance_tracker,guide_move_plan,settle_frame,settle_tracker}.cpp \
  src/{guide_distance_tracker,guide_move_plan,settle_frame,settle_tracker,monotonic_timers}.cpp \
  -lgtest_main -lgtest -pthread -o "$out/check" && timeout 20 "$out/check" --gtest_brief=1
```
