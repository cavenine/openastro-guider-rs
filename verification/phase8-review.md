# Phase 8 independent exit review

December 31, 2026 · Codex exit8 · Rust `a2efcd7`, packaging `dfb82b4`, ARA `733f3ecb`

**Pass for the [Phase 8 design exit](../docs/design.md#9-implementation-sequence).** ARA integration and client disconnect tests pass on loopback. **Alpha remains open.** The [replacement checklist](../STATUS.md#phase-8-daemon-and-client-compatibility) also requires capabilities beyond those tests. Keep using C++ for imaging.

## Reproduction and observations

From the Rust root with the [ARA prerequisites](fixtures/ara/README.md), all four commands passed.

```sh
cargo build --offline --locked -p guider-daemon
bash verification/fixtures/ara/run.sh --simulator
cargo test --offline --locked -p guider-daemon -p guider-protocol
python3 scripts/check.py
```

- **RPC-001 and RPC-002.** The [ARA probe](fixtures/ara/Program.cs) exercised the pinned Equipment assembly against separate idle and replay processes. The replay listener saw West 100 ms and South 120 ms at 2000 ms, disconnected for the 4000 ms frame, rejoined in Guiding and saw West 300 ms and North 250 ms at 6000 ms. These exact integer commands follow the [session oracle](fixtures/session/oracle.md). The listener probe uses reflection to enter the read-only path.
- **RPC-003.** A third process exercised public Connect with a synthetic profile. ARA selected 1 Simulator, rejected zero settings and reported 1.5 arcsec/pixel. Separate sockets read back 2000 ms, North, 37% gain and disabled shift. Equipment stayed connected after ARA disconnected. [Prior controls](ara-connect-spec.md) show Connect can succeed even when settings fail, so the readbacks matter.
- **Disconnect isolation.** All 18 focused Rust tests passed. The [process test](../crates/guider-daemon/tests/replay.rs) matched all six decision lines exactly against a no-client control with an idle reader, abandoned partial command and reconnect. EOF delivered four GuideStep events followed by star loss and LostLock. The lag test passed. The [earlier stress review](rpc-review.md) separately covers a blocked writer and TCP reset. Replay checks decisions at supplied frame times. Wall-clock latency remains unmeasured.
- Workspace and historical checks passed with the expected GA-001 timeout. This review did not remeasure coverage.

## PACKAGE-001 and remaining work

I independently extracted the [trial packages](fixtures/package/README.md) with `dpkg-deb -x` into separate temporary roots. Both units matched the source file. Run each extracted `usr/bin/openastro-guider-rs --replay --port 0 < verification/fixtures/session/frames.txt`, prefixing the ARM64 command with `qemu-aarch64`. Excluding the listening address, all six rows matched byte for byte across architectures. The four pulse pairs in ms were W100/S120, E200/N120, W300/N250 and E300/S250, then StarLost at 9000 ms.

I reviewed the [service and rollback harness](fixtures/package/check.py) without rerunning systemd or C++. It verifies a staged unit, starts transient user services and compares the returning C++ version with the original. It prints the Rust version without asserting its identity. This supports an idle process switch only. Installed system service behavior, native ARM64 timing and migration of profiles, calibrations, dark libraries and defect maps remain unverified.

The simulator settings, active replay and [bridge adapter tests](bridge-spec.md) operate separately. For alpha, drive an entire session from unchanged ARA through the daemon to isolated AlpacaBridge fakes, including asynchronous completion, observation of corrections across disconnect, saved captures and persistent configuration. No hardware or user observations were used.
