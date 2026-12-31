# GA-001 independent review

Codex phase0_review · 2026-12-31 · **Approve Correct for window progress and the two synthetic sequences below.** The gap boundary is a proposed policy for this pilot. The archive does not settle an optimal cutoff for other cadences.

## Failure

I traced `ComputeMinMoveRecs` in `src/guiding_assistant_math.cpp` at `407a47ba30c7355bc850844abafdf7c4e12e79d1`. Both spans exceed 144 seconds. For the gap, indices 0–60 equal time in seconds, then index 61 is t=121 and index 240 is t=300. The first window ends at index 61 and seeks t≤61, landing at index 60. The next ends at index 120 (t=180). Seeking t≤120 lands back at index 60. The first incorrect restart repeats [60,120] in index space, clearing the accumulator and rescanning forever. A watchdog alone cannot establish this cycle.

Run `python3 scripts/baseline.py` at the root. With GCC 15.2.0 the control returned Dec 0.2 px, and the gap exceeded one second in its own process. A crash or a normal gap return would fail that reproduction. This tests neither daemon responsiveness nor delivery of timestamps from a session.

## Proposed expectation

Use [case.json](case.json), monotonic integer seconds 0–300 inclusive, y=A sin(t) px (radians), no seed, both flags off. Compare full input with omission of 61–120 inclusive. Use A=1 and repeat with A=0.2132. Keep the long-run decision for the whole record.

Split at consecutive timestamps more than 60 s apart. Such a break exceeds the intended overlap, so avoid treating disconnected clusters as one measurement. Within each segment include the first endpoint at least 120 s from the start, accepting a shorter final window only if it spans at least 96 s. Stop the segment on its last sample. Otherwise take the last sample at or before endpoint minus 60 s, advancing at least one index beyond the prior start. Every scan advances its end or finishes a window, and each restart strictly advances its start. Total starts cannot exceed sample count. A segment too short contributes nothing. If no window qualifies, report insufficient data.

For the gap the 0–60 s segment is rejected. The next expected start is index 61 (t=121). The archive's stats-1 suggests a shorter break threshold around 30 s, which gives identical segments here. Shorter gaps and sparse samples need separate review.

## Independent calculation

The table uses A=1. Times and zero-based indices include both endpoints. I used centered least squares and sample standard deviation. To isolate progress I retained the unusual scatter calculation in `src/guiding_stats.cpp` (`AxisStats::GetLinearFitResults`). It updates a running residual mean using the final count each time. This differs from ordinary residual scatter and remains open under stats-6. For each window take the smaller of sample sigma and the kernel's fit statistic, then the minimum across windows.

| Input | Time (s) | Indices | n | Sample sigma (px) | Fit statistic (px) |
|---|---|---|---:|---:|---:|
| Full | 0–120 | 0–120 | 121 | 0.7071953833057562 | 0.7102677308784183 |
| Full | 60–180 | 60–180 | 121 | 0.7088740802538289 | 0.7334709924061609 |
| Full | 120–240 | 120–240 | 121 | 0.7109633615570711 | 0.8009600151840315 |
| Full | 180–300 | 180–300 | 121 | 0.7126865985090777 | 0.8812866628420583 |
| Gap | 121–241 | 61–181 | 121 | 0.7125709992840856 | 0.9740367639488899 |
| Gap | 181–300 | 121–240 | 120 | 0.7119767418316091 | 0.9474041621733148 |

Recalculate from the project root with this standalone check on the specified windows.

```sh
python3 - <<'PY'
from math import floor, fsum, sin, sqrt
from statistics import mean, stdev
for starts in [(0, 60, 120, 180), (121, 181)]:
    for A in (1, 0.2132):
        estimates = []
        for first in starts:
            t = range(first, min(first+120, 300)+1)
            y = [A*sin(i) for i in t]
            x = [i-mean(t) for i in t]
            m = fsum(i*j for i,j in zip(x,y))/fsum(i*i for i in x)
            r = [j-mean(y)-m*i for i,j in zip(x,y)]
            center, ss = r[0], 0
            for v in r[1:]:
                delta = v-center
                ss += delta**2
                center += delta/len(t)
            fit = sqrt(ss/(len(t)-1))
            print(first, len(t), stdev(y), fit)
            estimates.append(min(stdev(y), fit))
        best = min(estimates)
        rounded = (floor(best*1.65/0.05)+1)*0.05
        credible = rounded*3.87 <= 1.25
        dec = rounded if credible else 0.2
        print(A, best, rounded, credible, dec, max(0.1, 0.65*dec))
PY
```

At 3.87 arcsec/px the multiplier is 1.65. The positive C++ rounding expression selects the next 0.05 px step. Both unit signals give 1.20 px, or 4.644 arcsec, exceeding 1.25 arcsec. Both must return fallback Dec 0.2 and RA 0.13 px with seeingBased false.

The smaller signal straddles the 0.25 px rounding boundary. Full and gap best estimates are 0.15077405572078723 and 0.15179344135849906 px. Multiplied values are 0.2487771919392989 and 0.2504591782415234 px. Both pass the credibility check after rounding. Require seeingBased true and (Dec, RA) of (0.25, 0.1625) and (0.30, 0.195) px respectively. Merely forcing progress while retaining the cross-gap 60–180 s window admits sample sigma 0.7099491425226905 at unit amplitude and yields 0.25 instead of 0.30 px for the smaller gap signal.

Require exact indices, counts and flags. Allow absolute 1e−12 px for estimates and recommendations to cover sin and summation rounding over up to 121 samples, far below the nearest decision boundary. The one-second timeout is a test guard. Check termination and all returned fields separately.

The workspace check reproduced the historical results with no Rust behavior tests. Next use both amplitudes in the future Rust comparison and verify daemon liveness separately. Neither physical seeing accuracy nor a production gap cutoff follows from this review.
