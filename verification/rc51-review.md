# SESSION-003 · RC51 independent review · 2026-12-31

**Preserve the open-loop comparison.** Rust and the pinned C++ benchmark agree on every exception. Neither replay establishes equipment delivery, actual latency or closed-loop tracking performance. Keep delivery causes unresolved.

Run `GUIDER_CPP=$PWD/target/fork.git python3 scripts/check.py --only rc51` from the project root. Separate controller and pulse checks now replay the same log. The original test passed on five sessions and 1,357 mount rows in log order, with elapsed seconds checked within each session. The source is `tests/benchmark/fixtures/rc51_guidelog_2026-11-22.txt` at `c6a483dcfeceb6f2a3ebb637c4a261530a821b4e`. I compared the local benchmark and kernel sources and fixture with that revision. For the independent run I built the fork's `guide_log_replay_main.cpp` with GCC in C++17 mode and the fork's test header for `guiding_stats.cpp`. Temporary diagnostics in `guide_log_replay.cpp::Reproduce` printed the line and axis at each ambiguous step, unsent pulse and change of frame policy. Running with `--mismatches` showed no unexplained differences.

## How to interpret the differences

The 16 fast recenters bypass the controllers. Of 2,682 remaining axis steps, 2,677 match directly within the benchmark's 0.002 px allowance for printed input, output and accumulated state. All five exceptions are at the 0.080 px minimum move. Each logged correction is zero. Moving the printed input 0.0005 px toward zero selects that branch in both implementations. A smaller move inside the rounding interval also falls below threshold.

| Log line | Axis | Printed input (px) | Rust before adjustment (px) |
|---|---|---:|---:|
| 512 | Dec | 0.080 | 0.060 |
| 860 | RA | 0.080 | 0.072127 |
| 924 | Dec | 0.080 | 0.060 |
| 1366 | Dec | −0.080 | −0.060 |
| 1514 | Dec | −0.080 | −0.060 |

Pulse comparisons use the logged corrections independently of the controller output. Match direction and allow 1 ms plus the ceiling of planned milliseconds times 0.0005 divided by the printed rate in px/s (RA 1.196, Dec 1.067). This follows the benchmark's allowance for distance and rate rounding.

| Log line | Planned pulse | Logged duration |
|---|---|---:|
| 280 | 69 ms W | 0 ms |
| 503 | 140 ms S | 0 ms |
| 595 | 555 ms S | 0 ms |
| 740 | 2,500 ms W and 2,500 ms N | Both 0 ms |
| 804 | 88 ms E | 0 ms |
| 1110 | 81 ms E | 0 ms |

Exclude these seven axis observations from duration matches. Only lines 280 and 740 immediately precede explicit session ends. The log cannot settle why the pulses were absent. Of the other 2,707 axis observations, line 1494 alone needs the previous policy. After disable at 1493, RA logged 120 ms E while Dec logged zero, consistent with the disabled policy on Dec. Re-enable at 1679 needs no exception. Treat this as an axis-specific observation, without inferring the timing of the whole frame.

## Comparator check

In a temporary copy I changed the logged RA duration at line 503 from 125 to 305 ms. The test failed there against the planned 125 ms E. Changing it to zero instead passed with eight unsent pulses in the initial version. The fork's `test_guide_log_replay.cpp` allows up to ten unsent pulses across this run.

**Finding resolved.** I checked the revised assertions against the independent results above. They pin all five threshold locations and axes, all seven missing and one in-flight signed durations by location and axis, and 16 recenters. Repeating the zero-duration mutation now fails with the extra entry `(503, 9, -125)`. The unchanged fixture passed the focused rerun. The workspace and historical reference checks in `python3 scripts/check.py` also passed during review.
