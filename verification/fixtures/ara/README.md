# RPC-001 · Ara transport probe

On 2026-12-31 the baseline daemon at `95d36b4` closed stdout before the listening
announcement. The RPC-001 candidate passed the following checks with OpenAstro
Ara `733f3ecbdab52ac82c9d45f5652af183b8b22a9d`.

From the Rust repository root, with Bash, Git, tar, a C compiler, .NET SDK
11.0.101 and the .NET 10 runtime available, run

```sh
cargo build -p guider-daemon
bash verification/fixtures/ara/run.sh
```

The [manifest](../../reference/source.json) supplies the revision. The checkout selected by `GUIDER_ARA` (default `../openastro-ara`) needs the pinned commit, initialized ERFA and
SuperNOVAS submodules and an already populated NuGet cache. The script exports
these Git objects to a temporary directory under `target/ara-probe`, builds
the unchanged Equipment project offline and removes the copy on exit. It starts
its own daemon on IPv4 loopback with port zero and terminates it after the test.
No existing service, profile or device is needed.

## Observations

1. Ara's persistent listener reported `Version` followed by `AppState` with
   state `Stopped`. The fork was `openastro-guider`, PHD version `0.0.0`,
   subversion `rs`, message version 1 and overlap support true.
2. Ara opened a separate connection per query. Each reply carried JSON-RPC
   2.0 and the corresponding Ara-generated UUID. The typed `get_version`
   result repeated those fields with full version `0.0.0-rs`.
   `get_app_state` returned `Stopped` and `get_connected` returned false.
3. The event connection stayed open across those queries. After `Disconnect`
   the listener completed, Ara reported disconnected and the daemon was alive.

All comparisons are exact. UUIDs vary between calls. The 3 s query and 15 s
overall limits bound hangs only. Changing just the expected `get_app_state`
value to `Guiding` in a temporary probe copy produced exit 1 and
`get_app_state: expected Guiding, got Stopped`.

## Scope

The reference is Ara's `OpenAstroAra.Equipment/Equipment/MyGuider/PHD2/`,
especially `PHD2Guider.cs`, `PHD2Methods.Version.cs` and
`PhdEvents/PhdEventVersion.cs`. The Rust build identifiers are fixture values.
The harness supplies only the profile port and uses reflection to enter
`RunListener` with the same socket fields as `Connect`. Public `Connect`
continues into profile writes and equipment setup, which are outside this
read-only case. The probe exercises public `SendMessage` and `Disconnect`.
It does not establish full Ara initialization, overlapping request handling,
guiding continuity or physical equipment state.

## RPC-002 · Active replay and reconnect

On 2026-12-31 the same command also passed with a second daemon launched
with `--replay --port 0`. The harness feeds the first four [session frames](../session/frames.txt)
in order. It waits for the corresponding JSON `elapsed_ms` decision timestamp on stdout before
advancing. On January 1 the old text parser rejected frame 1 of the new
JSON output. Reading the integer from the JSON object restored the exact
timestamp comparison without changing the Ara source. The [session oracle](../session/oracle.md) supplies the expected
pixel offsets relative to (16,16) and limited pulse durations.

| Frame | Elapsed ms | Observation through Ara |
|---|---:|---|
| 1 | 1000 | The idle listener changed to Guiding before any correction. |
| 2 | 2000 | GuideStep reported (0.4, 0.6) px, West 100 ms and South 120 ms. Disconnect cleared Ara's state. |
| 3 | 4000 | The daemon processed the frame without a listener. The same Ara instance reopened its socket and received Version first, then reached Guiding before another frame. A separate get_app_state also returned Guiding. |
| 4 | 6000 | GuideStep reported (2, −2) px, West 300 ms and North 250 ms. Ara disconnected and the daemon exited successfully on stdin EOF. |

The probe checks Ara's typed `PhdEventGuideStep` getters, including the
negated raw RA distance and negative South duration. It checks frame number,
mount, offsets, raw and guide distances, directions and signed durations
exactly at the wire precision. Ara substitutes wall time in its Time setter,
so elapsed time is checked on the decision stream only. A temporary copy
expecting North 251 ms instead of 250 ms failed on frame 4 with exit 1.
These are replayed pulse plans. No equipment participated.

## Public Connect on the built-in simulator

