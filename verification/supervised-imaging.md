# Phase 11 supervised imaging

**Simulation only.** The [Phase 10 field comparison](shadow-source-review.md#evidence-that-would-change-the-verdict) is outstanding. The Rust daemon lacks the end-to-end equipment control path. These tests use isolated HTTP fakes. They grant no permission to operate a rig.

## TRIAL-001 · Stop during a correction

Correct a cancellation delay on baseline `d44caff`. Run `cargo test --locked -p guider-alpaca --test device stop`. The [test cases](../crates/guider-alpaca/tests/device.rs) check the exact HTTP request sequence and ordered session responses. Use the injected monotonic clock in milliseconds.

Before the fix a previously cancelled 250 ms West request still queried CanPulseGuide, Slewing and IsPulseGuiding. Each read has a 5 s timeout. The cooperative cancellation signal must prevent the next request at every boundary. Stop after zero, one, two and three successful reads. Expect exactly that prefix, no PUT and Refused. This cannot interrupt an HTTP call in progress or close the race between the last check and a write.

For the session rehearsal use the reference profile, a 33 × 33 image and one 2500-count pixel. Move it from (16, 16) to (17, 17). The positive one-pixel errors at 0.004 and 0.005 px/ms imply West 250 ms then South 200 ms. Stop before RA dispatch and again in a separate run 100 ms into the post-dispatch wait. Deliver the worker completion after Stop. Expect zero writes and Refused in the first run, one West write and Unknown in the second. Neither case permits Dec, a duplicate write, or restart before the terminal reply. Inject a late success, clear the fake cancellation signal and request a new session. It must acquire a full frame. Restart here exercises software state only. An unknown real pulse requires independent reconciliation before any handoff.

## Operator checklist for a future trial

- [ ] Close Phase 10 with reviewed paired observations. Verify the actual client, equipment and stop path on an isolated setup first. Record exact builds, configuration, endpoint identities and a tested fallback version.
- [ ] Obtain explicit operator authorization for the equipment, time window and limits. Assign one operator and one guiding controller. Verify the previous controller has relinquished the devices and prevent automatic restart during the trial.
- [ ] Agree on abort criteria, an independent equipment stop procedure and what evidence establishes idle for this setup. Do not start with an unknown outstanding command, conflicting owner or unverified fallback.
- [ ] Check calibration validity, orientation, pier side and measured motion on both axes. Compare actual star displacement against the expected direction. An idle reply alone does not prove motion.
- [ ] Record guide frames, requested corrections, terminal results, dither and settle events, loss and recovery, and corresponding exposures. Compare image quality and failures with a matched baseline. Keep private captures outside version control.
- [ ] On a stop, inhibit new requests and drain outstanding completions. If delivery is uncertain, keep both controllers inhibited until the operator independently verifies equipment state. Record any failure and restore the known configuration only after Rust has released control. Verify a single owner again before resuming.
