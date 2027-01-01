# STAR-001 independent implementation review

2026-12-31 · **Pass for the 18 reviewed full-frame examples**, with the
finite SNR correction below. Compared the Rust finder and
[tests](../../../crates/guider-stars/tests/stars.rs) against the
[specification](spec-review.md) and the
[pinned C++ kernel](https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/star_find_core.cpp).
The extra probes below limit any broader claim of exact parity.

## Evidence

Run from the Rust project with `GUIDER_CPP` pointing to a Git repository
containing the pin, including its FITS blob.

```sh
python3 scripts/star_reference.py
cargo test --locked -p guider-stars
python3 scripts/check.py
```

All three passed. The capture reproduced all 18 records. The Rust
comparison passed, including the empty search, clipped sky, HFD rejections,
raw saturation and Peak bypass. I also compiled a temporary copy of the
comparator with only the decoded pair mass expectation changed to 101 ADU.
It failed with `STAR-001 pair mass expected 101 got 100`.

The pair gives a 0.4 px displacement, 100 ADU mass, SNR √50 and HFD
2 × 0.4 × 50/60 = 2/3 px. Replacing the raw neighbor with 65535 ADU
changes only the saturation decision. On a uniform positive field,
the admitted pixels have zero net flux and variance. The fork divides
zero by zero. Rust returns SNR zero and preserves LowMass and the base
position. This is a sound correction for a rejected measurement.

Decisions, peak and expected zeros are exact. The absolute allowances
of 1e-12 in the synthetic examples and 1e-9 in the three image crops
cover rounding in coordinate differences, accumulated flux and square
roots. They are numerical comparison limits in the reported units.
They establish no physical accuracy.

## Additional probes

I ran both finders independently, using GCC 15.2 with the capture flags
for C++. Start each probe with the [pair](observed.json) arguments,
a cleared 33 × 33 frame, base (16, 16) px, radius 4 px, no separate raw
plane and a frame saturation limit matching the search limit. No clock
or random seed is involved.

- Set only the center to 10, 18 or 65535 ADU. Both implementations
  returned LowSnr, Ok and Saturated respectively. At 18 ADU the nominal
  SNR is exactly 3, so equality passes. Peak mode at 65535 returned Ok.
- Repeat the last centroid case with pedestal 1 ADU. C++ compares
  65534 against 65535 and returns Ok. Rust
  returns Saturated because the frame already flags the sample. This
  preserves raw clipping through calibration. A mask built from pixels
  that already include a pedestal can therefore change the decision.
  The follow-up Rust test passes both controls. Clearing the mask
  gives Ok, as does supplying a raw center of 65534 even with the
  mask set. The supplied raw plane takes precedence.
- Set the disk of squared radius ≤ 16 px² to 1 ADU. Overwrite the
  center with 64, left and right with 6 each, above and below with 8
  each. Use minimum HFD 1.1 px. Both give mass 136 ADU at (16, 16).
  The next 4 ADU needed for half flux come from the first sample at
  radius 1. This C++ build orders a 6 first, giving HFD 4/3 px and Ok.
  Rust preserves row order, giving an 8 first, HFD 1 px and LowHfd.
  C++ specifies no order among ties. The Rust regression passes for
  the deterministic row-order decision.
- Move the base to (22, 22) and set only (0, 0) to 65535. With no
  positive response the fork measures the origin, reporting mass 65535
  and LowSnr at 2.9. The star remains rejected. Rust now rejects with
  LowMass and zero flux, avoiding a measurement outside the search.
- Restore the base to (16, 16) and set only (20, 16) to 65535 ADU.
  The first blank-search guard returned LowMass and zero mass.
  The interior peak is zero but smoothing sees this boundary sample.
  I saw the regression test fail and then pass after the guard switched
  to the unnormalized score. Both finders now return Ok at (20, 16)
  with peak 0, mass 65535 ADU and HFD 0.5 px. Repeating with 1, 7,
  8 and 18 ADU also matched, including positive scores below 16.

All eight integration tests and the workspace check passed after the fix.
This review covers local frame coordinates. It leaves offset subframes,
camera gain, true field accuracy and tracking outside the verdict.
