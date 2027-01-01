# Phase 5 independent review

**Pass after correction · 2026-12-31.** Together with the [CAL-001 through CAL-003 review](cal-run-review.md), the approved synthetic cases support the [bounded calibration exit](../docs/design.md). I compared the Rust backlash and adjustment sources (SHA-256 prefixes `c382992bf4e35114` and `885a31d6a454ee30`) against [c6a483dc](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src). The linked specifications give ordered inputs. No clock, seed or equipment applies to these Rust probes.

- [CAL-004](cal-run.md#cal-004--confirm-dec-backlash-350-pr-377) measures 7 px in four South steps at 2 px/s, leaving 500 ms provisional backlash. For the last two commands, 1 + 1 px lost equals the allowed step. Losing 1.5 + 1 px exceeds it despite staying inside the endpoint margin. The [trial tests](../crates/guider-calibration/tests/backlash.rs) distinguish both cases and accept exactly 1 px endpoint error at 2 arcsec/px. A temporary expectation of success at (2.5, 2.5) px failed with actual false. Compare decisions and ms exactly, margins within 1e−12 px for rounding in the variance and square root.
- [CAL-005](cal-adjust.md) preserves both axes through sky sync at fixed mechanical position. The short 359° to 1° turn changes the mirrored angles by −2° and the unmirrored angles by +2°. Flipping RA and Dec parity together preserves the turn sign. The effective RA rate halves at 60° from the equator and returns to the saved rate for unknown declination. The [adjustment tests](../crates/guider-calibration/tests/adjust.rs) use exact decisions and 1e−12 absolute rounding allowances in radians and px/ms. Bin 2 to 3 at fixed pitch invalidates before flipping. Missing saved data on a stale pair prevents abort and restore.
- The initial CAL-005 API lacked the pin's client clear refusal during calibration. I rechecked the added `Activity::can_clear` against `ClearCalibrationRefusal`. It refuses during calibration and allows idle clear. New tests also reject sky-only reuse and mechanical readings after absent or failed anchors. This deliberately avoids inferring rotation from a logical position or establishing a new anchor on reuse. A transient failed read retains the old anchor.

## Reproduction and scope

Run from the project root in Bash with the pinned fork extracted at target/cpp4.

```bash
cargo test --locked -p guider-calibration --test backlash --test adjust
python3 scripts/check.py
cd target/cpp4
out=$(mktemp -d)
g++ -std=c++17 -O2 -ffp-contract=off -Isrc \
  src/{alpaca_errors,rotator_angle,calibration_adjust,calibration_transform,restore_calibration,backlash_measure}.cpp \
  tests/calibration/test_{calibration_adjust,dec_compensation,rotator_angle,restore_calibration}.cpp \
  tests/guiding/test_backlash_measure.cpp -lgtest_main -lgtest -pthread -o "$out/cases" &&
  timeout 10 "$out/cases" --gtest_brief=1
```

All 12 focused Rust tests and 88 C++ tests passed separately. The workspace check passed including the known GA-001 timeout. The suites differ in scope. Full seeded parity, legacy manual direction overrides for reversed profiles, session effects, hardware motion, high-declination accuracy and physical drift remain outside this verdict. Coverage gates are separate.
