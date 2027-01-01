# Alpaca simulation

Run `cargo test --locked -p guider-alpaca` on loopback. The [fake server](../../../crates/guider-alpaca/tests/support/mod.rs) listens on ephemeral IPv4 ports. It retains device state, records requests, applies scripted faults in order and snapshots pixels at start. Time starts at zero in injected monotonic milliseconds. Use exact integers, booleans and event order. No hardware, discovery or credentials are required.

## ALPACA-001

[Camera probes and pin](../../alpaca-camera.md) define the expected readbacks. [Rows](rows.json) are the six hand-transposed ADUs for the asymmetric crop. The [tests](../../../crates/guider-alpaca/tests/device.rs) also exercise malformed replies, transaction echoes, cancellation, connection and exposure deadlines. Run `python3 scripts/check_negative.py` to change the third pixel from 13 to 31 in a disposable workspace and require a failure and recovery.

The worker supports monochrome JSON columns, bin 1, known geometry up to 16 Mi pixels and a 64 MiB response limit. It clears pixels outside the requested region even for a full response. It rewrites and checks all four properties before exposure. A failed write stops acquisition even for servers that might return a full frame anyway. A failed abort invalidates geometry. Reconnect and verify idle before resuming. Polls allow ten seconds after expected completion. Cancellation is cooperative between bounded HTTP calls.

Assume one worker owns the device and the server truthfully reports idle and ready for its latest start. A late ready signal during another exposure used to publish pixel 99. The worker now rejects it before download. The [Alpaca transaction echo](https://ascom-standards.org/library/html/Properties_T_ASCOM_Common_Alpaca_ImageArrayResponseBase.htm) identifies the HTTP request. It cannot detect old pixels mislabeled as the current completed exposure by a faulty server. Other binning, ImageBytes, dark builds, driver-specific abort behavior and physical timing remain unverified.

## ALPACA-002

The [gear probes](../../alpaca-gear.md) define the direction codes, time budgets and angle semantics. Compare exact degrees for the scripted samples. The [mount and rotator](../../../crates/guider-alpaca/src/gear.rs) require observed connection. Successful pulse dispatch requires advertised support, no slew and no active pulse. Verify all four directions, elapsed PUT times of 10, 300 and 15000 ms, completion at 2100 versus 2101 ms, cancellation and delayed status.

**Safety decision.** Refusal before dispatch is distinct from uncertain delivery. After dispatch, an error or unsupported status read leaves the axis result unknown. The fork can interpret a failed read as idle. Suppress the second axis in Rust. Idle after the interval still supplies no physical displacement evidence. The rotator only samples position. Test a logical sync with unchanged mechanical position and unsupported versus failed readings. Phase 5 covers the subsequent angle transform.
