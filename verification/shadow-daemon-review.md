# SHADOW-007 · Independent daemon capture review

December 31, 2026 · **The synthetic trial passed. [Phase 10](../docs/design.md#9-implementation-sequence) remains open.**

I reviewed the [disposable build](fixtures/shadow/daemon/build.py), [probe](fixtures/shadow/daemon/probe.h), [trial](fixtures/shadow/daemon/trial.py) and [Rust comparison](../crates/guider-shadow/tests/daemon.rs). The build instruments an export of c6a483dcfeceb6f2a3ebb637c4a261530a821b4e. I used the completed synthetic run only. Its trace SHA-256 was `41a153fbb2c478301f12515886ff6a3d58efceba2ca7af4753cdb340e831c4b2`. Timing varies by run.

I reran [inspection](fixtures/shadow/daemon/inspect_trace.py) with writes replaced by byte comparisons against the existing images and CSV. The compiled `fresh_daemon` test passed with `SHADOW_TRIAL_DIR` set to that run. I separately parsed the binary trace and checked the fake HTTP log.

- All 14 frames paired in order with decisions and GuideStep events. Image IDs ran from 56 through 69. Each extracted 640 × 480 image matched its 614,400 input bytes.
- Both axes returned success on every frame. Each Dec return preceded the next image sample. Maximum copy time was 295,518 ns. The longest interval from sample start to the RA policy result was 747,936 ns. This includes zero plans and ends before any driver call.
- The fake recorded 52 pulse requests including calibration, matching the HTTP count. The final four matched the signed plans and GuideStep reports. Frame 1 requested South 746 ms. After the shift the log showed exactly three requests, West 421 ms and South 316 ms on frame 9, then West 184 ms on frame 10. No request hit a limit or reversed direction.

## Fixed lock recheck

Both updated Rust tests passed. The [preserved CSV](fixtures/shadow/daemon/moves.csv) matched the trial byte for byte. `daemon_decisions` uses recorded primary positions. `fresh_daemon` measures them from the pixels. Both infer the lock once by subtracting the first C++ camera offset from the first C++ primary position, consistent with [the fork's initial offset calculation](https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/guider_multistar.cpp#L683-L692).

I independently obtained (320.000357116407, 240.00076111681153) px. This rounds to the single LockPositionSet event. Subtracting it from the recorded primary positions reproduced both offset components exactly on frames 2–14, including the shift at frame 9. The calibration values were constant. Rust computes camera and mount offsets, controller corrections and pulse plans from that fixed lock and each position. Floating-point comparisons allow 10⁻¹² px per component and integer pulses must match exactly.

## What remains unverified

Frame 1 supplies the lock, so its camera offset cannot independently validate lock acquisition. This trial leaves multi-star refinement, changing locks and calibration estimation unverified.

The fixed 24-slot buffers export on normal exit. The trial cannot establish continuous delivery, crash recovery or timing impact relative to an uninstrumented daemon. The loopback guard constrains the daemon's intercepted socket calls. The offline Rust test has no enforced equipment sandbox. Before field deployment, verify observer isolation and dispatch timing through stalls and restarts, then resolve divergences on authorized paired field captures as described in the [source review](shadow-source-review.md).
