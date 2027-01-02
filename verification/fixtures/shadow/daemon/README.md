# SHADOW-007 · Disposable daemon observation trial

Use a local Git mirror of [the pinned fork](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e) in target/fork.git, the fork's Linux build dependencies including system GoogleTest, Ninja, Python with NumPy, and a little-endian Linux x86-64 host. These commands create isolated test outputs under target. No installer or service is used.

```sh
set -e
export PYTHONPATH="$PWD/scripts${PYTHONPATH:+:$PYTHONPATH}"
export CARGO_NET_OFFLINE=true
export GUIDER_CPP="$PWD/target/fork.git"
probe=verification/fixtures/shadow/daemon
mkdir -p target
uv venv target/daemon-venv
uv pip install --python target/daemon-venv/bin/python numpy==2.6.0
python3 "$probe/build.py" >target/shadow-build.log 2>&1
build=$(tail -1 target/shadow-build.log)
target/daemon-venv/bin/python "$probe/trial.py" "$build" >target/shadow-run.log 2>&1
trial=$(head -1 target/shadow-run.log)
python3 "$probe/inspect_trace.py" "$trial"
SHADOW_TRIAL_DIR="$trial" python3 scripts/ignored_test.py guider-shadow daemon fresh_daemon
```

## What the trial measures

The [builder](build.py) exports the pinned revision to a new directory. It adds a [test probe](probe.h) at exposure completion just before the guider takes ownership, at the output of the two guide algorithms, after axis policy and at each terminal return. The capture and worker threads have separate preallocated arrays. Each holds at most 24 records. The producer publishes into a preallocated mapping without waiting for a consumer. Backing storage and page scheduling can still affect timing. At normal process exit it also writes a separate trace for comparison. A killed daemon can lose the shutdown trace. Keep this experiment on one simulated mount with one worker and one uninterrupted guiding epoch.

The [trial](trial.py) uses a disposable home, ephemeral ports and the fork's fake camera, telescope and calibration scenario. The [local guard](local.c) confines the daemon's IPv4 listeners to loopback and permits connect only to the chosen fake. The observer never contacts that socket. Initial testing without NumPy produced no frames. Use the virtual environment shown above. After calibration and settling, the test displaces the fake field by (+1.3, −0.6) pixels and requests six more guide steps.

The [trace check](inspect_trace.py) requires matching frame sequences, increasing image IDs, 640 × 480 pixels, ordered monotonic timestamps and successful moves. It compares signed limited commands to GuideStep and checks the corresponding nonzero commands against the tail of the fake telescope's pulse ledger. Earlier ledger entries include calibration. Keep the generated images, full logs and paths local.

The [Rust comparison](../../../../crates/guider-shadow/tests/daemon.rs) checks primary detection from pixels in a search around the previous star. It infers the fixed lock from the initial C++ star and camera offset. It recomputes later offsets from the Rust positions, applies the measured calibration, runs Hysteresis (0.70 aggression, 0.10 history, 0.20 px minimum) and ResistSwitch (0.20 px minimum, full aggression, fast switching) and plans Auto pulses capped at 2500 ms. Compare floating-point outputs within 10⁻¹² px as in the [session oracle](../../session/oracle.md) and require exact signed integer requests and durations. This fixed-lock result does not establish multi-star refinement or independent calibration accuracy.


## Recorded trial

The December 31 [review](../../../shadow-daemon-review.md) checked 14 consecutive frames and the four guiding pulses in the fake telescope ledger. The first command was South 746 ms. After the injected displacement the mount received West 421 ms and South 316 ms at frame 9, then West 184 ms at frame 10. No other guiding commands occurred. The maximum pixel copy took 295518 ns. The longest interval from sampling to the RA policy decision was 747936 ns. These are observations of one instrumented run, with no uninstrumented timing control.

The [saved rows](moves.csv) include only generated numerical measurements. Each row holds frame number, controller RA and Dec output (px), RA and Dec angles (rad), axis rates (px/ms), requested RA and Dec (ms), limited RA and Dec (ms), primary x and y (px), camera offset (px) and mount offset (px). Positive pulses mean West and South. The workspace test starts from saved centroids. The fresh trial repeats detection from all 8601600 image bytes. The negative control reverses frame 9's requested RA and must fail at that exact frame.

