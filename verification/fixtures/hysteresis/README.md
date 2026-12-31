# HYS-001 · Preserve Hysteresis response

Start with clean state, aggression 0.7, hysteresis 0.1, and minimum move 0.2 pixels. Feed offsets of 1.0, 0.1, and 0.2 pixels in order. Reset, then feed −1.0 pixels. Run additional cases with the nearest representable f64 values below and above each signed threshold.

Record the returned correction in pixels at each step. Check that the below-threshold step clears the previous correction, equality remains eligible, and reset removes earlier history. Compare against the [C++ kernel](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/src/guide_algorithm_kernels.cpp) at full precision. The rounded design example is illustrative.

## Phase 1 local evidence

Run `cargo test --locked -p guider-algorithms --test hysteresis`. The Rust pilot reproduces all ten reviewed corrections. The negative control changes outputs 7 and 10 in memory and requires the first diagnostic to identify step 7, expected 0.13482000000000002 px and actual 0.13482 px. The comparator also rejects missing and extra outputs. A property test varies previous motion and checks that a suppressed input clears the previous correction.

The Rust test reads the same case and reviewed historical trace as the C++ runner. Run `python3 scripts/check.py` to check both implementations. This covers the isolated calculation with valid settings. Session integration and independent review of the new implementation remain outstanding.
