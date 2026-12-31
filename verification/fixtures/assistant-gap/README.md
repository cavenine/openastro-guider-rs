# GA-001 · Correct Guiding Assistant window progress

Generate samples at integer seconds 0 through 300 inclusive. Set Dec displacement to sin(t) pixels with the numeric seconds taken as radians. Use a scale of 3.87 arcseconds per pixel and a default Dec minimum move of 0.2 pixels. Keep multi-star and high-precision encoder flags off.

Run the complete sequence and a second sequence omitting seconds 61 through 120 inclusive. The earlier isolated [C++ calculation](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/src/guiding_assistant_math.cpp#L190) returned on the control and exceeded a one-second watchdog on the gap case.

Bound each historical run in a separate process. Distinguish timeout, crash, and normal return. Verify that every processed window advances its start or ends the calculation. Independently review which windows contribute and the numerical recommendation before accepting the correction. Test daemon responsiveness separately.

## Phase 1 Rust evidence

Run `cargo test --locked -p guider-core --test assistant`. The [runner](../../../crates/guider-core/tests/assistant.rs) uses the [reviewed expectations](expected.json) from the [independent calculation](review.md). For each amplitude it checks the full and interrupted observation in bounded child processes. The full series contributes four windows, the interrupted series two. Indices and flags must match exactly. Estimates and recommendations allow 1e-12 pixels absolute error.

| Amplitude (px) | Full Dec (px) | Interrupted Dec (px) | Source of recommendation |
|---|---|---|---|
| 1 | 0.20 | 0.20 | Configured fallback |
| 0.2132 | 0.25 | 0.30 | Measured scatter |

The runner exercises a deliberately wrong interrupted result, a nonzero child exit and a timeout. Only the historical C++ run should time out on valid pilot data. Production gap policy, the legacy scatter calculation and daemon liveness remain separate investigations.
