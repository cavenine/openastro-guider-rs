# TRIAL-001 independent review · 2027-01-01

**Pass for cooperative cancellation on loopback.** Reviewed base `d44caff` with candidate blobs `8253d9e` (gear.rs) and `caa39d6` (device.rs). No hardware was used. Phase 11 still requires supervised imaging sessions.

The [clock contract](../crates/guider-equipment/src/lib.rs) requires cancellation checks even for zero waits. The [worker contract](../crates/guider-session/src/equipment.rs) requires a terminal input even after stop. I checked exact request sequences and event results because the fake clock and inputs are deterministic.

- After connection, cancel after 0, 1, 2 or 3 successful reads from the ordered list `canpulseguide`, `slewing`, `ispulseguiding`. Each run logged exactly that prefix, returned `Refused` and sent no pulse. On the base revision, the first difference by inspection is a `canpulseguide` GET when zero reads are expected.
- Moving the star from (16,16) to (17,17) pixels produced request 3 for 250 ms west. Cancellation at dispatch yielded no mount traffic. Setting cancellation 100 ms after dispatch yielded one pulse PUT, no follow-up poll and `Unknown`. In both cases the session processed stop before the held completion, rejected immediate restart, emitted StepDone then GuidingStopped, ignored duplicate completion and restarted with capture 4 for 1000 ms. Replaying request 3 dispatched nothing.

The test injects cancellation directly through the clock. It does not exercise concurrent delivery from an operator interface. The fake advances through the full wait before checking cancellation. No latency bound follows. A stop can race the last check before dispatch, and a blocking HTTP request can finish after stop. An uncertain pulse may still be moving the mount when the session accepts a fresh capture. Physical cessation remains unverified.

## Reproduction

Four tests passed in the first run and three in the second. No failures occurred.

```sh
cargo test --locked -p guider-alpaca --test device --offline stop
cargo test --locked -p guider-alpaca --test device --offline -- --exact pulse_order refuse_before_moving uncertain_delivery
```
