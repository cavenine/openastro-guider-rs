# Phase 7 · Alpaca gear reference review

Codex alpaca_spec · 2026-12-31 · [Pinned C++ source c6a483dc](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src)

**Approve these bounded Preserve probes for simulation.** Rust verification remains pending. One pulse observation failure below needs a separate decision. Compare request order, counts, outcomes, event reasons and integer monotonic milliseconds exactly. Start each branch from a fresh fake. Record requested state, acknowledgments and observations separately. Replay a delayed reply after disconnect and a new request of the same type. Reject the old result without changing the new operation. This last identity check extends the reference to asynchronous adapters.

## Per-device connection (#84, #104)

Use selected camera, mount and rotator. In `gear_session.cpp` and `connect_request.cpp`, device names ignore case, omission defaults to all in `event_server.cpp`. Refusals below apply to changes. A per-device request already satisfied succeeds without another device call.

1. Connect camera only with the mount offline. Start looping. Fail a mount connect and deliver another camera frame. Camera stays connected and continues looping. Reject camera disconnect and all-device changes before any I/O.
2. While looping, let mount and rotator join and leave independently. For the rotator script GET connected false, PUT true accepted, GET false, GET true. Only the last read establishes connection. Repeat with all 100 reads false at 100 ms intervals. Expect failure. These are poll counts in `rotator_alpaca.cpp`, with transport time additional.
3. While calibrating or guiding, refuse changes to mount and rotator in either direction. Repeat while idle and allow changes.
4. In `connect_retry.cpp`, fail a wanted device at 0, 15000, 45000 ms with immediate responses. Check no early attempt one millisecond before each deadline and retry at 105000 ms. Separately disconnect by user request while still offline, then advance past the deadline. No retry. Unconfigured devices park.

## Capture reconnect (#243, #340)

Follow `camera_reconnect.h`, `myframe_events.cpp` and `equipment_manager.cpp`. Begin capture recovery with an accepted connection and no verdict. The first good frame sends EquipmentReconnected once, including during full pause. Branch before that frame.

- A single exposure or pending stop with an actual camera error (1280) sends EquipmentReconnectFailed with its reason. Keep the camera connected. The next good exposure sends one recovery, the following good exposure none.
- An interruption solely due to stop sends EquipmentReconnected for compatibility. It provides no frame evidence. Drop a failed guiding frame first, then interrupt the next frame. Expect failure with the dropped reason. Repeat the drop during full pause.
- A continuing loop with stale connected status and capture errors (1031) that reaches terminal first-frame failure sends EquipmentReconnectFailed, stops looping and disconnects for retry. No success while absent. A successful background retry reports recovery once and leaves capture stopped. Retry success or camera replacement clears any owed event.

## Mount (#294)

Use [the replay's W100 then S120](session-pulses.md). With connected, pulse-capable, idle and non-slewing state, expect telescope pulseguide direction 3 for 100 ms. After success only, direction 1 for 120 ms. East and North map to 2 and 0. Inject these independent outcomes from send time zero.

- PUT acknowledged at 10 ms. First ispulseguiding poll at 110 ms, true then false at 130 ms. Release Dec only on completion. A blocking PUT returning at 300 ms polls immediately. No physical displacement follows from either acknowledgment.
- For a still-busy mount, the timeout predicate is strict above max(duration, PUT elapsed) + 2000 ms. Check 2100 and 2101 ms for the fast call. The actual loop checks at 20 ms intervals and confirms busy again before failing.
- Reject the PUT, hold through 15000 ms, or stop during it. Each prevents Dec. Transport timeout and abandonment leave execution unknown. Stop skips the capability recheck. A late reply cannot release Dec. Repeat with a 6000 ms pulse to check the PUT timeout grows to 16000 ms. This bound excludes other GETs.

**Investigate failed status reads.** `scope_alpaca.cpp` lines 532–565 returns false on an ispulseguiding read error. Inject a transient GET failure after an accepted W100. The fork can consequently release Dec without observing idle. Proposed correction for review is to retain unknown status and withhold Dec. Test unsupported polling separately. The PUT timeout fix alone does not settle either behavior.

## Rotator (#346)

In `rotator_angle.cpp` and `calibration_adjust.cpp`, read mechanicalposition then reverse. Hold mechanical at 359° with reverse false and change logical position by 90° via sync. Expect no position read or calibration turn. Move mechanical to 1° and expect the short 2° arc. With reverse true throughout, 2° from calibration is tolerated and 3° invalidates calibration. Changing angle kind also invalidates it.

Fallback to sky position only for unsupported mechanicalposition (1024, 400, 404), or negative error with interface version 1 or 2. Repeat with version 3 and with a transport timeout. Both fail without a sky read. Unsupported reverse defaults false. A transient reverse failure invalidates the sample. Disconnected means no angle and no calls.

## Reproduction

From the project root in Bash with a local fork mirror, GoogleTest and libcurl, run the following. The extracted src and tests matched the pinned archive by content. All 217 tests in 24 suites passed. The curl tests use a loopback listener with their own scheduling bounds. The other tests exercise isolated helpers. Driver and event wiring above comes from inspection. No live hardware, full daemon replay, Rust parity or coverage measurement is claimed.

```bash
mkdir -p target/cpp4
git --git-dir="$GUIDER_CPP" archive c6a483dc src tests | tar -x -C target/cpp4
cd target/cpp4
work=$(mktemp -d)
g++ -std=c++17 -Itests/include -Isrc -include phd.h tests/{calibration/test_rotator_angle,capture/test_camera_reconnect,guiding/test_guide_move_plan,equipment/test_{pulse_wait,connect_retry,connect_request},alpaca/test_alpaca_request_limits}.cpp src/{alpaca_errors,rotator_angle,calibration_adjust,calibration_transform,guide_move_plan,pulse_wait,connect_retry,connect_request,alpaca_request_limits}.cpp -lgtest_main -lgtest -pthread -lcurl -o "$work/gear" &&
NO_PROXY='*' timeout 30 "$work/gear" --gtest_brief=1
```
