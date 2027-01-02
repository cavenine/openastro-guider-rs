---
applyTo: "crates/**,Cargo.toml,Cargo.lock"
---
# Engine and dependency boundaries

Keep math and state transitions synchronous. Inject monotonic times, frame metadata, settings, seeds and equipment completions. Use explicit units and coordinate frames. Exercise sign, reset, threshold and missing-input cases. Start with f64 for guiding math. Justify precision changes with numerical evidence.

Fix a defect in the layer that owns the relevant knowledge. Keep test-only access private by putting unit tests beside the implementation. Never make an item public solely for tests.

Keep shared coordinates and equipment outcomes in `guider-types`. Keep driver error codes in the adapter. Carry frame dimensions from the capture through image delivery.

Give session modes and calibration phases ownership of their state. Each step returns ordered events, at most one equipment request and an optional cancellation ID. The session owns the distinction between a planned correction and the axes observed at completion. Publish delivered corrections directly. Do not infer them from direction, pending requests or transport state. Dispatch the request once and deliver a terminal reply even after cancellation. Use the capture area on the request to select a crop. Never infer work by inspecting telemetry or its order.

Route RPC responses and notifications through the shared dispatcher. Check named and positional parameters, write/readback and rejected changes to fixed settings. Keep replay output machine-readable.

Only the session worker executes guiding effects. Keep the core independent of presentation, transports, runtime and storage. Check dependency direction with `cargo tree --workspace`. Prefer pure Rust dependencies where practical. Explain the ARM64 build impact and licensing of new native dependencies. Isolated historical C++ test code stays outside production builds.

For each change, use focused tests such as `cargo test -p guider-algorithms --locked`. Check that the intended test actually ran. Empty suites establish build health only.
