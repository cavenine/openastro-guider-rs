# RPC-001 independent reference contract

2026-12-31 · Codex rpc_spec · Preserve · [Fork c6a483dc](https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/event_server.cpp) · ARA `733f3ecbdab52ac82c9d45f5652af183b8b22a9d`

## Idle connection and read-only exchange

Start with instance 1, no equipment, no valid lock or star, no calibration and no capture. Use synthetic requests on loopback. No random inputs or frame clock are needed. Compare line order, JSON types, case, IDs and values exactly. Ignore object member order. Check the host and time against the emitting system or injected values since they vary across runs.

1. Start the server before connecting. The fork listens on IPv4 port `4400 + instance - 1` on all interfaces. A failed bind fails startup. Use an isolated port for tests. Open a persistent event listener. Without any request expect `Version` then `AppState` with `State` equal to `Stopped`. Both carry `Event`, numeric `Timestamp` in UTC Unix seconds with millisecond precision, string `Host` and integer `Inst` equal to 1. The fork's `Version` carries `PHDVersion` = `"3.2.0"`, `PHDSubver` = `""`, `OverlapSupport` = true, `MsgVersion` = 1 and `Fork` = `"openastro-guider"`. The build strings come from `version.md`, `CMakeLists.txt` and `cmake_modules/phd_version.h.in`. Distinguish any Rust build identity from these reference values.
2. Keep the listener open. On a new TCP socket send the following first line with LF immediately after connecting. This socket receives its own two startup events before the matching second line. Only this socket gets the reply. Close it.

```json
{"id":"00000000-0000-4000-8000-000000000001","method":"get_version"}
{"jsonrpc":"2.0","result":{"version":"3.2.0","phd_version":"3.2.0","phd_subver":"","msg_version":1,"overlap_support":true,"fork":"openastro-guider"},"id":"00000000-0000-4000-8000-000000000001"}
```

3. On another connection split a `get_app_state` request across writes and append a complete `get_connected` request in the last write. Use distinct IDs 2 and 3. After startup expect two individual JSON-RPC 2.0 replies in order with results `"Stopped"` and `false`. A successful TCP connection says nothing about an equipment connection.
4. Close a socket mid-request. The fork removes only that client and ignores late socket events. The listener must still answer a read. Reconnect and check that startup repeats without stale bytes. Compare session state and commands with the same inputs and no clients. Idle runs stay stopped with no equipment actions. Establish uninterrupted active guiding separately with identical frame inputs and a no-client control.

ARA's `OpenAstroAra.Equipment/Equipment/MyGuider/PHD2/PHD2Guider.cs` (386–439, 1385–1427, 1948–1985) waits up to 2 s for Version and requests get_version with a 5 s reply timeout. Each call opens a separate connection, writes ASCII plus the platform newline and reads UTF-8 lines until a matching ID. `PHD2Methods.cs` and `PHD2Methods.Version.cs` use string GUIDs and omit the request `jsonrpc` field. `PHD2Guider.Fork.cs` prefers the RPC identity over the event. These timeouts describe the client.

The fork's `send_catchup_events` (623–661) inserts conditional events between Version and AppState in this order for other sessions. A valid lock gives LockPositionSet, a valid current position gives StarSelected, then each calibrated mount gives CalibrationComplete (primary first). Locked guiding, calibration or pause adds StartGuiding, StartCalibration or Paused respectively. See also `event_server.cpp` lines 94–115, 361–432, 2678–2702, 3184–3220 and 7297–7465.

## Framing and refusal probes

The fork buffers each socket separately through LF, accepting CRLF. Each outgoing JSON value ends in CRLF and uses UTF-8. A partial write retains the unsent suffix ahead of later bytes. The input limit is 1024 bytes including LF. A full buffer without LF triggers draining and reset. See `event_server.cpp` lines 461–475, 542–596, 679–737 and 6794–6964, plus `src/jsonrpc_request.cpp`.

For each refused call expect `jsonrpc` equal to `"2.0"`, an `error` object with numeric code and string message, and the specified `id`. No `result` accompanies an error.

| Input | Code | ID |
|---|---:|---|
| Incomplete JSON followed by LF or a top-level scalar | -32700 | null |
| Missing or non-string method | -32600 | Supplied ID or null |
| Scalar or null params, even without ID | -32602 | Supplied ID or null |
| Unknown method with ID | -32601 | Supplied ID |
| Empty batch or more than 100 elements | -32600 | null, one object |
| Non-object batch member | -32600 | null, inside response array |
| Full buffer without LF | -32603 | null, message `too big` |

Omitted, array and object params pass envelope validation. The last string method, last params and last ID win among duplicate members. An explicit null ID receives a reply. A valid envelope without ID receives none, even for an unknown method. A mixed batch returns only answered members in request order. An all-notification batch is silent. Follow a silence probe with an identified read to detect unexpected extra replies.

## Independent evidence

The workspace baseline `python3 scripts/check.py` passed with the expected historical GA-001 timeout. The pinned parser and request validator passed all 15 upstream GoogleTests (11 request, 4 parameter). The empty umbrella header isolates the parser from the GUI. The socket and ARA expectations above come from source inspection. No full C++ server, ARA process or equipment ran for this reference. Rust acceptance, active-session isolation, slow readers and full client integration require separate evidence.

```bash
set -e
pin=c6a483dcfeceb6f2a3ebb637c4a261530a821b4e
d=$(mktemp -d)
git --git-dir=target/fork.git archive "$pin" src/{json_parser,jsonrpc_request}.{cpp,h} tests/event_server/test_jsonrpc_request.cpp | tar -x -C "$d"
touch "$d/src/phd.h"
c++ -std=c++17 -include cmath -I"$d/src" "$d"/src/*.cpp "$d/tests/event_server/test_jsonrpc_request.cpp" -lgtest_main -lgtest -pthread -o "$d/check"
"$d/check"
```
