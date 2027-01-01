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

The sibling `../openastro-ara` needs the pinned commit, initialized ERFA and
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
