# Phase 2 independent exit review

Codex phase2_exit · 2026-12-31 · **Approve the bounded guide algorithm scenarios locally.** No remaining blocker for this scope. The [Hysteresis](phase1-review.md), [ResistSwitch](fixtures/resist-switch/implementation-review.md), [filter](fixtures/filters/implementation-review.md) and [Predictive PEC](fixtures/predictive-pec/implementation-review.md) reviews identify the preserved cases and intentional differences against `407a47ba30c7355bc850844abafdf7c4e12e79d1`. The three local Phase 2 capture reports matched the checked-in CSV files byte for byte.

## Predictive PEC recheck

- [Backward gear time](../crates/guider-algorithms/src/predictive_pec/tests.rs) passed. At times [0, 8, 6, 10] s with errors [0, 0, 10, 0] px, the latest accepted observation is at 8 s even though integration stopped at 5 s. Rejecting 6 s before updating either accumulator leaves exactly 0 px at center 7.5 s. The historical 1.9 px integration example still passes.
- [Settings changes](../crates/guider-algorithms/tests/predictive_pec.rs) passed. After 8,201 dark calls, the 16,401 s midpoint is halfway through a 32,802 s ramp. Averaging 0.45 and 0.5 yields 0.475 px within 10⁻¹⁴ px for decimal rounding. Separately, halving prediction gain exactly halved the nonzero correction at zero residual, confirming retained fitted history.
- **control-1** passed at 1, 2 and 3 s cadence. The grid tracked the newest completed cell and recovered the 320 s then 256 s wave within the [reviewed 1 s bound](fixtures/predictive-pec/implementation-review.md). In the separate [nine-hour feedback replay](../crates/guider-algorithms/tests/long_pec.rs), final learned periods were 256.00056, 256.00028 and 256.00015 s. Last-hour RMS was 0.1204, 0.1308 and 0.1258 px respectively, below the 1 px sine's full-cycle RMS of 0.7071 px. This assumes noiseless samples and instantaneous actuation.
- [Full-window reset](../crates/guider-algorithms/src/predictive_pec/mod.rs) runs before prediction and dither handling on both input paths. At a 10,240 s gap the regression returned 0.3 px measured and zero dark. I repeated its 40-sample training from a 1,000 s origin and varied the gap. At 10,239, 10,240 and 10,241 s the measured corrections were 652.42041, 0.3 and 0.3 px. **Shorter gaps can still produce excessive corrections.** The window length is a storage limit. Establish session reset and pulse limits before equipment use.

## Checks and limits

I ran `cargo test --locked -p guider-algorithms` (30 passed), `cargo test --locked --release -p guider-algorithms --test long_pec -- --ignored --nocapture` (one passed separately) and `python3 scripts/check.py` (passed). Local coverage reports showed 560/560 algorithm lines and 98/98 instrumented branch outcomes. C++ and Python coverage remain unmeasured.

The verdict covers reviewed deterministic scenarios with validated inputs. It leaves broader historical datasets, physical dither direction, exposure and pulse latency, and on-sky performance open. See the [scientific questions](fixtures/predictive-pec/spec-review.md#investigations).
