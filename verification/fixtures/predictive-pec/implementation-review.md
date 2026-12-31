# Predictive PEC implementation review

Codex pec_check · 2026-12-31 · Phase 2

**Approved locally for the bounded cases below.** Preserve the 141-step trace and the historical integration and timing conventions it exercises. Accept the corrected rolling history for the specified synthetic waves and the backward timestamp regression. Physical timing, dither direction and closed-loop performance remain open.

## Preserve

I rebuilt [the driver](../../reference/phase2.cpp) from Git objects at `407a47ba30c7355bc850844abafdf7c4e12e79d1` using the capture script in a temporary directory. The [controller](observed.csv) and [rollover](../rollover/observed.csv) files reproduced byte for byte. The clock substitution leaves the reference GP, covariance, grid and spectrum calculations intact.

With the driver's explicit settings, five-second exposures and cadence, the first call is at zero. The trace includes low SNR, dark calls before and after training, both dither directions, successful and failed settling and a reset at 675 s. The Rust controller uses the preceding observations for each fit, adds incoming control to the residual, starts measured predictions at the midpoint and continues dark predictions from the prior endpoint. The selection target omits the gear offset. Reset retains the learned period.

I instrumented a temporary copy of [the integration test](../../../crates/guider-algorithms/tests/predictive_pec.rs) to report absolute errors before each assertion. No mismatch occurred. Maximum errors were 3.50 × 10⁻¹⁴ px or less at step 81 and 1.57 × 10⁻¹² s or less at step 132. The 10⁻⁸ px and 10⁻⁷ s limits allow accumulated differences between Eigen and Rust solves, FFTs and transcendental functions while remaining tiny relative to the 0.2 px threshold and 5 s sampling interval.

In separate temporary copies, adding 0.01 to field five or six of row 89 caused the first failure at step 89 in each run. Expected and actual were 0.14889193411139545 and 0.13889193411139722 px, then 198.29303966086033 and 198.28303966086077 s. The unchanged trace passed again.

The [independent specifications](spec-review.md) also constrain startup and projection. At 19 s the equal blend of 0.4625 and 0.5 gives 0.48125 px. Removing the affine basis leaves the contrast (−1, 2, −1), giving 0.7779002861055679 px before adding the 3.75 px drift increment. Both endpoint orders pass. Additional tests check silence on a cold grid, strict learning onset at the first sample past 19 s, disabled learning, the flat peak fallback and both ends of the FFT search interval.

## Correct · control-1

The 1 px sine changes from 320 s to 256 s at 11520 s, a zero crossing for both periods. By 32400 s every one of the latest 2048 completed five-second cells belongs to the second wave. The [grid tests](../../../crates/guider-algorithms/src/predictive_pec/tests.rs) check length and newest center at each sample. The historical driver injects zero controls, SNR 100 and makes one final update with learning rate one to expose its estimate directly.

| Cadence (s) | Historical final (s) | Rust at 9600 s (s) | Rust final (s) |
|---|---:|---:|---:|
| 1 | 1460.068195 | 320.010914 | 256.003450 |
| 2 | 1460.068173 | 320.010921 | 256.003503 |
| 3 | 321.225531 | 320.010934 | 256.003489 |

The known periods land on bins 64 and 80 of the 20480 s padded transform. The 1 s bound from the historical irregular sampling example is narrower than half a bin here and easily distinguishes stale learning. The two-second projection check uses a supplied 256 s period and a 0.01 px bound against the analytic sine difference. It checks local prediction separately from learning. A nine-hour run with the controller's 1% smoothing and feedback remains unmeasured.

**Finding resolved.** With times [0, 8, 6, 10] s and errors [0, 0, 10, 0] px, the integration edge after 8 s is at 5 s. Comparing against that edge admitted the backward 6 s point. I reproduced 1 px instead of 0 px at center 7.5 s with the old comparison in an isolated copy. Tracking the latest accepted timestamp separately produced 0 px. The permanent regression `backwards_after_crossing_does_not_revisit_partial_cell` passed. The historical 1.9 px quadrature example also passed.

## Reproduction and limits

Run from the repository root with the pinned sibling checkout, Eigen and Clang available.

```sh
python3 scripts/phase2_reference.py
cargo test --locked -p guider-algorithms --lib predictive_pec -- --nocapture
cargo test --locked -p guider-algorithms --test predictive_pec
python3 scripts/check.py
```

Eight module and four integration tests passed, along with the workspace check. The local coverage reports inspected during review showed 277/277 lines and 54/54 instrumented branch outcomes across the three production files. C++ and Python coverage are unmeasured.

Keep the physical quadrature, control-5 sign and control-6 latency investigations in the [specification review](spec-review.md) open. The grid interruption test only checks history clearing. A controller prediction occurs before insertion, so the first correction after a long interruption can still use old history. Verify the session reset policy before relying on recovery after long gaps. The reviewed trace also leaves arbitrary settings, tied subset selection and full historical performance datasets outside this verdict.
