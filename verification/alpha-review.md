# ALPHA-001 independent review

2027-01-01 · Codex alpha_review · **Initial verdict — revise cancellation and RPC handling.** The normal simulator sequence passed. This assessment covers the working tree at HEAD `2af4ac7` compared with `ea82724`, including both untracked Rust bridge modules, before corrections.

## Independent checks

I ran `python3 -B verification/fixtures/bridge/alpha.py --check` against the staged loopback executable. Both 33 × 33 frames had only the center pixel lit at 2500 ADU. The ledger matched East 120 ms then West 121 ms. The CMake hook changes the test scene and records accepted requests in the fake. The camera cannot demonstrate mount motion.

I inspected the [Ara probe](fixtures/ara/Program.cs) and its two local run logs. I separately drove the daemon over TCP without Ara. To reproduce, use [the launcher](fixtures/ara/README.md#alpha-001--ara-session-with-two-alpacabridge-fakes) with a local RPC client as its command. Start `target/debug/guider-daemon --bridge-simulator --port 0` inside the launcher environment. Send one JSON request per line with an id to the printed loopback port, separating events from replies. Allow 10 s per read. One 3 s read timed out and a repeat observed 3.92 s from dither settle begin to progress.

1. Send `set_connected [true]` and `guide {"settle":{"pixels":1.5,"time":1,"timeout":10},"recalibrate":false}`. Expect StartGuiding and settle begin, progress and completion.
2. After successful completion, send `dither {"amount":1,"raOnly":true,"settle":{"pixels":1.5,"time":1,"timeout":10}}`. The new lock is at (15, 16) relative to the fixed star at (16, 16). The +1 px residual divided by 0.004 px/ms yields exactly 250 ms West with zero Dec. The residual stays within 1.5 px. No rounding tolerance is needed.
3. Both settles completed with status 0, two frames and no drops. The dither was (−1, 0) px. Frames 4 and 5 each reported West 250 ms with no Dec. Both ledger rows were (3, 250). After `stop_capture`, GuidingStopped preceded Stopped and `set_connected [false]` succeeded.

## Reproduced differences

- **Early stop.** Send stop_capture immediately after guide returns 0. Both calls succeeded and the app returned to Stopped without the failed SettleDone produced by Session. Driver::publish returned early without a star measurement. A first-frame failure follows the same code path.
- **Stop during a pulse.** After step 2, poll the ledger every 10 ms and send stop_capture on its first nonempty row. The first incorrect event was Settling after SettleDone (status 1), before GuidingStopped. Pending progress must precede completion. Only the correction requires pulse confirmation.
- **RPC validation.** After connecting, get_connected for rotator returned true although the rig has only camera and telescope. A one-item batch containing get_connected returned false for the connected pair. Reject unsupported requests or give consistent results. A stop_capture with scalar params false returned 0 and stopped acquisition. The existing RPC validator requires error −32602 before any state change.

## Additional inspection

The simulator identity check also admits the stock 8 × 6 fake. The driver passed every frame to a fixed 33 × 33 JPEG and FITS encoder. Reject mismatched dimensions before publishing. During shutdown, client handles could keep the driver active through the socket drain. Check cancellation independently of client lifetimes.

This review used only local simulator executables and project artifacts. Workspace gates and coverage belong to the implementation handoff. Reassess the corrected paths with regression tests before accepting them.

## Reassessment after corrections

2027-01-01 · Codex alpha_review · **Pass for the fixed ALPHA-001 loopback profile.** Reviewed the updated working tree including the driver join and client shutdown. The focused command `cargo test --locked --offline -p guider-daemon -p guider-protocol --test bridge` passed all six [daemon tests](../crates/guider-daemon/tests/bridge.rs) and one [protocol test](../crates/guider-protocol/tests/bridge.rs). These include rejection and rollback for 8 × 6 geometry, first capture failure, and a check that shutdown aborts the exposure.

I reran four independent TCP scenarios against the updated debug daemon with the same staged Bridge fakes.

- Normal guide and dither both settled successfully in two frames each. Frame 4 reported West 250 ms. Stopping immediately after the second settle left one matching ledger row. Pulse count varies with stop timing.
- Rotator returned false, a batch returned −32600 and scalar stop params returned −32602. A valid immediate stop then emitted one failed SettleDone with zero frames and zero drops. The state was Stopped and the ledger empty.
- Stopping at the first ledger row produced SettleBegin, Settling, failed SettleDone, GuidingStopped and Stopped in order. The accepted pulse had no confirmed GuideStep.
- With the RPC socket still open, I sent SIGINT 400 ms after guide acknowledgment. The daemon exited successfully. Independent HTTP reads of `/api/v1/{camera,telescope}/0/connected` on the respective fake ports both returned false with ErrorNumber 0. The ledger was empty.

These checks close the initial findings for the stated simulator case. They do not establish physical correction, shutdown during a hung network call, or general equipment recovery.
