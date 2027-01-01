# CAL-001 · Signed camera and mount offsets

2026-12-31 · Independent specification by Codex cal_spec · **Preserve** the [#348 correction](https://github.com/open-astro/openastro-guider/commit/0f6b591) at the [fork pin](fork-review.md). This verdict covers the geometry of a square sky basis and the signs of requested corrections. It does not certify a calibration fit, device movement or a Rust implementation.

## Independent construction

Use camera pixels with +X right, +Y down and clockwise angles in radians. In [calibration_run.cpp](https://github.com/open-astro/openastro-guider/blob/c6a483dc/src/calibration_run.cpp), `Angle(a,b)` points along a − b. The stored RA angle α points from the West endpoint to the start. The measured Dec angle β points from the start to the North endpoint. Thus a West pulse moves a star opposite positive RA, and North moves it along positive Dec.

Let u = (cos α, sin α). Its clockwise quarter turn w = (−sin α, cos α) is a unit normal. Choose v = w when the measured Dec direction has positive dot product with w, otherwise v = −w for a negative dot product. Equivalently, wrap e = α − β + π/2 into [−π, π) and mirror only for |e| > π/2. Preserve e for diagnostics. Skew does not tilt the normal.

For camera offset p = star − lock, the mount offset is (r,d) = (p·u,p·v). Recover p = r u + d v. The unit vectors are perpendicular, so either composition gives the identity and squared length is unchanged. Test each direction against the table independently. A matching pair of sign errors can pass a round trip.

| α, β in degrees | Camera (px) | RA, Dec (px) | Unfiltered correction at 0.01, 0.02 px/ms |
|---|---|---|---|
| 30, 126 | (5√3, 5) | (10, 0) | West 1000 ms |
| 90, 174 | (3, 4) | (4, −3) | West 400 ms, North 150 ms |
| 90, 6 | (3, 4) | (4, 3) | West 400 ms, South 150 ms |
| 90, 6 | (−3, −4) | (−4, −3) | East 400 ms, North 150 ms |
| 0, 90 | (0, 0) | (0, 0) | No pulse |

[PlanOffset](https://github.com/open-astro/openastro-guider/blob/c6a483dc/src/guide_move_plan.cpp) rounds absolute distance divided by positive rate to nearest ms, half up. Compare durations and nonzero directions exactly. No clock or seed applies. For these small vectors allow 1e−12 px absolute error per component, ample for double precision trig and cancellation at 10 px, far below a half-ms step of 0.005 px.

**Singular measurement.** Parallel or antiparallel measurements cannot establish handedness. The [pure transform](https://github.com/open-astro/openastro-guider/blob/c6a483dc/src/calibration_transform.cpp) chooses unmirrored at e = ±π/2. Check both ties and 1e−9 rad on either side. Only the outer side mirrors. Its constructed basis stays invertible. This tie convention provides no evidence that a mount should guide on that calibration.

## Reference checks

A separate probe passed (10 cos α, 10 sin α) through `CameraToMount` with `YAngleError(α,β)` at 30°, 126°. Before #348 (`c2f3fc17`) the first error was Dec +1.045284632676535 px instead of zero, matching 10 sin 6°. At `c6a483dc` it was −1.11e−15 px. The old value would spuriously request South for 52 ms.

All 26 focused upstream tests passed, including 13 transform tests. Reproduce from the pinned fork tree with C++17 and GoogleTest installed.

```sh
d=$(mktemp -d)
c++ -std=c++17 -Isrc -include tests/include/phd.h \
  src/calibration_transform.cpp src/guide_move_plan.cpp \
  tests/calibration/test_calibration_transform.cpp tests/guiding/test_guide_move_plan.cpp \
  -lgtest_main -lgtest -pthread -o "$d/ref"
timeout 15 "$d/ref" --gtest_filter='CalibrationTransform.*:PulseMs.*:*PlanOffset*'
```
