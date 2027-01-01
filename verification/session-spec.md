# SESSION-001 independent reference contract

2026-12-31 · Codex session_spec · [Fork c6a483dc](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src) · [Fork issues](fork-issues.md)

**Preserve the following bounded sequences.** These are upstream expectations for synthetic replay. Rust comparison, recorded sessions and Phase 6 exit remain open. The probes address session decisions with a fake camera, one primary mount, a selected star where indicated, no adaptive optics and no predictive motion. Inject each input in order. Times are monotonic ms relative to each probe. Compare event order, counts, pulse durations and decisions exactly. The pixel values below are exactly representable, with no image processing or random sampling. Settle error is the controller's reported distance, independent of instantaneous correction demand.

## Ordered probes

1. **Guide and calibration.** From stopped, request forced recalibration at 0. Reset the guider, force full frame, reset auto exposure and start capture. Auto-select on frame 1000, confirm selection on frame 2000, clear the old calibration and start the walk. A transient timeout after a completed calibration pulse repeats only the exposure. No second pulse, synthetic star loss or settle progress. Keep waiting on an incomplete calibration report. On the successful final frame enter guiding, emit guiding start and begin settling. The next frame is the first settle sample and first opportunity for normal correction. A failed calibration must never enter guiding. Stopping during the walk reports calibration failure and ends the active request once with zero settle frames. With a selected star and valid calibration skip the walk. A fresh guide request while already guiding and idle begins settling immediately. Refuse concurrent guide or dither without disturbing the outstanding request. See `guider_state_machine.cpp`, `phdcontrol.cpp` and `tests/guiding/test_phd_controller.cpp`.
2. **Two kinds of loss.** Begin settling at 0 with 1.5 px tolerance, 2 s continuous time, 3 s timeout and frame limit 100. Locked at 1.5 px at 1000 starts the run. A transient failed capture at 2000 emits StarLost, then settling with lock false and 1000 ms in range, then schedules a new exposure. Preserve the lock position and issue no move. Locked at 0.5 px at 3000 completes successfully at the timeout boundary with counts (total 3, dropped 1). Repeat with a measured lost star at 2000. This resets the run, so 3000 times out with the same counts. Emit one SettleDone and no progress event on the terminal sample. Loss by itself leaves guiding active. A dropped exposure at 3000 instead of the final good sample times out even if the elapsed run is long enough. These timed probes exclude the independent frame-count shortcut, which wins even on a dropped frame. See `settle_frame.cpp`, `settle_tracker.cpp`, `myframe_events.cpp` and `guider_state_machine.cpp`.
3. **Retry budget.** Feed three consecutive transport timeouts while connected, continuously guiding, with no reconnect. Retry the first two, take the terminal failure path on the third. Repeat with a good frame between the second and third to restore the budget. A reconnect after retries refills once per streak. Do not retry a single exposure, a stop, a disconnected camera, a nontransient failure or a merely calibrated state. The eligible codes in `capture_failure.cpp` are Alpaca 1280 and transport 28, 52, 56 and 18. Equipment reconnect decisions occur separately.
4. **Pause and resume.** While guiding, pause corrections, then feed a good frame. Looping continues without a normal correction. Both pause and measured star loss allow a deduced move hook. Resume clears algorithm history. In a separate run request full pause with a continuing exposure outstanding. Ignore its completion and schedule none until resume, then schedule exactly once. For #370 change the input to a single exposure or request stop with an exposure outstanding and then fully pause. Process the terminal frame. A successful single frame emits SingleFrameComplete before LoopingExposuresStopped. A stop emits LoopingExposuresStopped without another exposure. A cut-short terminal frame cannot trigger retry or clear the pause. See `guider.cpp`, `myframe.cpp` and `myframe_events.cpp`. The terminal callback ordering is a source review, outside the unit binaries below.
5. **Dither.** While guiding with no request active, inject a mount delta (+2,+1) px, identity transform, lock (9,5) px and valid coordinates in [0,10) on each axis. Reject (11,6), accept (7,6), report the applied (−2,+1) before SettleBegin. Zero displacement can start a settle without fast recenter. Refused dither emits no settle events. With a timed two-axis dither on a North-only scope temporarily enable Auto after SettleBegin and restore North before SettleDone on success, timeout or abort. See `ChooseDitherDelta`, `PlanFastRecenter`, `MyFrame::Dither` and `PhdController::Dither`.
6. **Delayed completion and stop.** Inject a two-axis plan at 0, RA 100 ms then Dec 50 ms. A successful RA completion at 150 permits Dec. A failed, timed-out or abandoned RA request suppresses Dec (#294). In a separate run request stop at 50 with RA outstanding and no exposure pending. Cancel pending work. On a late aborted move result at 150 log the final guide step before GuidingStopped. Do not send Dec or infer physical motion from acknowledgement. LoopingExposuresStopped can precede the deferred GuidingStopped. An active settle ends once even if both stop paths abort it. For #369 perturb wall time by an hour either way while holding monotonic time fixed. A 100 ms pulse with 40 ms elapsed still has 70 ms to first poll including margin. Its request timeout is 15000 ms. See `guide_move_plan.cpp`, `pulse_wait.cpp`, `StopGuiding`, `FinishStop` and `OnMoveComplete`. Transport cancellation latency remains unmeasured.

## Evidence and reproduction

All seven upstream binaries passed, 286 tests in order (39, 39, 35, 28, 109, 12, 24). The state parity suite includes seeds 1–3500 for operations and 1–20000 for movement. This is component evidence. The combined probes above require separate session tests. The workspace baseline `python3 scripts/check.py` passed including the known historical GA-001 timeout. No production or test files changed for this review.

Run in Bash from the Rust project root with the local fork mirror and GoogleTest installed.

```bash
set -eu
srcdir=$(mktemp -d)
git --git-dir=target/fork.git archive c6a483dcfeceb6f2a3ebb637c4a261530a821b4e src tests | tar -x -C "$srcdir"
cd "$srcdir"
out=$(mktemp -d)
run_suite() {
  suite=$1
  shift
  timeout 90 c++ -std=c++20 -Itests/include -Isrc -include tests/include/phd.h "$@" -lgtest_main -lgtest -pthread -o "$out/$suite"
  timeout 20 "$out/$suite" --gtest_brief=1
}
run_suite control -include tests/guiding/phdcontrol_shim.h tests/guiding/test_phd_controller.cpp src/{phdcontrol,settle_tracker,settle_frame,monotonic_timers}.cpp
run_suite state -DNDEBUG -Itests/guiding tests/guiding/test_guider_state_machine{,_parity}.cpp tests/guiding/legacy/guider_sm_legacy.cpp src/{guider_state_machine,guide_move_plan}.cpp
run_suite capture tests/capture/test_capture_failure.cpp src/{capture_failure,alpaca_errors,json_parser}.cpp
run_suite settle tests/guiding/test_settle_{frame,tracker}.cpp src/{settle_frame,settle_tracker,monotonic_timers}.cpp
run_suite move tests/guiding/test_guide_move_plan.cpp src/guide_move_plan.cpp
run_suite waits tests/equipment/test_pulse_wait.cpp src/pulse_wait.cpp
run_suite clock tests/guiding/test_monotonic_timers.cpp src/monotonic_timers.cpp
```

Negative control in the same shell, expected to exit nonzero. The first difference was the second frame in `ADroppedFrameMidRunKeepsTheRun`, actual prior-in-range true against the deliberately false expectation. Eight other tests passed.

```bash
sed '138s/EXPECT_TRUE/EXPECT_FALSE/' tests/guiding/test_settle_frame.cpp > "$out/negative.cpp"
run_suite negative "$out/negative.cpp" src/settle_frame.cpp
```
