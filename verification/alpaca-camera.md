# ALPACA-001 · Camera acquisition and recovery

Independent specification review · December 31, 2026 · [C++ c6a483dc](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src) · Rust base `a8bf3a3`.

**Verdict.** Preserve the pinned region writes, pixel coordinates and poll intervals. Check actual dimensions independently even when every write succeeded. The isolated C++ tests passed. This review establishes expectations for a stateful fake. Rust acceptance, protocol interoperability and physical equipment remain unverified here.

## Persistent region and image coordinates

Use exact integers in binned pixels, with zero-based X right and Y down. No seed or elapsed time is needed. The fake must retain each successful property change across requests and exposures. Reading the requested rectangle back from the client would hide [#347](https://github.com/open-astro/openastro-guider/issues/347).

1. Establish a known 6×4 full frame. Request a 3×2 crop at (2,1). Expect `StartX=2`, `StartY=1`, `NumX=3`, `NumY=2` in order before exposure.
2. Deliver JSON columns `[[11,21],[12,22],[13,23]]`. Expect rows `11 12 13` and `21 22 23` at the requested origin. The first pixel in a full row-major buffer is at offset 8. The fork clears pixels outside the crop. An equivalent cropped buffer needs the origin. A server returning all 6×4 pixels must give identical crop values when those same values occupy the requested area. Check a square image separately with a bright pixel at (1,2) and a dim pixel at (2,1). [#356 tests](https://github.com/open-astro/openastro-guider/blob/c6a483dc/tests/camera/test_alpaca_frame.cpp) cover square, portrait and landscape arrays.
3. Lose the star. Request the full frame. Expect all four writes `0,0,6,4` and a 6×4 response containing a new bright pixel at (5,3), outside the former crop. At [b713449](https://github.com/open-astro/openastro-guider/blob/b713449/src/cam_alpaca.cpp#L825) the first divergence by inspection is the missing StartX write. All four were skipped while the cache advanced, leaving the camera at 3×2.
4. Repeat restoration failing one write at a time. Stop writing at the failure. The possible retained rectangles in write order are (2,1,3,2), (0,1,3,2), (0,0,3,2) and (0,0,6,2). None proves a full frame. Retry all four settings on the next request even if the caller goes back to the previously acknowledged crop. Reconnect also invalidates the cache.
5. Start a fresh connection at bin 1 with a 1280×960 sensor and retained 1240×930 region. Request 1280×960. In the [#378](https://github.com/open-astro/openastro-guider/pull/378) probe below, the old helper returned 1 (accept retained size) and the pin returned 0 (reject). A binned camera can round down. At bin 2 the pin accepts 648×364 for an estimate of 648×365. Unknown geometry and bin changes need separate tests before claiming support.

[SetRegion and InitFrame](https://github.com/open-astro/openastro-guider/blob/c6a483dc/src/cam_alpaca.cpp#L752) permit an exposure after a failed setting for servers that always return the full sensor. With known geometry only an exact full response can establish placement after a failed write. Failing the request before exposure is a stricter policy that omits this fallback. The fork checks this guard only after a failed setting. Inject an acknowledged restore followed by a stale 3×2 image too. Reject it without shrinking the known sensor or publishing the frame. A same-size crop from a different origin cannot be detected by dimensions alone.

## Time and failure probes

Use virtual monotonic milliseconds. Compare exact decisions and counts. These probes distinguish the fork's policies from a bounded adapter that delegates retries, abort completion or reconnect reporting to another layer.

- [Polling](https://github.com/open-astro/openastro-guider/blob/c6a483dc/src/cam_alpaca.cpp#L953) starts from StartExposure success. Sleep until 100 ms before the expected end for longer exposures. Before each ImageReady request wait one quarter of the elapsed time past the end, rounded down and limited to 20–250 ms. Offsets −100, 0, 83, 84, 999 and 1000 give 20, 20, 20, 21, 249 and 250 ms. A 1000 ms exposure first polls at 920 ms with zero call latency. Fetch the image only on ready.
- [Retry](https://github.com/open-astro/openastro-guider/blob/c6a483dc/src/capture_failure.cpp#L56) up to two new exposures during connected, continuing guiding or calibration on Alpaca 1280 or transport 18, 28, 52 or 56. Match codes even when message text is misleading. A good frame resets the count. [Reconnect](https://github.com/open-astro/openastro-guider/blob/c6a483dc/src/alpaca_errors.cpp#L15) on the third 1280 since reset, immediately on Alpaca 1031 or transport 7. A connection acknowledgement alone cannot prove a successful first frame. A failed first single capture must report failure ([#340](https://github.com/open-astro/openastro-guider/issues/340)).
- [Abort](https://github.com/open-astro/openastro-guider/blob/c6a483dc/src/exposure_abort.cpp) once on stop. After acknowledgement the fork waits at 3000 ms and gives up at 3001 ms if still waiting. A failed abort on stop gives up immediately. A cancelled dark build with failed or unsupported abort waits for completion. Keep those paths separate. For the fake, cancel exposure A, start B once permitted and deliver A's delayed completion while B is pending. Only B may publish a frame. Repeat across disconnect and reconnect. This last check follows the [equipment requirements](../.github/instructions/equipment.instructions.md) and needs independent Rust evidence.

## Reproduction

From the Rust root with the local fork mirror, Bash, C++17 and GoogleTest. Only pure helpers run. The wx camera path was inspected. No network or device calls are required by these tests.

```bash
set -eu
tmp=$(mktemp -d)
mkdir "$tmp"/{old,pin}
git --git-dir=target/fork.git archive 5b469ac src | tar -x -C "$tmp/old"
git --git-dir=target/fork.git archive c6a483dc src tests | tar -x -C "$tmp/pin"
cd "$tmp/pin"
timeout 60 c++ -std=c++17 -include tests/include/phd.h -I src \
  src/{alpaca_errors,alpaca_frame,alpaca_gain,alpaca_poll,exposure_abort,json_parser,capture_failure}.cpp \
  tests/camera/*.cpp tests/capture/test_capture_failure.cpp -lgtest_main -lgtest -pthread -o camera
timeout 10 ./camera --gtest_brief=1
timeout 30 c++ -std=c++17 -I src tests/capture/test_camera_reconnect.cpp \
  -lgtest_main -lgtest -pthread -o reconnect
timeout 5 ./reconnect --gtest_brief=1
cat > probe.cpp <<'CPP'
#include "alpaca_frame.h"
#include <cstdio>
int main() { printf("%d\n", AlpacaFrame::IsOwnFullSize(1240,930,1280,960 BIN)); }
CPP
timeout 15 c++ -std=c++17 -I ../old/src -DBIN= probe.cpp ../old/src/alpaca_frame.cpp -o before
timeout 15 c++ -std=c++17 -I src '-DBIN=,1' probe.cpp src/alpaca_frame.cpp -o after
timeout 3 ./before
timeout 3 ./after
```

Observed 111/111 camera and capture tests, 8/8 reconnect tests, then 1 and 0. The workspace baseline `python3 scripts/check.py` passed including the expected GA-001 timeout. No candidate coverage was measured by this specification review.