Do not install this build on a working rig. The original trial tested export after shutdown. The follow-up below exercises a live subscriber in the same limited setting. A field recorder still needs session boundaries, stable frame identities across resets, explicit cancellation and loss records, clock alignment, bounded delivery and failure testing under realistic loads.


## Connected reader trial

Use the same build as above. Keep the first run as the control and add a second with the subscriber. The new mapping requires a fresh build after the original offline trial.

```sh
target/daemon-venv/bin/python "$probe/trial.py" "$build" --live >target/shadow-live.log 2>&1
live=$(head -1 target/shadow-live.log)
python3 "$probe/compare.py" "$trial" "$live"
```

On Linux x86-64, both trials reserve the same 24 immutable image and decision slots. Only the reader run maps the producer's output into a second process. The [reader](reader.cpp) receives a read-only descriptor on stdin and checks the release-published count before copying a completed pair. The daemon has no subscriber registration, acknowledgment, retry or reader-side lock to wait for. A stall in the output file can block the reader itself. No slots are recycled during this experiment.

The trial suspends the reader before shifting the field. The daemon must issue two more GuideStep events while the reader's output size stays constant. The test kills that reader, waits for one more guide step, then restarts from slot zero. The new reader must deliver the entire bounded run before the test stops guiding. The [comparison](compare.py) checks each delivered pair byte for byte against the shutdown snapshot, compares requested and limited commands across runs and repeats the Rust calculation on both sets of images.

The subscriber copies records live. Rust compares the recordings afterward. Both runs include instrumentation. Their timing comparison can reveal a large reader stall but cannot isolate the total instrumentation cost or prove a worst-case bound. The data path assumes one successful frame per decision, one worker and no resets. Do not use it for losses, overlapping requests, failed or skipped axes, multiple epochs or sustained imaging.

## Concurrent Rust trial

The optional observer run requires the [isolation prerequisites](../README.md#shadow-006--isolation-and-restart). Use the previous control directory and the new observer run in the comparison. Keep the paths private. Only use the generated test directories from this build.

```sh
python3 "$probe/test_ack.py"
target/daemon-venv/bin/python "$probe/trial.py" "$build" --observer >target/shadow-rust.log
observer=$(head -1 target/shadow-rust.log)
python3 "$probe/compare.py" "$trial" "$observer"
```

Here the trusted reader feeds a dedicated pipe and archives the same records. The [confined Rust trial binary](../../../../crates/guider-shadow/examples/daemon_probe.rs) reads the generated binary pairs and emits a match line only after the [common checker](../../../../crates/guider-shadow/tests/support/mod.rs) verifies the image and all decision stages. The harness requires those lines before injecting the shift. Each complete line has a five-second deadline. Run with Python assertions enabled. Only the test harness reads these messages. The guider never waits for them. A mismatch terminates the Rust trial process. Its input assumes this exact test format and bounded trusted data.

The harness suspends Rust while applying the shift. The pipe can block the reader, while the producer keeps its own mapping. After two more steps the harness kills Rust, waits for the pipe writer to exit, and lets the daemon produce another step. A fresh pair of processes resumes from the beginning, replaying controller state before processing new frames. All frames must be acknowledged before stopping guiding. The comparison changes only the sign of frame 9's RA request in memory and requires the confined process to stop after eight matches.

The seccomp filter applies to Rust in this trial. The reader, simulator and orchestrator are separate trusted processes and run outside it. The trial tests a passive observer of completed decisions. It cannot establish how a mount would move under Rust control, or whether an alternate controller would have responded faster.

The December 31 rerun after tightening the acknowledgement deadline matched all 14 images and decisions, including four nonzero guiding pulses. Rust acknowledged eight frames before suspension and all 14 after restart. The reversed request failed on frame 9 in replay. The [independent review](../../../shadow-concurrent-review.md) covers the preceding pair and the focused harness tests.
