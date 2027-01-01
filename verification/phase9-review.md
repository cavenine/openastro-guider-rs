# Phase 9 independent exit review · SIM-001 and SIM-002

Codex review9 · 2026-12-31 · Rust base `dbbeba429ea176bacb560b789092cce62daa0a9a` plus the SIM-002 working tree · fork `c6a483dcfeceb6f2a3ebb637c4a261530a821b4e`

**Pass for the approved 120-cycle Identity schedule.** Both independently evolving loops met the [field, recovery and latency gates](sim-spec-review.md) on all eight seeds. The [design](../docs/design.md) also discusses calibration success. This case assumes a fixed calibration and measures no calibration success rate.

## Reproduction

Use the local fork mirror and a shell with Cargo on PATH.

```sh
export GUIDER_CPP="$PWD/target/fork.git" CARGO_NET_OFFLINE=true
cargo test --locked -p guider-simulator
python3 verification/fixtures/simulation/check.py
python3 scripts/check.py
```

All passed. The focused suite ran four plant and four feedback tests, including rejection of absent actuation, a late decision and persistent dither error. The separate release comparison ran the ignored test. Workspace checks reproduced the expected historical GA-001 timeout.

## Independent checks

- I reran the SIM-001 envelope calculation. Half-ms rounding plus at most 3 ms stiction and 12 ms Dec slack covers even a reversal with residual slack. Adding the 0.08 px measurement allowance to the largest field bounds leaves both axes below saturation. The resulting RMS bounds are 0.160320, 0.185413 and 0.245113 px rounded upward, with peak below 0.918354 px. The renderer scales each bounded random draw to at most 0.04 px seeing per component. Both loops also passed the separate total measurement error check.
- I replayed the [signed pulse pairs](fixtures/simulation/pulses.csv) in Python using cumulative integer travel in ms. Before each update I subtracted RA travel divided by 250 and Dec travel divided by 200 from the SIM-001 disturbance in pixels. I skipped pair 35 entirely, reset slack to 12 ms on nonzero Dec reversals and discarded travel below 4 ms after consuming slack. RMS from all 120 squared radii and peak matched each printed result to six decimals. Only cycles 20, 23 and 60 exceeded 0.25 px in every run.
- The [feedback test](../crates/guider-simulator/tests/feedback.rs) gives each engine a fresh mount and renders from that engine's own delivered history. The [C++ driver](reference/session.cpp) receives pixels and index only. All 960 signed pairs and true fields matched exactly. Worst RA, Dec and radial RMS were 0.099137, 0.070651 and 0.121736 px. Worst peak was 0.762213 px. Start and confirmation indices were (24, 26), (35, 37), (61, 63) and (82, 84). Both commands at 35 were nonzero for every seed. The field stayed inside tolerance despite their loss. Blanks contributed to RMS and could never start a valid recovery window.
- Maximum modeled dispatch and completion were 210 and 344 ms after image readiness. The serial model fits before the next exposure even at the pulse caps. On Linux x86_64 with GCC 15.2.0 at -O2 and rustc 1.99.1 release, the slowest measured decisions were 48,713 ns for C++ (seed 97, cycle 0) and 25,067 ns for Rust (seed 65537, cycle 99). Both fit the 20 ms budget.

The C++ clock covers the pinned centroid and planning kernels through command construction. Rust times the image step through its first output batch. Transport, hardware and exposure integration are outside this benchmark. Response and dispatch delays are modeled, and the lost pair simulates silent loss of motion. These results apply only to this controller, cadence, synthetic sensor and disturbance schedule.
