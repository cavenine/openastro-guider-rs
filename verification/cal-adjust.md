# CAL-005 · Calibration adjustment and reuse

Independent specification review by Codex adjust_spec, 2026-12-31. [Fork c6a483dc](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/tests/calibration) passed 67 tests across eight suites. Preserve the bounded decisions below, including the fork's mechanical sync correction for calib-1. Rust comparison and equipment integration remain pending.

## Deterministic probes

Start each row with a valid East calibration, even RA and Dec parities, pixel angles (30°, −60°) in a right/down image, rates (0.006, 0.003) px/ms, declination 0°, bin 1 and mechanical angle 0° unless specified. Apply events left to right. Compare decisions exactly and angles modulo a turn within 1e−12 radians, rates within 1e−12 px/ms. These absolute margins allow floating-point rounding through a few angle reductions and cosine operations, far below the smallest tested movement. No clock or seed is involved.

| Input | Expected result and basis |
|---|---|
| Keep mechanical position 100°. Sync sky position to 130°, then 280°. | Both axes and the anchor stay fixed. A change of coordinate origin moves no pixels. A transient read failure warns and retains the anchor. |
| Mechanical 359° → 1° | Short turn +2°. In this mirrored image sky axes turn −2° to (28°, −62°). For an unmirrored image starting at (30°, 120°), expect (32°, 122°). Reversing one motor parity and its axis together preserves optical handedness. |
| Mechanical 0° → 0.05° → 0.06°. Repeat with driver Reverse enabled at 0° → 2° → 2.01°. | Keep the original anchor at each threshold. Then rotate by −0.06° in the first sequence. In the second, direction is ambiguous, so invalidate before compensation. Changing angle kind, including Reverse, also invalidates. |
| East → West → East, unchanged rotator | West gives (−150°, −60°) and odd Dec parity. With Dec flip required expect (−150°, 120°) and even Dec parity. The second flip restores both axes and parities. Unknown side cannot establish a flip. |
| Target Dec 60° → unknown → −90° | Effective RA rates are 0.003, 0.006 and 0.006 cos(89°). The parallel of declination has radius proportional to cosine. Always use the saved rate times cos(target clamped to ±89°) / cos(calibration Dec). Keep the saved record unchanged. |
| Calibration Dec 80° → 80.001°. Separately use 85° and 86° at the equator. | Ignore changes ≤0.02°. At 85° divide by cos(85°), at 86° retain the measured rate. Both equator cases warn. The warning requires absolute calibration Dec >60° and relative projected rate change >5%. Disabled compensation retains the saved rate. |
| Bin 2 → 3 at fixed pixel pitch, then request a flip | Pixel scale grows by 1.5 and provisional rates fall to (0.004, 0.002). The session must handle scale invalidation before reuse. The pure plan reports a scale change at ≥1% deviation. Its rotator clear flag alone misses this case. |
| Connected idle mount with a saved record, then repeat with stale calibration wait | Restore directly when idle. End the stale guide before restoring. Missing either saved record on an AO pair means no restore and no abort. Active calibration, guiding, disconnected required equipment or another busy request refuses restore. Clear is refused during calibration. |

The scale check follows `mount.cpp` and `myframe.cpp::MakeImageScaleAdjustments`. The pure tests omit those calls. Sky-only devices cannot distinguish a sync from a turn. Unknown parity defaults to mirrored in the fork. Keep those physical assumptions and high-Dec accuracy (calib-5/6) open pending measured motion.

## Reproduction

From a checkout of the linked fork revision with GoogleTest installed, run in Bash.

```bash
out=$(mktemp -d)
g++ -std=c++17 -O2 -ffp-contract=off -Isrc \
  src/{alpaca_errors,rotator_angle,calibration_adjust,calibration_transform,restore_calibration}.cpp \
  tests/calibration/test_{calibration_adjust,dec_compensation,rotator_angle,restore_calibration}.cpp \
  -lgtest_main -lgtest -pthread -o "$out/adjust" && timeout 10 "$out/adjust" --gtest_brief=1
```

Negative control used a temporary copy of `src/rotator_angle.cpp` with `"mechanicalposition"` replaced by `"position"` in the build. Filtering with `--gtest_filter=RotatorCalibration.ASyncLeavesTheCalibrationAlone` first failed at +30° sync with Rotate instead of None. All four offsets failed and the original passed again. The table supplies additional Rust probes beyond the upstream suite.
