# ALPACA-001 independent camera review

December 31, 2026 · Rust base `a8bf3a3` · reviewed working tree `camera.rs` SHA-256 prefix `38d63abcb194` · [expectations and fork pin](alpaca-camera.md)

**Pass for the loopback adapter with exclusive access, bin 1, known dimensions and monochrome JSON.** The driver must return the current exposure once it reports ready and idle. The tests establish no unconditional guarantee of frame identity.

## Reproduction and findings

Run `cargo test -p guider-alpaca --locked` from the Rust root. The full check `python3 scripts/check.py` passed including the expected GA-001 timeout. The polling test and eight [integration tests](../crates/guider-alpaca/tests/device.rs) passed. All checks use exact counts, integer ADU, pixel positions and virtual milliseconds, with no random seed. The [fake](../crates/guider-alpaca/tests/support/mod.rs) binds only to IPv4 loopback.

- The 6×4 sensor restored the star at (5,3) after a 3×2 crop at (2,1). Each failed write stopped the request before exposure. Every subsequent request rewrites all four fields and checks readback. Inconsistent image sizes fail separately. A 1000 ms request polls at 920 ms and retries a false readiness result at 940 ms.
- A temporary copy of `shape_and_origin` with 999 ADU at (0,0) in the full response exposed a defect in `219e989a3c30`. Pixel 8 correctly held 11 but pixel 0 held 999 instead of zero. The fixed client returned zero in the same probe. The permanent case uses 900 ADU outside the crop.
- `delayed_completion_while_exposing` cancels A, optionally reconnects and injects readiness during B while the camera still reports exposing. The new state check rejects that capture before reading A's 99 ADU. The next capture returns 42. A separate test rejects an old transaction ID.
- To test the limit, in a disposable copy of that last delayed-completion test use 11 for A and 22 for B, cancel at 30 ms, omit the injected readiness so the fake reports idle and ready normally, and inject only A's image with the current transaction ID. Replace the final assertions with a print of the capture result so both variants execute. Run `cargo test -p guider-alpaca --locked --test device delayed_completion_while_exposing -- --nocapture`. Both reconnect variants returned 11 in my probe. The transaction identifies the HTTP request. The adapter has no independent exposure identifier to detect a driver serving old pixels as current.

## Limits

The worker returns errors to its caller. The fork's retry counts, reconnect events, 3000 ms abort grace period and dark-build cancellation policy remain separate work. The cancellation check is cooperative and cannot interrupt an in-flight HTTP request. No hardware, external server, other binning or unrestricted driver interoperability was tested. This review did not measure line or branch coverage.
