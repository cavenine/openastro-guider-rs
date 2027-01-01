# SHADOW-001 and SHADOW-002 · Observation boundary and capture

Run from the Rust root with GUIDER_CPP pointing at a Git checkout or bare mirror containing [c6a483dc](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src).

```sh
GUIDER_CPP="$PWD/target/fork.git" python3 verification/fixtures/shadow/capture.py
```

The [capture check](capture.py) builds the [isolated C++ harness](../../reference/session.cpp) and runs the [SESSION-001 schedule](../session/oracle.md) twice. The first run verifies the baseline. In the second, the guiding thread places each result and its own 1089 pixels into a [single-producer, single-consumer queue](../../reference/tap.h). The acquisition frame starts guiding without issuing a correction. The last frame has no detection. Every other signed pulse pair must equal the pinned baseline. The [exporter](../../reference/shadow.h) runs after the six decisions, with no reader during guiding. It models successful serial completions using the command durations. No live camera, mount, event server or C++ checkout changes are involved.

The [pressure probe](pressure.cpp) failed to compile before the tap existed. A stalled reader now leaves exactly eight accepted and 99992 rejected offers out of 100000 within a five-second process watchdog. With a concurrent consumer every accepted row must arrive intact, in order, including across slot reuse. The producer always does bounded work, copying a fixed observation or dropping it. It never waits for a consumer or writes to a socket or disk. This establishes independence from consumer progress for this harness. The copy still costs time. Neither the queue nor the exporter has been installed in the production daemon.

## File contract

The last output line gives a new mode-0600 NDJSON path under ignored verification/replay/local. Keep observations local. The synthetic profile fixes Identity, a 33 × 33 frame, seed and initial lock (16,16), radius 4, 1000 ms exposure, orthogonal calibration in radians, positive px/ms rates and RA/Dec caps of 300/250 ms. Remaining settings follow Config::reference. The first record names the format and profile and repeats these geometry and calibration values.

Frame numbers start at one and never reset within a file. Time is monotonic milliseconds from session start. Pixels are unsigned 16-bit counts in row order. The centroid is local x,y in pixels or null on loss. Signed integer pulse durations use positive West and South. Completion timestamps are absolute, with null for an idle axis. A terminal count distinguishes clean completion from silent tail loss. Missing rows, unsupported configuration, incomplete moves or truncated input invalidate the comparison. Real capture will need explicit equipment results, input transitions and configuration changes before accepting other session types.
