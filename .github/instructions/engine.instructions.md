---
applyTo: "crates/**,Cargo.toml,Cargo.lock"
---
# Engine and dependency boundaries

Keep math and state transitions synchronous. Inject monotonic times, frame metadata, settings, seeds and equipment completions. Use explicit units and coordinate frames. Exercise sign, reset, threshold and missing-input cases. Start with f64 for guiding math. Justify precision changes with numerical evidence.

Only the session layer executes effects. Keep the core independent of presentation, transports, runtime and storage. Check dependency direction with `cargo tree --workspace`. Prefer pure Rust dependencies where practical. Explain the ARM64 build impact and licensing of new native dependencies. Isolated historical C++ test code stays outside production builds.

For each change, use focused tests such as `cargo test -p guider-algorithms --locked`. Check that the intended test actually ran. Empty suites establish build health only.
