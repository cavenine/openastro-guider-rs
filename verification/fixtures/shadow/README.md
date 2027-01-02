# SHADOW-001 and SHADOW-002 · Observation boundary and capture

Run from the Rust root with GUIDER_CPP pointing at a Git checkout or bare mirror containing [c6a483dc](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src).

```sh
GUIDER_CPP="$PWD/target/fork.git" PYTHONPATH="$PWD/scripts" python3 verification/fixtures/shadow/capture.py
```

The [capture check](capture.py) builds the [isolated C++ harness](../../reference/session.cpp) and runs the [SESSION-001 schedule](../session/oracle.md) twice. The first run verifies the baseline. In the second, the guiding thread places each result and its own 1089 pixels into a [single-producer, single-consumer queue](../../reference/tap.h). The acquisition frame starts guiding without issuing a correction. The last frame has no detection. Every other signed pulse pair must equal the pinned baseline. The [exporter](../../reference/shadow.h) runs after the six decisions, with no reader during guiding. It models successful serial completions using the command durations. No live camera, mount, event server or C++ checkout changes are involved.

The [pressure probe](pressure.cpp) failed to compile before the tap existed. A stalled reader now leaves exactly eight accepted and 99992 rejected offers out of 100000 within a five-second process watchdog. With a concurrent consumer every accepted row must arrive intact, in order, including across slot reuse. The producer always does bounded work, copying a fixed observation or dropping it. It never waits for a consumer or writes to a socket or disk. This establishes independence from consumer progress for this harness. The copy still costs time. Neither the queue nor the exporter has been installed in the production daemon.

## File contract

The last output line gives a new mode-0600 NDJSON path under ignored verification/replay/local. Keep observations local. The synthetic profile fixes Identity, a 33 × 33 frame, seed and initial lock (16,16), radius 4, 1000 ms exposure, orthogonal calibration in radians, positive px/ms rates and RA/Dec caps of 300/250 ms. Remaining settings follow Config::reference. The first record names the format and profile and repeats these geometry and calibration values.

Frame numbers start at one and never reset within a file. Time is monotonic milliseconds from session start. Pixels are unsigned 16-bit counts in row order. The centroid is local x,y in pixels or null on loss. Signed integer pulse durations use positive West and South. Completion timestamps are absolute, with null for an idle axis. A terminal count distinguishes clean completion from silent tail loss. Missing rows, unsupported configuration, incomplete moves or truncated input invalidate the comparison. Real capture will need explicit equipment results, input transitions and configuration changes before accepting other session types.

## SHADOW-003–005 · Replay and first divergence

```sh
cargo test --locked -p guider-shadow
cargo run --locked -p guider-shadow < verification/fixtures/shadow/session.ndjson
```

The first attempt found no guider-shadow package. The [observer](../../../crates/guider-shadow/src/main.rs) now consumes a recording from standard input. It produces a single JSON verdict on standard output. The [six-frame example](session.ndjson) matched five detections, one lost frame and eight pulses. The reported maximum in nanoseconds times only the Rust image step. Processing has no equipment side effects. Build this package separately so the session worker feature stays off.

Require exact signed requests before limiting and exact emitted direction and duration after limiting. Require the SESSION-001 centroid tolerance of 10⁻¹² px per axis. Null denotes loss. A difference reports the first frame, time, field, expected value and observed Rust value. Missing or ambiguous evidence returns incomplete. Both exit unsuccessfully. Keep the prefix through that frame to explain the divergence. Do not send private pixels to a shared issue tracker.

The reader accepts JSON objects terminated by LF up to 8192 bytes each. SESSION-001 has exactly six known timestamps. Its final blank at 9000 ms arrives 450 ms after the simulated last completion. That fixture cannot establish exposure scheduling. The [first review](../../shadow-review.md) exposed false matches for ambiguous and shortened inputs. The [regressions](../../../crates/guider-shadow/tests/observer.rs) now challenge duplicate settings, malformed records, wrong sequence or time, shifted centroid, reversed direction and missing completion. The negative control changes the frame 4 request from 500 to 300 ms while leaving the limited pulse unchanged.

## SHADOW-006 · Isolation and restart

On x86-64 Linux with a C++17 compiler, libseccomp development files and the pinned mirror, run the following checks.

```sh
rustup target add x86_64-unknown-linux-musl
GUIDER_CPP="$PWD/target/fork.git" python3 scripts/check.py --only shadow
```

The [trial](check.py) builds the observer separately with no equipment worker or transport dependencies. The [test launcher](isolate.c) checks the supplied pipes, closes higher descriptors and installs a syscall allowlist before executing the static binary. It tests that creating a socket and opening a file both fail. Trust the binary and the dedicated pipes supplied by this harness. Running the executable directly omits the OS filter.

Each header declares a positive frame count. The Identity profile uses the same settings as SESSION-001 with variable cadence. Require at least one full exposure after the previous completion and at least the pulse duration between command and completion. The [independent recheck](../../shadow-offline-review.md) matched all 120 generated frames and 204 pulses with two losses. The C++ kernels use frame indices and pixels. The trial synthesizes ready times and adds 50 ms overhead per pulse to the Rust timeline. This case never clips a pulse. The six-frame case independently checks requests and clipping.

A separate stalled reader was killed during the trial. A restarted process rejected a partial file and matched a full capture. The workspace gate checks queue pressure and dependencies. The Linux wrapper and live compilation of the pinned C++ kernels are local checks. Production dispatch timing and connected reader failure remain outstanding.
