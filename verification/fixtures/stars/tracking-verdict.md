# STAR-002 independent review · 2026-12-31

**Pass after correction · 2026-12-31.** All nine tests passed with `cargo test -p guider-stars --locked --test tracking`, including the three regressions below, inclusive 45000 ms window, upper median and jump history. `python3 scripts/check.py` passed on an isolated archive of b4a6b2a with both revised tracking files, excluding concurrent STAR-003 work. This covers synthetic decisions only. Real wrong-lock rates remain unmeasured.

The [pinned fork](tracking-review.md) passed 29 tests using its reference command restricted to `frame_reject.cpp`, `star_find_core.cpp` and `test_frame_reject.cpp`. Loss confirmation reset, the 3 px boundary and recovery at 5000 ms agree. Separate C++ and Rust probes exposed the following differences during review.

Use detected stars at (10, 10) px, no jump check, tolerance 0.5, a 2000 ms exposure and samples every 2000 ms starting at zero. Compare decisions exactly.

* **Disabled gate.** Supply five manual masses of 100. Disable the gate at 10000 ms for one mass of 100 exposed for 1000 ms. Restore the gate and original exposure at 12000 ms with mass 10. The fork rejects below 50. Rust at b4a6b2a accepted because it reset history on both changes. In `guider_multistar.cpp` only enabled checks call `SetExposure`. Accepted frames still append using the stored exposure.
* **Auto exposure.** Supply five masses of 156 then 234 at 10000 ms. Rust at b4a6b2a returned `MassChange`. In `frame_reject.cpp` the normalized 0.117 exceeds 0.11699999999999999, then the rescaled upper limit equals 234. The brighter check accepts immediately.
* **Initially disabled.** Supply five masses of 100 with the gate disabled. Enable the gate in auto mode at 10000 ms with mass 100. The fork clears the history on entry to auto mode and accepts. The first revision after b4a6b2a returned `MassChange` because it treated an unset exposure as auto mode.
