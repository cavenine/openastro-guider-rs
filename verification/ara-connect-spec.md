# Ara public Connect with one simulator profile

2026-12-31 · Ara `733f3ecbdab52ac82c9d45f5652af183b8b22a9d` ·
[Fork RPC handlers](https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/event_server.cpp)

## Reproduce

```sh
cargo build --locked -p guider-daemon
bash verification/fixtures/ara/run.sh --simulator
```

See [Ara build prerequisites](fixtures/ara/README.md). After the two existing
transport checks, the [probe](fixtures/ara/Program.cs) launches a fresh
`--simulator --port 0` process. It calls public `PHD2Guider.Connect` directly.
Only the in-memory profile service and profile interfaces are substituted.
The pinned Ara code builds and sends every setup request. The test uses
IPv4 loopback, a synthetic profile and simulated devices only.

## Inputs and expected requests

A real Ara `GuiderSettings` points to 127.0.0.1 at the assigned port with
`PHD2ProfileId = 1`. The Ara profile name is Test and the id is the empty GUID.
Both aggressiveness and minimum move fields for both axes are zero to leave
algorithm parameters alone. Camera and mount selections are blank, optics
are unset and no advanced settings provider is installed. These choices
exclude hardware selection, algorithm negotiation and profile setup writes.
The requested tuning values are 2000 ms, north and 37 percent gain.

Derived from `PHD2Guider.cs`, `PHD2Guider.GuiderProfile.cs` and
`PHD2Guider.GuiderEngineConfig.cs` in Ara's
`OpenAstroAra.Equipment/Equipment/MyGuider/PHD2`. A disposable loopback
relay supplying successful replies for missing methods confirmed this
order independently of the Rust implementation. Readback calls from the
harness are excluded. Omitted params are absent on the wire.

| Order | Request | Params | Condition or expected observation |
|---:|---|---|---|
| 1 | get_version | | Identify the fork |
| 2 | get_profile | | Active profile 1 |
| 3 | get_profiles | | Profile 1 is listed, so the explicit override already matches |
| 4 | set_exposure | `[2000]` | Change from 1000 ms |
| 5 | set_dec_guide_mode | `{"mode":"North"}` | Change from Auto |
| 6 | get_connected | | false |
| 7 | set_connected | `[true]` | Connect simulated equipment |
| 8 | set_camera_gain | `[37]` | Runs only when profile discovery and equipment connection succeed |
| 9 | get_lock_shift_params | | Shift disabled |
| 10 | get_pixel_scale | | 1.5 arcsec per pixel |

This verifies an existing selection. A separate disposable relay experiment
with profile 2 active and both ids listed also observed `stop_capture`,
`get_app_state`, `set_connected [false]`, `set_profile [1]`, `get_connected`,
`set_connected [true]`, `get_profile` and `get_profiles` between rows 3 and 4.
It skipped row 7 because the equipment was then connected. Switching,
creating and persisting profiles remain outside this one-profile check.

## Why Connect alone is insufficient

At Rust revision `5f568b8`, a transparent loopback relay observed
`get_version` succeed, `get_profile` return −32601, `get_connected` return
false, then `set_connected`, `get_lock_shift_params` and `get_pixel_scale`
each return −32601. Ara reported Connect true, no selected profile, no
listed profiles, zero rejected engine settings and pixel scale zero.

With successful substitute replies and a 1000 ms exposure, selectively
refusing the exposure caused an extra `get_exposure_durations` query and
one rejected setting. Refusing only gain left the rejection count at zero.
Both returned true. These controls establish client behavior only.

Acceptance requires a populated profile snapshot, matching selection,
no rejected engine settings, pixel scale 1.5 and disabled shift. Fresh TCP
connections independently read back connected equipment, changed exposure,
Dec mode, gain with gain control, and disabled shift. Ara disconnect must
leave the simulated equipment connected. All comparisons are exact for
these discrete fixture values. The 15 s limit bounds hangs. This probes
observable settings, without asserting every intermediate request order
on the candidate or any physical effect.

## Simulator result

On 2026-12-31 the candidate passed. Ara identified openastro-guider
0.0.0-rs, selected 1 Simulator and reported zero rejected settings.
The pixel scale was 1.5 arcsec per pixel. The fork reserves 1.0 for an
unknown scale and returns null for that value. The simulator readbacks
changed from disconnected, 1000 ms, Auto and 0% gain to connected,
2000 ms, North and 37% gain. Lock shift was disabled. The equipment
remained connected after Ara closed its listener.

A temporary probe copy requested 38% gain while retaining the 37% expectation.
Connect returned true with zero rejected settings. Independent gain readback
failed with expected (True, 37), actual (True, 38) and exit code 1.
