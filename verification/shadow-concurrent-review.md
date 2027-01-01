# SHADOW-007 concurrent Rust observer review

I reviewed the [trial](fixtures/shadow/daemon/trial.py), [probe](fixtures/shadow/daemon/probe.h), [reader](fixtures/shadow/daemon/reader.cpp), [launcher](fixtures/shadow/isolate.c), [Rust example](../crates/guider-shadow/examples/daemon_probe.rs), [shared checks](../crates/guider-shadow/tests/support/mod.rs) and [comparison](fixtures/shadow/daemon/compare.py). I read only synthetic outputs and did not launch the daemon.

## What an acknowledgement establishes

The worker publishes immutable slots after both axes finish. The C++ reader acquires the published count, reads a read-only mapping and streams pairs through a pipe. The reader can block on Rust. The worker never waits for either process. The archive follows the pipe write, so the archive alone cannot establish consumption. The harness checks numbered Rust acknowledgements separately.

The static PIE example measures each primary from the pixels, checks positions, camera and mount offsets and controller results to 10⁻¹² px per component, and checks both signed request and limited durations exactly. It uses C++ calibration and infers the fixed lock from the first C++ position and offset. It cannot independently verify acquisition, calibration estimation or changing locks. The example and offline test share the same checker. The last acknowledgement precedes the EOF check, so the replacement's successful exit matters.

The Linux x86-64 launcher closes higher descriptors, checks three FIFO descriptors, installs a default-deny seccomp filter, verifies socket and open failures and executes the observer with an empty environment. The supplied pipes leave Rust without a channel descriptor or equipment path. This assumes trusted binaries and pipe endpoints. The filter allows execve and does not confine the separate reader, daemon or Python harness.

## Limits of the test

I rechecked the harness fixes separately from the recorded run. The [acknowledgement reader](fixtures/shadow/daemon/ack.py) now applies one five-second deadline to each complete reply. All four [pipe tests](fixtures/shadow/daemon/test_ack.py) passed, covering adjacent replies, a stalled partial reply, wrong order and EOF. The trial now waits for the stop and final exits outside assertions and identifies the stopped observer in its log. I verified that `python3 -O` exits with status 1 before any work in the trial, comparison and trace inspector. I did not repeat the connected trial after these fixes. The comparison's sign change checks a pre-limit mismatch during replay, outside the connected run.

Both trials use instrumentation. The measured interval ends at the RA dispatch hook, before publication or Rust processing. This pair cannot isolate observer overhead, bound latency or measure how far Rust lagged. Restart rebuilds state from slot one in a 24-slot fixture with one worker. Losses, rollover, sustained overload, real devices and independent Rust control remain untested. Phase 10 remains open.

## Independent comparison

**Pass for the recorded synthetic pair.** I parsed both shutdown traces directly, joined each to its GuideStep events and checked the fake pulse histories and HTTP counts. The control was `trial-yiswmo8j` and the concurrent run was `trial-0k1ppquz`.

- All 14 pixel payloads (image IDs 56–69) and both axes' signed requests and limited durations matched across runs. Floating-point telemetry differed on every frame. Both axes reported success and no duration was clipped.
- The complete 52-entry pulse histories matched, including calibration. Guiding produced South 746 ms on frame 1, West 421 ms and South 316 ms on frame 9, then West 184 ms on frame 10.
- The log confirms acknowledgements through frame 8 and again through frame 14 after restart following frame 11. Despite the log wording “Reader stopped”, the harness targets Rust with SIGSTOP. The three pulses on frames 9–10 occurred during that stop. The first archive matched the first eight interleaved pairs exactly (4,918,114 bytes). The replacement matched all 14 (8,606,721 bytes), including the final byte and EOF. Both archives and the shutdown trace use the same C++ serializer.

| Run | Median copy (µs) | Max copy (µs) | Median ready to RA hook (µs) | Max ready to RA hook (µs) |
| --- | ---: | ---: | ---: | ---: |
| Control | 286.0 | 447.2 | 694.5 | 1090.9 |
| Concurrent | 314.0 | 464.4 | 697.8 | 902.3 |

During the stop the ready-to-RA intervals were 701.0 and 617.0 µs, compared with 698.4 and 593.9 µs on the same control frames.
