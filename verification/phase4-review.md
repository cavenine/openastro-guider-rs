# Phase 4 independent review · STAR-003

**Pass after correction · 2026-12-31.** I checked [field.rs](../crates/guider-stars/src/field.rs) (SHA-256 prefix `7d12b24e0a45da5e`) against the [pinned fork and ordered probes](fixtures/stars/tracking-review.md). The scope is displacement from accepted primaries and supplied secondary seeds. The caller owns search bounds and prediction validity.

## Boundary regression

Use the six alternating warm-up frames from [the field tests](../crates/guider-stars/tests/field.rs) with two secondary seeds at the origin. Hold the primary and first secondary at (0, 0.25) px. Move the second secondary from (1.586, 0.25) to (0.08793000000000001, 0.25) px. The first rejection shifts its reference offset by −1.586 / 200 px. On the second frame the fork gets a radius of 0.08000000000000002 px, just outside the inclusive 0.08 px gate. Both compiled implementations now retain exactly two contributors. Restoring reciprocal multiplication in a scratch copy reproduced three contributors and failed `reference_follow_rounding_at_gate`.

## Reproduction and limits

- `cargo test --locked -p guider-stars --test field -- --nocapture` passed all 15 tests. For #343, weights 2, 1, 1 give (0.4375, −0.125) px even after the #262 removal and outlier. Across 36 sustained shifts with seeds 1–200, the projected change between 40-frame means divided by injected shift ranged from 1.0004 to 1.0309 (rounded outward), inside the fork's simulation interval of 0.95–1.10. Rust draws its own noise.
- The pinned C++ multistar suite passed all 27 tests. An isolated `python3 scripts/check.py` passed with the rounding fix before the sustained-shift test was added.
- On the 20 synthetic images, RMS error against known displacement was 0.00325 px for the field and 0.04000 px for the primary. The prescribed opposing jitter favors averaging. Keep [star-1](audit.md) open for independent image replay and closed-loop physical performance.