Run `bash verification/fixtures/ara/run.sh --simulator` to include a third,
separate process. This case uses Ara's public initialization path. See the
[profile, setup sequence and readback checks](../../ara-connect-spec.md).

## ALPHA-001 · Ara session with two AlpacaBridge fakes

Build and check the [static guide star](../../bridge-spec.md#alpha-001--static-guide-star)
first. From the Rust root, run this session separately from the earlier probes.

```sh
cargo build --locked -p guider-daemon
PYTHONPATH="$PWD/scripts" python3 -B verification/fixtures/bridge/alpha.py bash verification/fixtures/ara/run.sh --bridge-simulator
```

The launcher supplies ephemeral loopback ports and an empty pulse ledger.
The pinned Ara client calls public `Connect`, `StartGuiding`, `Dither`,
`StopGuiding`, `SendMessage` to release equipment and `Disconnect`. The
profile uses 1000 ms exposures, Auto Dec, full frames and no recalibration.
Ara always requests gain after connecting. Here it requests 0% and the
camera reports no gain control.

A disposable TCP server recorded the following requests from Ara. The
profile leaves the main camera pixel size and focal length unknown so
Ara passes the one-pixel amount through unchanged. A tolerance of 2.25
arcseconds at 1.5 arcseconds per guide pixel gives a 1.5 px radius.

| Method | Params |
|---|---|
| guide | `{"settle":{"pixels":1.5,"time":1,"timeout":10},"recalibrate":false}` |
| dither | `{"amount":1.0,"raOnly":true,"settle":{"pixels":1.5,"time":1,"timeout":10}}` |
| stop_capture | absent |
| set_connected | `[false]` |

Expect the guiding start marker, a successful settle, a dither of (−1, 0)
guide pixels, a second successful settle and the guiding stop marker.
Each settle requires begin, progress with a 1 s hold, then status zero
and no error. The probe checks Ara's Guiding state after each settle,
Stopped after stop and disconnected equipment after release.

With the [session reference axes](../session/oracle.md), shifting the lock
from (16, 16) to (15, 16) leaves a +1 px RA residual. At 0.004 px/ms the
identity controller requests 250 ms West and zero Dec. Check this exactly
in Ara's first nonzero RA correction after starting the dither. After stop,
require at least one accepted pulse and check every ledger row for direction
3 and 250 ms. The static star stays inside the settle radius and can
produce repeated identical requests. This exercises communication and
settling logic without measuring motion. The 40 s probe limit bounds hangs.

On 2027-01-01 daemon `ea82724` rejected the new flag, producing EOF
instead of a listening port and an empty pulse ledger. Independent negative
controls using the disposable server failed with exit 1 for a 249 ms
GuideStep and separately for ledger direction 2 with the correct GuideStep.

### Verified scope on January 1, 2027

The fixed profile passed twice with the client and daemon on x86-64 Linux and the Bridge test processes on ARM64 Linux. The ARM64 check built the same pinned source and test fixture in a temporary directory. Two SSH loopback forwards carried camera and telescope HTTP. The harness mirrored the pulse ledger to the client and compared it with the remote file on exit. The installed Bridge service stayed inactive. The local x86-64 Bridge run passed the same checks. The final trials each recorded two accepted 250 ms West pulses. The [independent check](../../alpha-review.md#reassessment-after-corrections) also verified cancellation, equipment release and a shorter run with one accepted pulse.

Use only the disposable launcher. The daemon accepts two loopback ports from its environment and checks for a single Remote Alpaca fake of each expected kind at device zero. This guards against accidental configuration mistakes. It cannot authenticate a server. No client can set equipment addresses. The profile requires a 33 × 33 sensor, the reference axes, Identity control, 1000 ms exposures, Auto Dec and no rotator. The RPC subset takes single calls and uses a fixed negative RA dither direction with a maximum of four pixels. The guide and dither settle parameters must match. There is no physical response model, recalibration, saved profile, or main imaging sequence in this test.

The [daemon tests](../../../crates/guider-daemon/tests/bridge.rs) and [protocol tests](../../../crates/guider-protocol/tests/bridge.rs) run in the regular workspace checks. The actual .NET and C++ combination is a separate local test. For a focused run use `cargo test --locked -p guider-daemon -p guider-protocol --test bridge`.
