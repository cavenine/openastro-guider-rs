# Phase 4 tracking contract review

2026-12-31 · Independent specification review against [open-astro/openastro-guider c6a483d](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e). All four fixes are present. Preserve the deterministic cases below. Keep [star-1](../../audit.md) under investigation for physical performance. This review covers the C++ reference only.

## Ordered probes

Use camera pixels, positive SNR, and monotonic milliseconds. Compare flags, indices, counts and threshold decisions exactly. Allow 1e-12 px absolute error on the small arithmetic examples for floating-point subtraction and averaging at coordinates below 256 px. This tolerance says nothing about centroid accuracy on real images.

### Field displacement and removal (#343, #262)

In `src/multistar_refine.h`, `src/multistar_refine.cpp` and `src/star_noise.h`, take the primary position minus lock and each secondary position minus reference point plus reference offset. Start each probe with mature references (20 frames, zero offset), unknown noise, no stabilization, six preceding primary distances alternating 0 and 1 px, the default 5 sigma trigger and a nine-star cap.

* Give the primary (0.25, −0.125) and two secondaries (0.5, −0.125) and (0.75, −0.125) with SNRs 20, 10 and 10. Median (0.5, −0.125) and median radius 0.25 let all three through. Weighting by 2, 1, 1 gives **(0.4375, −0.125)**. Keeping the smaller primary result would underreport X by 0.1875 px. Adding a common vector translates the median and mean by that vector while preserving residuals, provided the same gates stay open.
* Insert a secondary immediately after the primary with zero count four and motion (0, 0.125). Its fifth zero removes it. The same mean must result, with one search per secondary, four stars counted as found and three contributing. Repeat with an additional (8, 8) outlier after the erased entry. That miss must leave the following stars single-weighted. Both axes zero removes immediately. Neither zero decrements a positive counter. Found stars consume the cap even when erased, rejected or initializing a reference. Unfound stars do not.
* Repeat with every offset equal to (0.25, −0.125). Expect that same vector whether refining or in primary fallback. Test the two components separately, since a norm alone misses sign errors.

The gate uses distance from the component medians, inclusive at four times the larger of 0.02 px and the star's sigma. Before five retained consecutive-pair samples, use median radius divided by 1.1774, except with two stars where primary distance sample sigma divided by 0.655 supplies the estimate and the primary always stays. Each retained step contributes squared relative step length divided by four, accounting for two frames and two axes under independent equal-variance noise. The running average uses a denominator capped at 30. Break steps across gaps. Check fixed-sensor rejection after 20 steps with at least three stars and both primary and field moving.

Include the current distance in sample sigma. Stabilize for the first five calls and after large jumps until within two sigma. An exactly zero primary offset bypasses refinement. After a lock move, reacquire on stabilization exit and start references on each star's next successful find. Lost stars use primary plus original separation. Reference offsets follow the primary by 1/200 of the discrepancy after initialization. On secondary miss 11 reset at the measured position with the accepted mean as reference offset. A successful secondary decrements accumulated misses. Primary misses 1–3 allow the field to win, 4–11 return the primary, and 11 also resets measured secondary references to the primary offset.

### Cloud recovery and jumps (#342, #261)

Follow `src/guider_multistar.cpp` and `src/frame_reject.{h,cpp}` in order. Find first, check mass, check distance, then commit the primary and consider refinement. Append mass on mass rejection and on acceptance. A distance rejection alone skips append.

* At fixed exposure feed five masses of 100 at 0, 2000, …, 8000 ms. At threshold 0.5 expect limits 50, 100, 150 and 200. Equality passes. Test 250 at 10000 and 12000 ms, each 3 px from the last accepted star. Reject the first, allow the second through mass checking. Repeat at 3.01 px and reject both. Missing detection between flashes clears confirmation. No separate SNR threshold appears in this override.
* After five masses of 1000 and then six of 200 at the same cadence, checking before each append, a nearby return to 1000 exceeds the median spike limit 400 but lies below the retained high limit 1500. Accept immediately even after a missing frame. Use the upper middle mass for even histories. Prune ages over 45000 ms on append. Manual exposure changes and mode switches reset history. Auto exposure divides mass by exposure and rescales rejected limits for comparison.
* While guiding without pause or settling, with 10 frames, mean error 1 px and caller tolerance 4, activate loss at 0. Reject 3 px at 4999 ms, accept 3 at 5000 in recovery, accept 2 at 5001 and return to guiding. Accept 3 at 5002. A stale forced tolerance of 2 would reject this last sample. Ordinary distance-triggered waits retain caller tolerance. Repeated activation during waiting cannot extend the deadline.

## Reference check and limits

From a clean checkout of the pinned fork with GoogleTest installed, run in Bash. The scratch statistics source substitutes standard headers for the GUI include. The arithmetic is unchanged.

```bash
d=$(mktemp -d)
sed 's/#include "phd.h"/#include <cassert>/' src/guiding_stats.cpp > "$d/stats.cpp"
c++ -O2 -std=c++17 -include vector -Isrc -Itests \
  src/{frame_reject,multistar_refine,star_find_core}.cpp "$d/stats.cpp" \
  tests/guiding/test_{frame_reject,multistar_refine}.cpp \
  -lgtest_main -lgtest -pthread -o "$d/review" &&
timeout 60 "$d/review" --gtest_brief=1
```

56 tests passed in five suites. The ordered probes above are independent proposed cases. The run exercised the upstream suites. Their lasting-shift test uses seeds 1–200, 20 warm-up frames and two 40-frame windows. Its 0.95–1.10 gain interval applies to that simulation only. Before claiming improved guiding, independently compare true field motion, mean lock offset and reported RMS under production controllers with drift and periodic error. Replay independent raw images including cloud and close neighbors to check wrong locks. A nearby interloper can satisfy the brightness rule twice.
