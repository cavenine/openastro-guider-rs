# Phase 2 filter implementation review

Codex filter_check · 2026-12-31 · **Approve Preserve** for the [reviewed sequences](spec-review.md) and validated Hysteresis setting changes. No material discrepancy found in the [implementation](../../../crates/guider-algorithms/src/filters.rs) or [focused tests](../../../crates/guider-algorithms/tests/filters.rs).

The [driver](../../reference/phase2.cpp) uses signed pixels on one axis. Each call advances one sample with no clock or random seed. The pin is `407a47ba30c7355bc850844abafdf7c4e12e79d1`. I rebuilt the historical code and compared [all 453 rows](observed.csv) byte for byte. The optional script exited 1 for a separate rollover comparison during development. The filter comparison passed.

- Identity preserved the sign of zero, subnormal values and finite extremes. In a temporary copy I changed only the expected correction on row 5 from −0 to +0. The pinned test rejected input bits 9223372036854775808 against expected bits 0. The separate bitwise Rust test also covers both zeros after reset.
- Both lowpasses matched all 64 corrections each exactly, allowing either zero sign. Lowpass2 also matched every retained count. For Lowpass the ten centered indices have squared sum 82.5, so a first unit sample contributes 5 × 4.5 / 82.5 = 3/11. The zero-weight sign reversal and fourth consecutive Lowpass2 clamp tests distinguish the median, clamp and reset rules.
- For ZFilter, 61 gated zeros matched exactly. Across 259 nonzero outputs, the largest absolute difference was 2.165 × 10⁻¹⁵ px on row 411 at factor 4, measured by printing absolute errors inside the nonzero comparison in a temporary test copy. The reviewed 10⁻¹² px allowance covers the different polynomial expansion and evaluation orders here. The traces include both sides of the factor 1.5 cutoff and the test separately verifies same-factor reset.
- In pinned `src/guide_algorithm_hysteresis.cpp`, only SetAggression clears lastMove. After a +1 px correction, weight 0.5 and minimum 0.25 retain the prior correction. The next −0.25 px yields +0.375 px. Assigning aggression 0.5 clears history so +0.25 px yields +0.0625 px. Both match Rust.

## Reproduction

Run from the Rust project root with Cargo and cargo-llvm-cov on PATH.

```sh
python3 scripts/phase2_reference.py
cmp verification/reports/filters.csv verification/fixtures/filters/observed.csv
cargo test --locked -p guider-algorithms --test filters
cargo llvm-cov --locked -p guider-algorithms --test filters
cargo +nightly llvm-cov --branch --locked -p guider-algorithms --test filters
python3 scripts/check.py
```

All six focused tests and the initial workspace check passed. In an isolated snapshot, stable coverage measured 164/164 lines in filters.rs and 29/29 in lib.rs. Nightly measured 22/22 and 2/2 branch outcomes respectively. Workspace coverage in that snapshot was blocked by a predictive PEC test arriving before its module was exported. Rerun the workspace gates after integration.

This verdict covers the sampled factors and short histories only. It excludes invalid settings, persistence, long-run numerical stability, predictive PEC and on-sky performance.
