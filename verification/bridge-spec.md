# BRIDGE-001 · AlpacaBridge simulator interoperability

2026-12-31 · Codex bridge_spec · **Pass for three simulated devices over HTTP.** The [Rust test](../crates/guider-alpaca/tests/bridge.rs) uses the public equipment traits and real monotonic time. Run it through the [launcher](fixtures/bridge/run.py) only. The normal workspace run skips it.

## Independent expectations

Source is the unchanged sibling AlpacaBridge at `8bb8624dea5be85e68c00bd93c898184d7f650ef`. See `AlpacaHTTP/tests/fake_conformu_server.cpp` for the three `remotealpaca` rows with `fake_http_client.h`. The factories in `AlpacaCore/tests/conformu_observingconditions_factories.h` and `conformu_telescope_factories.h` inject in-process scripted replies. They use the real bridge HTTP router and Remote Alpaca drivers. The upstream port in the fake configuration has no external server.

Start each device in an empty working directory and register number 0 through `POST /management/v1/configuredevice` with vendor `remotealpaca-fake`. Require HTTP 200 and ErrorNumber 0. Derive the following from `AlpacaCore/tests/alpaca_upstream_script.h`, including its pixel function, rotator defaults and tracking motion model.

1. Connect camera, telescope and rotator. Expect mechanical angle 90° and both reverse flags false. The logical angle is 100°, so using that angle would fail.
2. Request a 1000 ms full-frame exposure. Require exactly 8 × 6 pixels and sample `100*x + y + 1` at every zero-based coordinate in the Rust row-major image. This detects transposition of the x-major Alpaca array.
3. Request a 250 ms west pulse. Expect successful acknowledgment and subsequent observation of idle status. The fake supports pulse guiding and starts tracking. The test makes no assertion about physical motion or actual pulse length.
4. Disconnect all three in the same order. Require success throughout. These simulated values are exact. Scheduling and poll delays vary, so elapsed wall time is diagnostic only.

## Isolation and reproduction

The stock test server disables discovery but binds wildcard addresses in `AlpacaHTTP/src/http/server.cpp`. Use the [CMake hook](fixtures/bridge/loopback.cmake) to link the [socket wrapper](fixtures/bridge/loopback.cpp) into just this test executable. It declines IPv6, binds IPv4 loopback on a kernel-selected port, checks the address before listening and reports the actual port. The positive CLI port is a placeholder. The launcher checks for both wrapper symbols, the full revision and clean state of the [pinned checkout](reference/source.json), and its abbreviated revision embedded in the binary. This detects stale builds without proving binary provenance. The launcher uses only the reported ports, and removes each process and temporary directory on exit. Never point this test at an existing service. Loopback still permits other local clients.

From the Rust repository root, use Linux, GNU-compatible linker, binutils (nm and strings), CMake 3.20+, Ninja, C++20, pkg-config, libsystemd, libcurl and zlib development packages, Python 3 and the cached Rust dependencies. Use an installed nlohmann_json package or set `NLOHMANN_JSON_SOURCE` to a local source directory for 3.11.3. Start with a fresh build directory. This Bash recipe keeps downloads disabled and uses the checkout read-only. Set `GUIDER_BRIDGE` to override the default sibling.

```bash
set -eu
export PYTHONPATH="$PWD/scripts${PYTHONPATH:+:$PYTHONPATH}"
repo=$(python3 -c 'from oracle import checkout; print(checkout("bridge").path)')
test "$(git -C "$repo" rev-parse HEAD)" = "$(python3 -c 'from oracle import PINS; print(PINS["bridge"]["revision"])')"
test -z "$(git --no-optional-locks -C "$repo" status --porcelain)"
cmake -S "$repo/AlpacaHTTP" -B target/bridge-probe -G Ninja \
  -DCMAKE_PROJECT_INCLUDE="$PWD/verification/fixtures/bridge/loopback.cmake" \
  -DALPACACORE_ENABLE_ALL_VENDORS=OFF -DALPACACORE_ENABLE_REMOTEALPACA=ON \
  -DALPACACORE_BUILD_TESTS=OFF -DALPACAHTTP_BUILD_TESTS=ON \
  -DFETCHCONTENT_FULLY_DISCONNECTED=ON \
  -DFETCHCONTENT_SOURCE_DIR_NLOHMANN_JSON="${NLOHMANN_JSON_SOURCE:-}"
cmake --build target/bridge-probe --target fake_conformu_server --parallel 4
python3 scripts/check.py --only bridge
```

Linux x86_64 with cached nlohmann_json 3.11.3 built all 104 steps. Three executions passed one Rust test each in 4.29 s, 4.28 s and 4.25 s. A separate check found all three reported listening sockets at 127.0.0.1 in `/proc/net/tcp` and none listening after cleanup. Substituting `/bin/true` in a temporary launcher check failed before launch because the wrapper symbols were absent. The sibling remained clean.

This verifies the successful adapter path only. The simulated camera pattern is independent of mount motion. Closed-loop guiding, real devices, other drivers, failure recovery and C++ or Python coverage remain outside this result.

## ALPHA-001 · Static guide star

With the same pinned source and CMake configuration, build the second target and test the input independently.

```sh
cmake --build target/bridge-probe --target alpha_server --parallel 4
PYTHONPATH=scripts python3 -B verification/fixtures/bridge/alpha.py --check
```

The [CMake hook](fixtures/bridge/loopback.cmake) stages a private copy of the test factories, changes the fake sensor to 33 × 33 and places a single 2500-count pixel at (16, 16) on a zero background. The fake logs direction and duration after accepting a pulse. The original production Bridge code and original test target stay unchanged. The [launcher](fixtures/bridge/alpha.py) checks all pixels of two 200 ms exposures and two accepted requests in order, East 120 ms then West 121 ms. The original 8 × 6 target failed at the first exposure as expected. This static scene cannot verify mount response.
