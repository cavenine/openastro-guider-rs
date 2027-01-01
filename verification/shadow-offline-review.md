# SHADOW-001–006 · Independent offline recheck

December 31, 2026 · **Pass for the synthetic Linux x86-64 trial. Phase 10 remains open.** Reviewed the worktree based on 4a93d6d with the frame-count and variable-cadence changes, [launcher](fixtures/shadow/isolate.c) and [trial](fixtures/shadow/check.py). The local C++ mirror supplied c6a483dcfeceb6f2a3ebb637c4a261530a821b4e.

```sh
export CARGO_NET_OFFLINE=true GUIDER_CPP="$PWD/target/fork.git"
cargo test --locked -p guider-shadow
python3 verification/fixtures/shadow/check.py
file target/x86_64-unknown-linux-musl/release/guider-shadow
```

All five integration tests passed. I also replayed the [first review](shadow-review.md) mutations against the updated fixture. Each previously returned a false match. Each now exits 1 with `incomplete`.

| Mutation | First rejection |
|---|---|
| Duplicate profile | Header, record 0 |
| End after acquisition | Bad end, record 2 |
| First image ready at 1 ms | Sequence or time, record 1 |
| Positional sample | Expected JSON object, record 1 |
| Positional footer | Expected JSON object, record 7 |

The fresh six-frame capture matched the checked-in bytes. Both isolated replays matched one loss and eight pulses. The [oracle](fixtures/session/oracle.md) allows 10⁻¹² px per centroid axis and requires exact signed integer milliseconds. Changing the frame 4 request from +500 to +300 ms triggers a difference even though both yield the same limited pulse.

The second run matched 120 synthetic 33 × 33 images, losses at frames 81 and 82, and 204 pulses. C++ receives zero-based indices and pixels. Python assigns Rust ready times of 2000k + 1100 + (k mod 17) ms and adds 50 ms to each nonzero pulse duration for serial completions. This checks Rust cadence handling. The C++ simulation supplies only the limited pulses, which the trial also uses as requests because all are below the caps. Only the short case independently checks clipping.

## Isolation and restart

The standalone dependency check passed. The binary was static PIE. With three dedicated pipes, higher descriptors closed and the seccomp allowlist loaded, socket creation and opening /dev/null both failed with EPERM before exec. The filter persists across exec. This verdict depends on the trusted launcher, binary and pipe endpoints. The bare observer has no such OS guarantee.

A reader left with 500 bytes stayed alive during fresh capture. After killing it, a new process matched a complete replay and rejected the suffix alone. The pressure test dropped 99992 of 100000 offers with a stalled consumer and delivered 6330 intact rows concurrently in this run. Concurrent counts depend on scheduling. The stalled process had a separate pipe. This establishes restart from a complete recording and bounded queue behavior separately. It does not measure production dispatch delays or recovery on a connected live stream.

## Phase boundary

The [design](../docs/design.md#9-implementation-sequence) requires resolving real-world differences. The [source review](shadow-source-review.md) identifies the missing paired field evidence. An authorized capture still needs synchronized inputs, decisions and actual completions under exclusive C++ control, plus dispatch timing against a no-observer control through stalls, crashes and reconnects. Preserve and explain any first divergence. This review used only generated data and focused offline checks.
