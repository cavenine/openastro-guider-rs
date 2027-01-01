# Alpaca simulation

Run `cargo test --locked -p guider-alpaca` on loopback. The [fake server](../../../crates/guider-alpaca/tests/support/mod.rs) listens on ephemeral IPv4 ports. It retains device state, records requests, applies scripted faults in order and snapshots pixels at start. Time starts at zero in injected monotonic milliseconds. Use exact integers, booleans and event order. No hardware, discovery or credentials are required.

## ALPACA-001

[Camera probes and pin](../../alpaca-camera.md) define the expected readbacks. [Rows](rows.json) are the six hand-transposed ADUs for the asymmetric crop. The [tests](../../../crates/guider-alpaca/tests/device.rs) also exercise malformed replies, transaction echoes, cancellation, connection and exposure deadlines. Run `python3 scripts/check_negative.py` to change the third pixel from 13 to 31 in a disposable workspace and require a failure and recovery.

The worker supports monochrome JSON columns, bin 1, known geometry up to 16 Mi pixels and a 64 MiB response limit. It clears pixels outside the requested region even for a full response. It rewrites and checks all four properties before exposure. A failed write stops acquisition even for servers that might return a full frame anyway. A failed abort invalidates geometry. Reconnect and verify idle before resuming. Polls allow ten seconds after expected completion. Cancellation is cooperative between bounded HTTP calls.

Assume one worker owns the device and the server truthfully reports idle and ready for its latest start. A late ready signal during another exposure used to publish pixel 99. The worker now rejects it before download. The [Alpaca transaction echo](https://ascom-standards.org/library/html/Properties_T_ASCOM_Common_Alpaca_ImageArrayResponseBase.htm) identifies the HTTP request. It cannot detect old pixels mislabeled as the current completed exposure by a faulty server. Other binning, ImageBytes, dark builds, driver-specific abort behavior and physical timing remain unverified.

## ALPACA-002

The [gear probes](../../alpaca-gear.md) define the direction codes, time budgets and angle semantics. Compare exact degrees for the scripted samples. The [mount and rotator](../../../crates/guider-alpaca/src/gear.rs) require observed connection. Successful pulse dispatch requires advertised support, no slew and no active pulse. Verify all four directions, elapsed PUT times of 10, 300 and 15000 ms, completion at 2100 versus 2101 ms, cancellation and delayed status.

**Safety decision.** Refusal before dispatch is distinct from uncertain delivery. After dispatch, an error or unsupported status read leaves the axis result unknown. The fork can interpret a failed read as idle. Suppress the second axis in Rust. Idle after the interval still supplies no physical displacement evidence. The rotator only samples position. Test a logical sync with unchanged mechanical position and unsupported versus failed readings. Phase 5 covers the subsequent angle transform.

## ALPACA-003

The [worker](../../../crates/guider-session/src/equipment.rs) consumes ordered outputs from one session. Use one worker per session, one owner per device, a shared monotonic time base and an independent cancellation signal through the clock. Supply a disconnected mount for standalone camera work. The session owns the next exposure decision. Each numbered request runs at most once. A caller must serialize all effects, including loss and stop notifications, and return the completion even if stopped.

- Start with the [session fixture](../session/oracle.md) and 1000 ms exposures. Detect 2500 ADU at (16,16) on the full 33×33 sensor. Move the star to (19,16) outside a 5×5 crop starting at (14,14). Expect loss, full restoration, recovery and capped W300. Keep the star fixed for the next exposure. Reapplying the same crop lost it again in the first implementation. Stay full for the remainder of that run.
- Move to (17,17) instead. W250 releases S200 only after an idle read. Failed status 1280 and unsupported status 1024 both give Unknown. Duplicate dispatch and late completion cannot move the second axis.
- Inject a disconnected error 1031 despite a stale connected flag. Observe disconnect and connect, then require a good image before verifying recovery. Report failed first frame 1280, then one verified recovery. Repeat single exposures with mount connection failures. Two transient drops while guiding allow new requests. The third 1280 since a good frame triggers a connection cycle. Check fatal reconnect failure separately.
- A stale start response gets one abort and no immediate resend. The worker treats transport and exposure timeout errors as transient, subject to session retry limits. The Rust transport does not classify libcurl error numbers. The internal Reconnected fault signals a retry opportunity. Only Recovery::Verified proves a frame arrived.

The fake has no physical feedback model. Acknowledged commands cannot prove polar alignment, pulse response, mechanical motion or closed-loop stability. The Phase 8 daemon still needs equipment selection, connection changes by operating mode, cancellation wiring, background retries, reconnect event ordering and stop-only compatibility. See the [reference scenarios](../../alpaca-gear.md). Do not infer those client behaviors from worker results.
