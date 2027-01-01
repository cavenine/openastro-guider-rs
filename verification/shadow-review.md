# SHADOW-001–006 · Independent offline review

December 31, 2026 · **Changes required in the observer at first review.** This records the worktree based on 51155ba before fixes. The [source review](shadow-source-review.md) and the Linux launcher assessment have separate scopes.

## Capture and isolation

I reproduced the [synthetic case](fixtures/shadow/README.md) from fork c6a483dcfeceb6f2a3ebb637c4a261530a821b4e. Fresh output matched the entire supplied fixture byte for byte. The stalled queue dropped 99992 of 100000 offers. A concurrent run delivered 36394 intact rows, a scheduling-dependent count. The producer writes a value copy before releasing the next index and checks the consumer index before slot reuse. The reader copies before releasing its slot. The six observations fit even without a reader. Export happens after the decisions.

The standalone dependency tree excluded the equipment, Alpaca, protocol and daemon crates. I found no command path in the Rust comparison loop. Dependency inspection alone cannot establish OS-level confinement. These runs say nothing about real camera copy costs, dispatch latency or field parity. The 9000 ms blank arrives 450 ms after the last simulated pulse completes at 8550 ms. Treat the schedule as synthetic input times, without inferring serial 1000 ms exposures.

## Comparison

All three observer integration tests passed, including first-difference checks for signs and pre-limit requests. The [oracle](fixtures/session/oracle.md) supplies the centroid tolerance of 1e-12 pixels. Signed integer milliseconds must agree exactly. The unchanged fixture returned six frames, one loss and eight pulses.

The following five independent changes each returned exit 0 and `match` on first review. Require rejection for ambiguous profiles, abbreviated schedules, altered input times and positional records outside the object schema. The shortened sample has no corrections at all. Its internally consistent count alone cannot establish coverage of SESSION-001.

Run from the Rust root with Cargo on PATH and the local mirror available.

```sh
export GUIDER_CPP="$PWD/target/fork.git" CARGO_NET_OFFLINE=true
cargo tree --locked -p guider-shadow
cargo test --locked -p guider-shadow
python3 -B - <<'PY'
import json, pathlib, subprocess, sys, tempfile
sys.path.insert(0, "verification/fixtures/shadow")
import capture
with tempfile.TemporaryDirectory() as d:
    data = capture.capture(pathlib.Path(d))
assert data == (capture.HERE / "session.ndjson").read_bytes()
r = data.decode().splitlines(True)
for rows in [
    [r[0].replace('{', '{"profile":"UNSUPPORTED",'), *r[1:]],
    [*r[:2], '{"end":1}\n'],
    [r[0], r[1].replace('"ready_ms":1000', '"ready_ms":1'), *r[2:]],
    [r[0], json.dumps(list(json.loads(r[1]).values())) + '\n', *r[2:]],
    [*r[:-1], '[6]\n'],
]:
    p = subprocess.run("target/debug/guider-shadow", input="".join(rows),
                       text=True, capture_output=True, timeout=5)
    print(p.returncode, p.stdout.strip())
PY
```
