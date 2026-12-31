# Phase 2 · Guide algorithm evidence

Local checks on December 31, 2026 use [OpenAstro Guider at 407a47ba](https://github.com/open-astro/openastro-guider/tree/407a47ba30c7355bc850844abafdf7c4e12e79d1). These are isolated single-axis calculations with validated settings, finite inputs, signed pixels and caller-supplied seconds. The only new production dependencies are pure Rust matrix and FFT libraries. See [notices](../THIRD_PARTY_NOTICES.md).

## Reproduce

```sh
python3 scripts/check.py
python3 scripts/check_negative.py
python3 scripts/phase2_reference.py
cargo test --locked -p guider-algorithms
cargo test --locked --release --test long_pec -- --ignored --nocapture
python3 scripts/coverage.py
python3 scripts/coverage.py --branches
cargo mutants --file 'crates/guider-algorithms/src/**/*.rs' -F 'replace (.*reset|.*settled|.*set_factor|.*dither) with \(\)|> with >= in PredictivePec::step' -o target/phase2-mutations
```

Routine checks use committed CSVs and the earlier C++ pilots. The [optional rebuild](../scripts/phase2_reference.py) reads the full Git pin from the source manifest. It needs a sibling checkout or GUIDER_CPP, Eigen under /usr/include/eigen3 and Clang (tested with 21.1.8 on Linux). It reads source objects without changing the checkout. The [driver](reference/phase2.cpp) substitutes a manual clock, isolates the Identity and ZFilter result methods and omits debug output. It compiles C++17 with contraction disabled. All three CSVs reproduced byte for byte. Inspect reports if another toolchain changes the last digits. Never overwrite expectations automatically.

## Preserve

| Case | Inputs and comparison | Evidence |
|---|---|---|
| HYS-001 | All ten corrections plus changes to minimum, blend and aggression | [Original review](fixtures/hysteresis/review.md) and [settings check](fixtures/filters/implementation-review.md) |
| RS-001 | 92 decisions on eight sequences including direction changes and resets | [Implementation review](fixtures/resist-switch/implementation-review.md) |
| FILTER-001 | Identity, Lowpass, Lowpass2 and ZFilter. Five identity rows, 64 rows for each lowpass, five 64-step ZFilter sequences. | [Independent calculations](fixtures/filters/spec-review.md) and [comparison](fixtures/filters/implementation-review.md) |
| PEC-001 | 141 consecutive frames at 5 s intervals. Compare corrections within 10⁻⁸ px and period within 10⁻⁷ s. Includes low SNR, dark prediction, signed dithers, settling, timeout and reset. | [Independent calculations](fixtures/predictive-pec/spec-review.md) and [comparison](fixtures/predictive-pec/implementation-review.md) |

[Filter CSV](fixtures/filters/observed.csv) fields are controller, setting, minimum, input, correction and retained count (zero where unused). Settings mean slope weight, aggression percent or exposure factor. Exact lowpass outputs and suppressed zeros are required. Nonzero ZFilter values allow 10⁻¹² px for different polynomial evaluation orders. Identity includes a separate bitwise test.

[Prediction CSV](fixtures/predictive-pec/observed.csv) fields are time, residual, SNR, dark flag, correction and learned period. At zero-based indices 92 and 108 shift by +4 and −4 px at 2 px/s. Report success at 94 and failure at 109. Reset at 135. The [integration tests](../crates/guider-algorithms/tests/predictive_pec.rs) also verify settings changes against a second trained controller. The [kernel tests](../crates/guider-algorithms/src/predictive_pec/tests.rs) cover affine drift, projection with a short-period disturbance, spectral interpolation and an irregular 8192-interval series.

## Correct

**PEC-002 · Rollover.** Inject a unit sine at 1, 2 and 3 s cadence for nine hours. Switch from 320 s to 256 s at 11520 s, a shared zero crossing. No random noise. The [historical CSV](fixtures/rollover/observed.csv) records cadence, occupied slots including pending control and final period at learning rate one. C++ kept the first 2048 grid cells, then reconstructed missing history from the origin when the raw buffer wrapped. Rust processes samples once and retains the newest 2048 completed cells. The [review](fixtures/predictive-pec/implementation-review.md) compares unsmoothed estimates before and after rollover. The 1 s tolerance distinguishes both periods and follows the historical interpolation test.

The separate [feedback replay](../crates/guider-algorithms/tests/long_pec.rs) uses the public controller, default 1% learning, SNR 100, midpoint sampling and instantaneous, exact motion. Each residual subtracts all previously emitted corrections. Require both period checkpoints within 1 s and last-hour residual RMS below the unguided unit sine RMS of approximately 0.707 px. This opt-in optimized test ran locally after the isolated review.

| Exposure and cadence | Learned at 9600 s | Learned at 32400 s | Final hour RMS |
|---|---:|---:|---:|
| 1 s | 320.006 s | 256.001 s | 0.120 px |
| 2 s | 320.006 s | 256.000 s | 0.131 px |
| 3 s | 320.006 s | 256.000 s | 0.126 px |

**PEC-003 · Backward gear time.** Ignore points older than the most recent accepted gear timestamp. Comparing to the last integration boundary admitted a reversed point and generated 1 px instead of 0 px. The [regression and independent reproduction](fixtures/predictive-pec/implementation-review.md) cover a reversal across a partial cell.

**PEC-004 · Stale prediction.** After forty 0.5 px residuals at two-second intervals, a 10240 s interruption produced a 652.50765 px prediction on the next measured call. A full grid span leaves no current history. Reset before prediction at or beyond that span. The regression requires the fresh proportional correction of 0.3 px, or zero on a dark call. This supersedes the first implementation review's long-gap observation.

## Investigate before field use

- Shorter interruptions can still extrapolate far beyond the measured signal. Phase 6 must reset after interrupted tracking before resuming control and test cancellation, pulse limits and recovery. The grid span describes storage capacity. Determine operational timeouts separately.
- Preserve the historical 1.9 px cell result for the [linear example](fixtures/predictive-pec/spec-review.md). Its physical average is 2.5 px. Investigate the effect of changing quadrature separately.
- Get specialist review of control-5 and control-6 with signed calibrated pulses and measured capture and actuation times. The simulated results establish neither physical phase nor a universal forecast horizon. Real recordings, noisy feedback, hardware and general stability remain unverified.

## Verification controls

[Independent exit review](phase2-review.md) confirmed the bounded scenarios. 36 ordinary workspace tests passed, including 30 guide algorithm tests. One worker runs under its parent test and the optimized replay runs separately. All five deliberate fixture changes failed at the expected step and passed after restoration, including FILTER-001 row 11 and PEC-001 step 91. The coverage gates initially caught missed prediction paths. After adding cold-grid, threshold and spectral tests they report 644/644 workspace lines and 116/116 measured branch outcomes. All 11 targeted mutations above were caught. Exhaustive mutation coverage remains unmeasured.
