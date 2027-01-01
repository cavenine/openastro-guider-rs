# SIM-001 and SIM-002 · Closed-loop Identity guiding

December 31, 2026 · [Independent limits](../../sim-spec-review.md) committed in dbbeba4 before running the comparison · [C++ fork c6a483dc](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src)

## Reproduce

Run from the project root. Set GUIDER_CPP to an existing checkout or bare mirror containing the pin. The live comparison reads Git objects and builds an isolated driver with C++17. No hardware, network, user profile or UI participates.

```sh
cargo test --locked -p guider-simulator
GUIDER_CPP="$PWD/target/fork.git" python3 verification/fixtures/session/check.py
GUIDER_CPP="$PWD/target/fork.git" python3 verification/fixtures/simulation/check.py
python3 scripts/check_negative.py
```

The initial plant test failed because Mount was missing. The live check first failed because no feedback test existed. The [plant tests](../../../crates/guider-simulator/tests/plant.rs) now check signed displacement, independence, backlash across pulses, stiction, blank frames, repeatability and sensor edges. The [comparison](../../../crates/guider-simulator/tests/feedback.rs) runs each engine with its own fresh [mount](../../../crates/guider-simulator/src/lib.rs) and sensor. A pulse affects only that engine's next frame. Neither engine reads the expected trace to make decisions.

The [C++ driver](../../reference/session.cpp) uses the fork's star finder, calibration transform, Identity and pulse planners. It uses the same lock acquisition convention as Rust on cycle zero. The Rust path drives the session via actual capture and pulse completion events. Both use the [fixed calibration](../session/oracle.md). Calibration success is tested separately in [Phase 5](../calibration/README.md). C++ searches around the lock and Rust tracks the previous detection. The small excursions keep this single star in both search windows.

The [frozen trace](pulses.csv) was captured exclusively from the C++ trajectory. Each row contains seed, zero-based cycle, signed RA ms and signed Dec ms. West and South are positive. Require integer equality. The regular workspace test compares all 960 Rust outputs to the frozen rows. The [release check](check.py) runs both trajectories anew, checks individual envelopes and requires exact agreement on requested limited pulses and true field at each cycle. Equal pulses applied to the same deterministic model must give identical fields.

## Experiment

Eight fixed noise seeds exercise 120 frames apiece. Each represents four minutes at two seconds per cycle. At each one-second exposure midpoint the sensor samples the true target residual with bounded ±0.04 px seeing per axis. It distributes 40000 counts by bilinear weights across four neighbors, perturbs each by up to two counts, rounds and clips to u16. The stream starts at seed + 2654435769 × cycle modulo 2³² and advances by 1664525 × state + 1013904223 modulo 2³². The first two draws perturb x and y. Four more perturb counts in row order. These are deterministic test vectors, not independent samples of atmospheric turbulence.

The [reviewed schedule](../../sim-spec-review.md) adds sinusoidal RA error, linear RA and Dec drift, wind on cycles 20–22 and a target displacement from cycle 60. The step models dither recovery without issuing a client dither command. No motion occurs for the acknowledged commands on cycle 35. Blanks on cycles 80–81 suppress pulses. Dec reversals start 12 ms of slack consumed across commands. Both axes lose residual pulses shorter than 4 ms. All movement completes before the next exposure. This discrete model omits within-exposure blur and continuous equipment dynamics.

## Results

Both engines produced the following true field errors in pixels, including blank frames. Measured RMS uses only the 118 visible centroids. Its difference from true RMS illustrates why feedback is scored against field position.

| Seed | RA RMS | Dec RMS | Radial RMS | Peak | Measured RMS |
|---:|---:|---:|---:|---:|---:|
| 7 | 0.099137 | 0.070651 | 0.121736 | 0.742765 | 0.116252 |
| 11 | 0.099125 | 0.067612 | 0.119989 | 0.722496 | 0.115953 |
| 43 | 0.098780 | 0.069671 | 0.120878 | 0.729603 | 0.117450 |
| 97 | 0.098802 | 0.067307 | 0.119550 | 0.712879 | 0.116493 |
| 313 | 0.096944 | 0.070400 | 0.119810 | 0.734087 | 0.117270 |
| 1009 | 0.088935 | 0.070568 | 0.113531 | 0.762213 | 0.117215 |
| 2026 | 0.090463 | 0.067216 | 0.112701 | 0.731274 | 0.112160 |
| 65537 | 0.088421 | 0.069193 | 0.112276 | 0.740435 | 0.116783 |
| Limit | 0.17 | 0.19 | 0.25 | 0.93 | — |

Recovery requires three valid observations within 0.25 px. Each run started and confirmed recovery on cycles 24/26 after the wind, 35/37 for the missed commands, 61/63 after the target step and 82/84 following loss. The missed commands never drove the field outside the recovery radius. Reacquisition occurred on the first visible frame. Per four minutes the runs issued 114–117 RA and 113–116 Dec pulses with 10–12 and 58–64 direction changes respectively. Frequent Dec reversals are a reason to test other controllers before field use.

The latest modeled dispatch was 210 ms after image readiness and the last completion was 344 ms. First dispatch cost 20 ms. In one x86-64 Linux release run on a Ryzen 9 9950X, worst measured ready-frame decision times were 0.038574 ms for Rust (seed 1009, cycle 82) and 0.034306 ms for C++ (seed 97, cycle 0). Each was below 20 ms. Monotonic clocks include detection and planning, excluding rendering, transport, device delays and process startup. The live check enforces this budget. Shared CI checks deterministic decisions without gating on scheduling jitter.

Three controls reject a disabled mount, a lingering error after the target step and a 20 ms budget overrun by one nanosecond. The disposable fixture check reverses seed 7 cycle 35 from +12 to −12 ms and requires the original to pass after restoration.

This establishes parity for the synthetic Identity case. It cannot rank the full daemons, establish upstream PHD2 parity, predict real guiding performance or resolve the multi-star and predictive controller questions. A direct upstream comparison should use matched profiles, optics, cadence and disturbances with independent field measurement before claiming equal or better performance.
