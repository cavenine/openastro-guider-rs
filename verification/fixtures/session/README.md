# Phase 6 · Session replay

[Source revision and open issues](../../fork-review.md) · [Session contract](../../session-spec.md) · [Pulse contract](../../session-pulses.md) · [Implementation review](../../session-review.md)

## Reproduce the comparisons

Run the following from the project root. The first three commands use the committed fixtures offline after Cargo dependencies are available.

```sh
cargo test --locked -p guider-core --test guidance
cargo test --locked -p guider-session --test session
cargo test --locked -p guider-recording --test timeline
```

For the two extra reference checks, set GUIDER_CPP to the absolute path of a Git checkout or bare mirror containing c6a483dcfeceb6f2a3ebb637c4a261530a821b4e.

```sh
python3 scripts/check.py --only session
python3 scripts/check.py --only rc51
```

## What each input can prove

| Input | Check |
|---|---|
| [Six generated frames](oracle.md) | The isolated C++ kernels determine centroid, signed mount residual, raw demand and limited duration. Rust compares all five detections and rejects the empty frame. |
| [Session timeline](timeline.csv) | The reviewed event and pulse rules determine expected outputs for 27 inputs. Every input and effect is ordered. The combined timeline is a synthetic specification, not a trace exported from the C++ daemon. |
| [Five RC51 logs](../../rc51-review.md) | The pinned source supplies 1,357 actual mount rows. Start at the logged mount offsets for the algorithm comparison. Start at the logged guide distances for the pulse comparison. No raw pixels or precise driver timings are present. |

## Timeline format

The [test reader](../../../crates/guider-recording/tests/timeline.rs) uses [Config::reference](../../../crates/guider-session/src/lib.rs) with 400 ms exposures, allowing for the 450 ms shortest capture interval. The profile selects Identity, a primary at (16,16), 1.5 px settle tolerance, a 2000 ms hold and a 3000 ms timeout. The [oracle](oracle.md) defines the rates, limits and camera geometry. Timestamps are injected monotonic milliseconds. No random generator or equipment is used.

- `f1` through `f6` identify rows of [frames.txt](frames.txt) in order. The timeline sets delivery time when a frame is reused. Frame 7 is a 33×33 black image with one 2500-count pixel at (17,16), the shifted lock. A frame completes the latest numbered capture. A `drop` with a number is a transient failure of that capture.
- `guide` starts with supplied calibration. `dither` applies (+1,0) mount pixels. `pause` holds capture, `resume` restarts, and `stop` cancels. `ok` with a number means terminal device success, never proof of physical motion. The last duplicate reply must emit nothing.
- The third column lists outputs in order. `c` and `cancel` carry request IDs. A compass direction with milliseconds and @ID requests a pulse. `plan` carries requested RA, Dec and then limited RA, Dec in signed ms. Positive means West and South. `tracking` and `dropped` give elapsed ms in range. `settled` gives frame count and dropped count. `done` represents an observed correction that dispatched a pulse. Immediate zero corrections have no pulse reply. Refused or unknown replies remain recorded inputs and never imply a delivered correction.
- The [recorder](../../../crates/guider-recording/src/lib.rs) keeps full frames, inputs, configuration and ordered outputs in memory. Playback recomputes all outputs, including intermediate mount vectors, with no device connection. On the first mismatch it returns zero-based input and output indices, time and both values. The tests remove, replace and append effects. [Negative controls](../../../scripts/check_negative.py) also change W100 to W101 at 2000 ms in a disposable workspace.

## Boundaries for the next phase

The adapter must serialize replies, preserve IDs and eventually deliver a terminal result for each request, even after cancellation. Acknowledgement alone cannot release Dec. Stop waits for an outstanding reply before final notification. The guider deliberately issues one operation at a time. Transport deadlines, overlapping exposures, reconnect policy and physical delivery require equipment tests. Calibrations run from a supplied seed with both axes enabled. Ordered calibration progress reporting, automatic selection, AO and fast recenter remain separate work.

Only timed settling is enabled. A transient drop keeps elapsed in-range time. A measured loss breaks it. The local pre-guiding missing-star deadline uses the configured settle timeout measured from the first missing observation. The replay resets controller memory after a 5000 ms gap and on interruption. That interval is a fixture setting, not an on-sky recommendation. Predictive PEC remains disabled until the outstanding grid, subset and dither questions are resolved. GA-002 and IMG-004 remain prerequisites for integrating assistant recommendations and defect-map selection.
