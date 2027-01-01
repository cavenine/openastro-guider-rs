# Independent RPC review · 2026-12-31

Codex rpc_review · RPC-001 at `7447df5` and the RPC-002 working tree based on it.
Expectations come from the [pinned wire contract](rpc-spec.md), the fork's
`event_server.cpp` at `c6a483dc` and the [session fixture](fixtures/session/README.md).
All sockets used ephemeral IPv4 loopback ports. Replay simulated pulse completion.
No physical equipment was involved.

**Verdict.** Pass for idle read-only behavior and client isolation after the
EOF correction. The focused command `cargo test --offline --locked -p guider-protocol -p guider-daemon`
passed six tests in an isolated archive of `7447df5`. The integrated tree passed
11 focused tests and `python3 scripts/check.py`, including the expected historical
GA-001 timeout. This review did not measure coverage or rerun Ara.

## RPC-001

The [idle fixture](fixtures/rpc/idle.json) also passed through a single persistent
TCP stream against the integrated binary. After Version and Stopped, send each
of the 18 requests as JSON plus LF and compare each parsed CRLF response exactly,
including ID, JSON type, error text and batch order. Startup failure, connection
capacity, framing and reply isolation are covered by the [process tests](../crates/guider-daemon/tests/startup.rs).
The [documented differences](fixtures/rpc/README.md) include the Rust version,
loopback binding, parse error text and duplicate method handling. The
[Ara probe](fixtures/ara/README.md) is separate evidence for transport only.

## RPC-002

The independent stress run matched **150 of 150** stdout action lines byte for
byte against a separate daemon with no clients, including capture IDs, pulse
directions and durations. To reproduce after `cargo build --locked -p guider-daemon`:

1. Start `target/debug/guider-daemon --replay --port 0` twice in succession.
   On each run use [frames.txt](fixtures/session/frames.txt) row 1 once, row 2
   148 times, then row 6 once. Replace each first field with the one-based
   frame number times 1000 ms. Flush each row and read one action line before
   the next. Exclude the ephemeral address announcement from comparison.
2. Only on the second run, before frame 1 connect a socket with SO_RCVBUF set
   to 4096 before connect. Send 350 lines each containing an array of 100
   integer ones. Do not read during replay. Use a separate connection for the
   18 idle exchanges, send an unfinished get_app_state request ending at the
   ID separator, then close with SO_LINGER enabled and zero timeout for TCP RST.
3. After frames 76 and 150 open fresh sockets. Expect Version, LockPositionSet,
   StarSelected, CalibrationComplete, StartGuiding and AppState for Guiding.
   For LostLock omit StarSelected and StartGuiding. Both get_app_state replies
   agreed exactly. Drain the blocked peer before closing stdin. It disconnected
   after 3,003,504 bytes initially and 1,691,920 on retest. Byte count depends on kernel buffering.
   The explicit 33-update test separately forces overflow of the 32-entry queue.

### EOF regression

The initial daemon returned as soon as the replay thread finished. Of 25 fresh
runs, 16 omitted StarLost and the final LostLock AppState. One of those also
omitted the fourth GuideStep. The six-row input fits within the queue. To
reproduce, connect and read both startup lines, pipe all six original rows into
stdin, close stdin immediately, wait for process exit, then parse TCP to EOF.
The new `eof_drains_final_frame` regression independently failed with three
GuideStep events instead of four before the fix.

With the bounded JoinSet drain, 100 of 100 new runs delivered all four
GuideStep events and both terminal events. The 150-row stress comparison
also passed again. In a separate blocked-writer run, leave the same saturated
socket unread for 200 ms, pipe the original six rows, and close stdin.
All six decisions appeared and exit status was zero 2.89 seconds after
starting input, within the five-second test deadline. This exercises the
three-second write and shutdown bounds.

### Limits

The comparison establishes deterministic decisions under client churn.
It does not measure wall-clock guiding latency or hardware behavior. Replay
events cover a subset of the fork. For example, the fork reports photometry
and move timing in `event_server.cpp` lines 7693–7780. Full event parity,
public Ara Connect and equipment setup remain open.
