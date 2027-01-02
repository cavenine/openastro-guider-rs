# Phase 11 supervised imaging

**Simulation only.** The [Phase 10 field comparison](shadow-source-review.md#evidence-that-would-change-the-verdict) is outstanding. The [end-to-end trial](alpha-review.md) covers one simulator profile. A working rig remains unverified. These tests use isolated HTTP fakes. They grant no permission to operate a rig.

## TRIAL-001 · Stop during a correction

Correct a cancellation delay on baseline `d44caff`. Run `cargo test --locked -p guider-alpaca --test device stop`. The [device tests](../crates/guider-alpaca/tests/device.rs) check the HTTP request sequence. Run `cargo test --locked -p guider-session --test session stop` for [ordered session responses](../crates/guider-session/tests/session/interruption.rs). Use the injected monotonic clock in milliseconds.

Before the fix a previously cancelled 250 ms West request still queried CanPulseGuide, Slewing and IsPulseGuiding. Each read has a 5 s timeout. The cooperative cancellation signal must prevent the next request at every boundary. Stop after zero, one, two and three successful reads. Expect exactly that prefix, no PUT and Refused. This cannot interrupt an HTTP call in progress or close the race between the last check and a write.

For the session rehearsal use the reference profile, a 33 × 33 image and one 2500-count pixel. Move it from (16, 16) to (17, 17). The positive one-pixel errors at 0.004 and 0.005 px/ms imply West 250 ms then South 200 ms. Stop before RA dispatch and again in a separate run 100 ms into the post-dispatch wait. Deliver the worker completion after Stop. Expect zero writes and Refused in the first run, one West write and Unknown in the second. Neither case permits Dec, a duplicate write, or restart before the terminal reply. Inject a late success, clear the fake cancellation signal and request a new session. It must acquire a full frame. Restart here exercises software state only. An unknown real pulse requires independent reconciliation before any handoff.

## TRIAL-002 · Dither through a lost frame

On baseline `9d4bbcf` run `cargo test --locked -p guider-alpaca --test device supervised_dither_recovery`. This combines previously separate operations in one [worker rehearsal](../crates/guider-alpaca/tests/device.rs). It uses the same camera and controller as TRIAL-001 with a 900 ms hold, 6000 ms timeout and 1.5 px settling radius. The fake clock advances 920 ms per nominal 1000 ms exposure. These settings distinguish two consecutive good samples from a lost frame without asserting a hardware cadence.

1. Acquire (16, 16) and settle on two further samples. Shift the lock by (−1, 0) px. The old position is within the radius but requires one West correction of 250 ms. Require its idle observation.
2. Blank the 5 × 5 crop. Loss must reset the settle timer. Supply the star at (15, 16) in the next full frame. Expect recovery and zero elapsed hold time. The next sample must finish the dither with four frames counted and one loss.
3. Stop before capture 9 reaches the camera. Require no further camera traffic, LoopStopped followed by GuidingStopped and exactly one mount write throughout.

The fixed synthetic input passed without production changes. In a temporary negative control the recovered star remained at (16, 16). The controller requested another pulse and returned StepDone instead of the expected successful settle. Restoring the shifted star passed. The fake supplies the new coordinates explicitly. This case cannot establish real pulse response, image quality or client integration.

## Operator checklist for a future trial

- [ ] Close Phase 10 with reviewed paired observations. Verify the actual client, equipment and stop path on an isolated setup first. Record exact builds, configuration, endpoint identities and a tested fallback version.
- [ ] Obtain explicit operator authorization for the equipment, time window and limits. Assign one operator and one guiding controller. Verify the previous controller has relinquished the devices and prevent automatic restart during the trial.
- [ ] Agree on abort criteria, an independent equipment stop procedure and what evidence establishes idle for this setup. Do not start with an unknown outstanding command, conflicting owner or unverified fallback.
- [ ] Check calibration validity, orientation, pier side and measured motion on both axes. Compare actual star displacement against the expected direction. An idle reply alone does not prove motion.
- [ ] Record guide frames, requested corrections, terminal results, dither and settle events, loss and recovery, and corresponding exposures. Compare image quality and failures with a matched baseline. Keep private captures outside version control.
- [ ] On a stop, inhibit new requests and drain outstanding completions. If delivery is uncertain, keep both controllers inhibited until the operator independently verifies equipment state. Record any failure and restore the known configuration only after Rust has released control. Verify a single owner again before resuming.
