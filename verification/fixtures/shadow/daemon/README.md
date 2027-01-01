# SHADOW-007 · Disposable daemon observation trial

Use a local Git mirror of [the pinned fork](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e) in target/fork.git, the fork's Linux build dependencies, Ninja, Python with NumPy, and a little-endian Linux x86-64 host. These commands create isolated test outputs under target. No installer or service is used.

```sh
set -e
probe=verification/fixtures/shadow/daemon
mkdir -p target
uv venv target/daemon-venv
uv pip install --python target/daemon-venv/bin/python numpy==2.6.0
python3 "$probe/build.py" >target/shadow-build.log 2>&1
build=$(tail -1 target/shadow-build.log)
target/daemon-venv/bin/python "$probe/trial.py" "$build" >target/shadow-run.log 2>&1
trial=$(head -1 target/shadow-run.log)
python3 "$probe/inspect_trace.py" "$trial"
SHADOW_TRIAL_DIR="$trial" cargo test --locked -p guider-shadow --test daemon -- --ignored
```

## What the trial measures

The [builder](build.py) exports the pinned revision to a new directory. It adds a [test probe](probe.h) at exposure completion just before the guider takes ownership, at the output of the two guide algorithms, after axis policy and at each terminal return. The capture and worker threads have separate preallocated arrays. Each holds at most 24 records. There is no consumer or file I/O on either critical path. The daemon dumps this synthetic run at normal process exit. A killed daemon can lose the entire recording. Keep this experiment on one simulated mount with one worker and one uninterrupted guiding epoch.

The [trial](trial.py) uses a disposable home, ephemeral ports and the fork's fake camera, telescope and calibration scenario. The [local guard](local.c) confines the daemon's IPv4 listeners to loopback and permits connect only to the chosen fake. The observer never contacts that socket. Initial testing without NumPy produced no frames. Use the virtual environment shown above. After calibration and settling, the test displaces the fake field by (+1.3, −0.6) pixels and requests six more guide steps.

The [trace check](inspect_trace.py) requires matching frame sequences, increasing image IDs, 640 × 480 pixels, ordered monotonic timestamps and successful moves. It compares signed limited commands to GuideStep and checks the corresponding nonzero commands against the tail of the fake telescope's pulse ledger. Earlier ledger entries include calibration. Keep the generated images, full logs and paths local.

The [Rust comparison](../../../../crates/guider-shadow/tests/daemon.rs) checks primary detection from pixels in a search around the previous star. It infers the fixed lock from the initial C++ star and camera offset. It recomputes later offsets from the Rust positions, applies the measured calibration, runs Hysteresis (0.70 aggression, 0.10 history, 0.20 px minimum) and ResistSwitch (0.20 px minimum, full aggression, fast switching) and plans Auto pulses capped at 2500 ms. Compare floating-point outputs within 10⁻¹² px as in the [session oracle](../../session/oracle.md) and require exact signed integer requests and durations. This fixed-lock result does not establish multi-star refinement or independent calibration accuracy.


## Recorded trial

The December 31 [review](../../../shadow-daemon-review.md) checked 14 consecutive frames and the four guiding pulses in the fake telescope ledger. The first command was South 746 ms. After the injected displacement the mount received West 421 ms and South 316 ms at frame 9, then West 184 ms at frame 10. No other guiding commands occurred. The maximum pixel copy took 295518 ns. The longest interval from sampling to the RA policy decision was 747936 ns. These are observations of one instrumented run, with no uninstrumented timing control.

The [saved rows](moves.csv) include only generated numerical measurements. Each row holds frame number, controller RA and Dec output (px), RA and Dec angles (rad), axis rates (px/ms), requested RA and Dec (ms), limited RA and Dec (ms), primary x and y (px), camera offset (px) and mount offset (px). Positive pulses mean West and South. The workspace test starts from saved centroids. The fresh trial repeats detection from all 8601600 image bytes. The negative control reverses frame 9's requested RA and must fail at that exact frame.

Do not install this build on a working rig. It is a short test of synchronized capture with export after shutdown. It has no live subscriber or general recording format. A field recorder still needs session boundaries, stable frame identities across resets, explicit cancellation and loss records, clock alignment, bounded delivery and failure testing under realistic loads.
