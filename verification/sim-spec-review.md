# SIM-001 · Independent limits for the identity loop

Codex sim_spec · 2026-12-31 · Base `081d05128551878bdd2138e0c4301431e0e8a8d9`

**Approve these targets for the specified 120 samples.** Derived before running either candidate. The [pulse review](session-pulses.md) supplies the axis signs, nearest-ms rounding and caps. These are synthetic acceptance limits for this schedule. They give no stability guarantee for another cadence, gain, controller, plant or noise level.

## What to score

At exposure midpoint k, add the disturbance below to the cumulative signed motion delivered through k−1. Start at zero with a fixed lock. Include the signed dither step in the rendered residual exactly once. West and South subtract positive RA and Dec respectively. Use the resulting true offset before seeing or image noise for every score, even during blank frames. Count all 120 samples equally. Take RMS about zero without removing the mean. Radial distance is the Euclidean norm.

| Inclusive limit | RA | Dec | Radial |
|---|---:|---:|---:|
| RMS (px) | 0.17 | 0.19 | 0.25 |
| Peak (px) | | | 0.93 |

Recovery starts at the first of three consecutive valid samples at radial distance ≤0.25 px. Report both start and confirmation. Measure elapsed time from the event midpoint at 2 s per index. Require valid measurements on all nonblank frames and no correction on blanks. Reject any unexpected loss or nonfinite value.

| Event | Latest start | Latest confirmation |
|---|---:|---:|
| Wind removed at 23 | 24 (+2 s) | 26 (+6 s) |
| No motion from pair at 35 | 37 (+4 s) | 39 (+8 s) |
| Dither at 60 | 61 (+2 s) | 63 (+6 s) |
| First blank at 80, second at 81 | 83 (+6 s) | 85 (+10 s) |

## Independent envelope

Require seeing ≤0.04 px per component in magnitude and **total** measured minus true error ≤0.08 px per component on every observed frame, including rendering and centroid errors. Check this premise separately. A failed premise invalidates the comparison. Use identity feedback on both axes with no extra suppression or software backlash compensation.

On a successful cycle, full correction cancels the measured offset up to half a millisecond of rounding. A pulse shorter than 4 ms can lose up to 3 integer ms of motion. Allow Dec up to another 12 ms of lost travel for backlash on any cycle, even if slack persists or resets at reversal. Adding these losses covers stiction applied either before or after slack. The error remaining against the current disturbance is bounded componentwise by

- RA, 0.08 + (0.5 + 3) × 0.004 = 0.094 px
- Dec, 0.08 + (0.5 + 3 + 12) × 0.005 = 0.1575 px

For the next midpoint add the absolute disturbance change since the last successful update j. Hold j across the one failed pair and the blanks. A zero-duration command still counts as a successful update on a valid ordinary frame. Allow the full error budget at j = 0 even if initialization produces no pulse. The largest component bounds are 0.64925 and 0.64951 px rounded upward. Even adding 0.08 px measurement error keeps both below the available 300 × 0.004 = 1.2 px and 250 × 0.005 = 1.25 px. Thus by induction from zero, saturation cannot invalidate the bound.

Run this calculation with Python 3 on standard input. It uses no candidate output, random seed or simulated controller.

```python
from math import hypot, pi, sin, sqrt
def field(k):
    w, t = 20 <= k <= 22, k >= 60
    return .35*sin(pi*k/20)+.01*k+.45*w+.6*t, .008*k-.35*w-.5*t
x, y, r = [0.], [0.], [0.]
j = 0
for k in range(1,120):
    a,b = field(k)
    c,d = field(j)
    x.append(abs(a-c)+.094)
    y.append(abs(b-d)+.1575)
    r.append(hypot(x[k], y[k]))
    if k not in (35,80,81):
        j = k
for v in (x,y,r):
    print(sqrt(sum(z*z for z in v)/120), max(v))
print([k for k,z in enumerate(r) if z>.25])
```

I obtained RMS 0.160320, 0.185413 and 0.245113 px rounded upward to six decimals. Peak radial bound was 0.918354 px rounded upward. The gates use outward hundredths with an extra 0.01 px margin on peak. Only indices 20, 23, 36, 60, 81 and 82 can exceed 0.25 px. The table permits those excursions and requires recovery immediately afterward. As a negative control, suppressing all output gives a final Dec offset of 0.452 px and RA above 1.7 px, which must fail peak.

## Timing budgets

A frame is ready 600 ms after midpoint (half a 1000 ms exposure plus 100 ms readout). Allow 20 ms dispatch and 30 ms response per issued axis, with RA complete before Dec dispatch. From readiness, first dispatch is due by 20 ms and second by 20 + 30 + 300 + 20 = 370 ms. Completion is due by 370 + 30 + 250 = 650 ms. These correspond to 620, 970 and 1250 ms after midpoint. The next exposure starts 1500 ms after midpoint, leaving 250 ms spare. Check actual ordering and durations even when one axis is skipped.

Separately budget **≤20 ms measured runtime** from each ready image to first command emission or a decision to issue none. This allocates the first simulated dispatch slot to computation. Include centroiding and planning, exclude startup, rendering, artificial delays and equipment waits. Use a monotonic clock, report the maximum and offending frame, build mode and host context. Measure each engine separately. Injected time alone cannot demonstrate runtime compliance. This local benchmark does not establish a hardware deadline.
