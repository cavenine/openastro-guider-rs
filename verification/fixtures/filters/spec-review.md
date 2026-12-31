# Phase 2 filter specification review

Codex filter_spec · 2026-12-31 · **Approve Preserve for the examples below.** This is a source and calculation review before implementation. The verdict excludes candidate code, captured fixtures, settings persistence, nonfinite values and physical performance.

I inspected [407a47ba30c7355bc850844abafdf7c4e12e79d1](https://github.com/open-astro/openastro-guider/tree/407a47ba30c7355bc850844abafdf7c4e12e79d1). Reproduce the source review from the Rust project root with the following command.

```sh
for file in src/guide_algorithm_{identity,lowpass,lowpass2,lowpass_math,zfilter}.{cpp,h} src/{guiding_stats,zfilterfactory}.{cpp,h} tests/algorithms/test_guide_algorithm_{math,lowpass}.cpp tests/zfilter/test_zfilter.cpp
do
    git -C ../openastro-guider show "407a47ba:$file"
done
```

Each sequence starts at reset. Inputs and returned corrections are signed offsets in pixels on one axis. Each call advances one sample, with no clock, seed or synthetic sample for a missing observation. All minima are nonnegative. An explicit minimum change keeps history. Compare gates, counts, resets and discrete decisions exactly.

## Identity

The wrapper copies its argument and reset does nothing. Compare the binary64 bits of every finite input directly with the output. In order, use `[+0.0, 1.5, -3.7, 1e6, -0.0]`, reset, then `[-0.0, +0.0, 2^-1074, -2^-1074, f64::MAX, -f64::MAX]`. The signed-zero bit patterns are 0 and 0x8000000000000000. The historical test mirrors the formula and misses the zero sign. Replacing the final negative zero before reset with positive zero must fail at measurement 5.

## Lowpass

The defaults are minimum 0.2 and slope weight 5. Weight may be zero and has no setter upper bound. Reset inserts ten zeros at indices 0 through 9. Append at index 10, take the sixth sorted value of all eleven, then remove the oldest. For the ten survivors the least-squares slope in pixels per sample is the sum of offsets weighted by their centered indices (−4.5 through 4.5), divided by 82.5. Add weight times slope to the median. A strictly larger magnitude than the input selects the original signed input. There is no opposite-sign veto. Finally an input magnitude strictly below minimum returns positive zero. Even vetoed samples enter history.

- With defaults a first 1 gives 5 × 4.5 / 82.5 = 3/11. After reset a first −1 gives −3/11.
- At weight zero, six successive ones produce five zeros then 1. Five ones still leave six zeros in the median window. Follow with −1 to get +1 at equal magnitude, then −0.5 to get −0.5 by clamping.

## Lowpass2

Start empty with index and consecutive rejects zero. The minimum defaults to 0.2 and aggressiveness defaults to 80 percent. Divide by 100 for attenuation. The setter allows nonnegative values including over 100, so a universal magnitude bound would be incorrect. Valid aggressiveness and Lowpass weight changes preserve state.

Append first and retain at most ten samples. The first three candidates equal attenuated input. From the fourth sample, magnitude strictly above four minima uses attenuated input and clears history, index and rejects. Otherwise multiply least-squares slope by retained count then attenuation. Set that candidate to zero if its product with input is negative. For every path a candidate larger in magnitude than input selects attenuated input and increments rejects. **The fourth consecutive clamp clears state** because the source tests greater than three despite the diagnostic name. An unclamped step clears the streak. Apply the same final input gate as Lowpass.

At minimum 0.25 and 80 percent, `[-1, -1, -1, 0.25, 0.25, 0.25, 0.25, 0.5]` gives `[-0.8, -0.8, -0.8, 0.2, 0.2, 0.2, 0.2, 0.4]`. The fourth through seventh slopes are 0.375, 0.375, 9/28 and 15/56. Every candidate exceeds 0.25. Verify retained counts 4, 5, 6, 0 then 1 to distinguish an early reset. With the same settings, `[1, 1, 1, 1, 1.25, 0.25]` yields `[0.8, 0.8, 0.8, 0, 1, 0.2]`. Equality at four minima fits the constant signal and the next input dumps it.

For both lowpasses compare ordered binary64 calculations exactly apart from zero sign. The source updates sums by addition then subtraction and fits with (nΣxy − ΣxΣy)/(nΣxx − (Σx)²) using increasing indices. Recomputing centered sums can change rounding near a strict threshold. For the short hand calculations above allow 1e−15 absolute on nonzero values for final division and multiplication rounding. This does not bound long-run cancellation.

## ZFilter

The guider uses order four, minimum 0.1 and exposure factor 2 by default. Factor must be at least 1. Assigning it rebuilds and resets even for the same value. The period P is four times the factor. Use Butterworth below P = 6 and Bessel at and above it. The factory tests exercise an ordinary lowpass. The guider additionally feeds back the sum of emitted corrections.

I independently calculated the following responses in Python using real quadratic factors for conjugate poles. For Butterworth take unit poles at 5π/8 and 7π/8. For Bessel use the two upper-half-plane entries starting at index 4 in the pinned factory table. Map each pole p to u = (1 + p tan(π/P))/(1 − p tan(π/P)). Multiply the two polynomials [1, −2 Re(u), |u|²] to obtain denominator D in ascending delay. Gain G is 16 divided by the product of their values at unity.

Start with zero histories and sum S = 0. Prepend (input + S)/G to the input history. Dot the newest five values with [1, 4, 6, 4, 1] and subtract the previous four filtered outputs weighted by D[1..4], newest first. Store this filtered output even if gated. Emit output minus S unless that difference has magnitude strictly below minimum, in which case emit positive zero. Add only the emitted correction to S.

| Factor | Corrections for [1, 0, 0, 0, 0, 0] at minimum 0.1 |
| --- | --- |
| 1 | 0, 0.375923405735178, 0.177613902093133, −0.166983197700883, −0.106874572590057, 0.150852522112537 |
| 1.5 | 0, 0.255472008111269, 0.174217036803149, 0, −0.151030628188684, 0 |
| 2 | 0, 0.137847384941434, 0.153893443448119, 0, 0, 0 |

For factor 2 and minimum zero, the first two responses become 0.027483670999553 and 0.111119066113493. Require exact suppressed zeros and finite nonzero values within 1e−12 px absolute for these short traces. This allows rounding from trigonometry, complex division, polynomial expansion order and six recurrence steps while remaining far below the smallest nonzero correction. The factory's settled-response tolerance of 1e−6 tests a different observable. No setter upper bound establishes stability at large factors where evaluating D at unity suffers cancellation.

## Handoff

`python3 scripts/check.py` passed locally for the existing workspace and historical pilots during review. That run did not exercise these four specifications. Next check the executable traces against these predictions, inject a deliberate mismatch and review candidate behavior separately.
