# HYS-001 independent review

Codex phase0_review · 2026-12-31 · **Approve Preserve for the isolated kernel.**

At revision `407a47ba30c7355bc850844abafdf7c4e12e79d1`, `src/guide_algorithm_kernels.h` initializes lastMove to zero. The driver value-initializes it again before outputs 4, 5 and 8. From `HysteresisResult` in the corresponding .cpp, I evaluated the ordered inputs in [case.json](case.json) independently in Python binary64. No time or seed enters. With incoming state s and offset x in pixels, blend b = 0.9 × x + 0.1 × s. Store and return 0 if |x| < 0.2, otherwise store and return 0.7 × b.

| Output | x (px) | s (px) | b (px) | Expected correction (px) |
|---|---:|---:|---:|---:|
| 1 | 1 | 0 | 0.9 | 0.63 |
| 2 | 0.1 | 0.63 | 0.15300000000000002 | 0 |
| 3 | 0.2 | 0 | 0.18000000000000002 | 0.126 |
| 4 | -1 | 0 | -0.9 | -0.63 |
| 5 | 0.19999999999999998 | 0 | 0.18 | 0 |
| 6 | 0.2 | 0 | 0.18000000000000002 | 0.126 |
| 7 | 0.20000000000000004 | 0.126 | 0.19260000000000005 | 0.13482000000000002 |
| 8 | -0.19999999999999998 | 0 | -0.18 | 0 |
| 9 | -0.2 | 0 | -0.18000000000000002 | -0.126 |
| 10 | -0.20000000000000004 | -0.126 | -0.19260000000000005 | -0.13482000000000002 |

Python math.nextafter at ±0.2 toward zero and away confirms the adjacent inputs. Step 2 clears history despite its nonzero blend. Equality passes on both sides. Skipping reset before 4 would yield about −0.62118 px. The later resets are masked by immediate suppression.

Require ten outputs and exact numeric equality (either sign of zero), with separate binary64 operations in source order and no contraction. No transcendental or platform-dependent calculation warrants slack here. A temporary change to 0.13482 first differed at step 7 from 0.13482000000000002.

Run `python3 scripts/baseline.py` from the project root and compare the report to the table. All ten agreed under GCC 15.2.0 in `python3 scripts/check.py`. The Rust suites had zero tests. Next compare the Rust kernel against this table when authorized. Session reset delivery needs separate coverage.
