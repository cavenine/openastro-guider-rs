# TRIAL-002 independent review · 2027-01-01

**Pass for the loopback rehearsal.** Reviewed base `9d4bbcf` with [device.rs](../crates/guider-alpaca/tests/device.rs) blob `78be4e6`. Both fake servers bind to 127.0.0.1. No physical equipment was used.

## Expected and observed

I used the [session oracle](fixtures/session/oracle.md), [measured loss rule](session-spec.md) and [worker recovery review](phase7-review.md). The test uses a deterministic clock and exact integer decisions. No statistical tolerance applies.

1. Start Guide with a 2500-count pixel at (16,16) on a black 33×33 sensor. The first capture selects the star. The next two complete settling with no drops. Each 1000 ms exposure advances fake time by 900 ms plus a 20 ms poll because the fake is immediately ready. The 920 ms sample spacing exceeds the 900 ms hold.
2. Shift the lock by (−1,0) px before dispatching capture 4. Expect Dithered then SettleBegin. The stationary star is +1 px in RA, within the 1.5 px radius. Dividing by 0.004 px/ms gives 250 ms West below the 300 ms cap. Zero Dec needs no pulse. The mount log matched three readiness reads, one pulse PUT with direction 3 and duration 250 ms, then one busy read. StepDone(Observed) preceded capture 6.
3. Blank capture 6 gives StarLost and resets the hold. The camera width changes from 5 to 33 for capture 7. Place the pixel at (15,16) for captures 7 and 8. Expect Recovered and zero elapsed hold, then success with four samples and one drop. The derived sample times after dither are 920, 2100, 3020 and 3940 ms including a 260 ms pulse wait. Completion precedes the 6000 ms timeout. Stop cancels capture 9 before camera traffic and LoopStopped precedes GuidingStopped. All checked outcomes matched.

The recovered position lies inside the old crop. The separate outside-crop test covers that distinction. The scene change is scripted and the mount reports idle. Neither physical displacement nor real exposure timing follows. The test checks selected events and camera widths, leaving full event traces and both ROI dimensions outside its assertions. Stop uses direct clock cancellation. Supervised imaging remains open.

## Reproduction

The focused test passed alone and all four checks passed together.

```sh
cargo test --locked -p guider-alpaca --test device --offline -- --exact supervised_dither_recovery
cargo test --locked -p guider-alpaca --test device --offline -- --exact sensor_coordinates pulse_order reacquire_outside_crop supervised_dither_recovery
```
