# Predictive PEC specification review

Codex pec_spec · 2026-12-31 · Phase 2

**Verdict.** The startup, covariance and projected prediction examples below have independent numerical expectations. They can test isolated kernels. End-to-end parity, long-session learning, physical dither direction and prediction timing remain open. No Rust result or historical run was used to set these numbers.

## Reference scope

I checked the working file contents against the pinned objects at [407a47ba30c7355bc850844abafdf7c4e12e79d1](https://github.com/open-astro/openastro-guider/tree/407a47ba30c7355bc850844abafdf7c4e12e79d1). In `contributions/MPI_IS_gaussian_process/` the relevant sources are `src/gaussian_process_guider.{cpp,h}`, `src/gaussian_process.cpp` and `src/covariance_functions.cpp`. At the project root see `src/guide_algorithm_gaussian_process.cpp` lines 586–611 and 746–778, `src/guider.cpp` around 280 and `src/mount.cpp` around 1421. The wrapper uses primary-star SNR and requested exposure in seconds. Blocked updates return zero. Dark tracking bypasses the measured path.

The reference tests in `tests/gaussian_process/` provide useful examples. In `gp_guider_test.cpp`, the projection and drift tests allow 0.3 and 0.2 px respectively. The irregular sampling test injects 8192 noisy timestamps across 20000 s of a single 300 s wave and checks period within 1 s. A stale window could still recover this period. The prior and covariance checks in `gaussian_process_test.cpp` and positive aggregate improvement checks in `guide_performance_test.cpp` do not establish frame-level accuracy through a phase change.

## Controller and history

- In `result` and `UpdateGP`, a slot initially holds zero control. Each normal call records its residual and SNR variance, fits using **previous** slots only, then stores the new correction in the next slot. Reconstruct gear error at each sample by adding controls through that slot to the residual. For residuals [1, 0.5, −0.25] px and incoming controls [0, 0.5, 0.25] px, expect [1, 1, 0.5] px. The variance in px² is `(2.1752 / (max(SNR, 3.4) − 3.3) + 0.5)²`.
- Startup fixture, after reset, 2 s cadence from zero, SNR 20, proportional gain 0.5 and minimum 0.25 px. Feed [0, 0.125, −0.125, 0.25, −0.25, 1, −1, 0, 0.5, 0] px. Expect [0, 0, 0, 0.125, −0.125, 0.5, −0.5, 0, 0.25, 0] px exactly. All operations on these values are binary-exact. Reset and repeat. A strict minimum suppresses only smaller magnitudes.
- From slot 11, add prediction gain times projected endpoint difference to proportional control. The minimum suppresses the reactive and hysteresis terms only. Ramp from hysteresis to this sum with weight elapsed gear time divided by required inference duration, reaching full weight at equality. Historical hysteresis uses gain times 90% current residual plus 10% second-last slot control. With controls stored ahead, this is the command from two calls ago. A directed check with the ten startup inputs above, call 11 input 1 px, zero prediction gain and inference duration 38 s gives midpoint 19 s, hysteresis 0.4625 px and blended 0.48125 px. Allow 1e−14 px for decimal roundoff with injected exact times.
- `deduceResult` inserts a zero residual with variance 10000 px². It returns zero unless both slot count exceeds ten and elapsed gear time strictly exceeds the inference duration. Then it uses the projected difference without the measured path's gain. Dark steps continue from the preceding prediction endpoint. Measured steps restart from the measurement timestamp.

## Independent numerical check

Use all three points at [0, 30, 60] s with [0, 1, 0] px and unit noise variances. Set SE0, periodic and SE1 scales to 20, 10 and 5 s, their signal parameters to 2, 3 and 1, and the period to 60 s. The reference squares the signal parameters despite the variance names. The periodic scale becomes `4 sin(π × 10/60) = 2`. The full training covariance adds SE1 and the supplied diagonal noise to the projected kernel. Its diagonal is 15 px² versus 13 px² for projection.

The affine basis removes offset and slope. The only remaining contrast is q = (−1, 2, −1). In the system Kα + Xβ = y with Xᵀα = 0, α must equal q times 2/(qᵀKq). Symmetry makes the fitted slope zero. Taking the difference of the projected rows at 30 and 0 s therefore gives **0.7779002861055679 px**. Adding 1 + t/8 px to every observation increases that difference by 3.75 px. Reversing the endpoints negates it. Allow 1e−12 px absolute error for this small well-conditioned solve, giving room for floating-point factorization and transcendental rounding while resolving omission of SE1 or noise. This tolerance does not cover long histories.

Reproduce from the repository root with Python 3.

```sh
python3 - <<'PY'
from math import exp, sin, pi
def projected(d):
    return 4*exp(-0.5*(d/20)**2) + 9*exp(-2*(sin(pi*d/60)/2)**2)
def full(d):
    return projected(d) + exp(-0.5*(d/5)**2) + (d == 0)
print(full(0), projected(0),
      2*(3*projected(0)-4*projected(30)+projected(60))
      / (6*full(0)-8*full(30)+2*full(60)))
PY
```

Observed output was `15.0 13.0 0.7779002861055679`. For larger histories `inferSD` ranks inputs by full covariance at the target before fitting the affine trend and GP. Test subset selection separately with distinct scores. A full solve cannot establish tie handling.

## Investigations

These scenarios address [control-1, control-5 and control-6](../../audit.md). The December 31 audit's `findings-ranked.txt` qualifies the onset of harm and the timing estimate. I read the text only. Its measurements are leads for experiments.

### control-1 · Grid and raw history

`regularize_dataset` integrates onto 5 s cells starting at −5 s, initially from zero, and takes the first 2048 completed cells. A sample inside a cell advances the time without updating the previous value. A crossing can also lose the remainder after the boundary. For samples at [0, 2, 5] s with [0, 2, 5] px, the exact linear average on [0, 5] is 2.5 px. The historical calculation yields (2 + 7.5)/5 = 1.9 px at center 2.5 s. This first difference follows directly from trapezoid areas. Allow 1e−14 px for this short example. Avoid treating the 1.9 px as the desired physical average.

The 2049th completed cell at 10240 s is discarded. Raw storage has 8192 slots including the pending control. With a late first retained sample, integration still starts from the synthetic origin. A long fabricated ramp can displace actual data. The period estimator removes a regularized linear fit, applies a Hamming window and 4096-point FFT, masks periods over 1500 s, refines an interior peak and blends 1% of the estimate into the old period. GP inference uses the undetrended grid. A 300 s estimate against 400 s should update to 399 s.

Proposed replay at each of 1, 2 and 3 s cadence for 9 h, zero controls, SNR 100, zero noise, uses a 1 px sine of period 320 s until 11520 s then 256 s, with phase zero at the switch. Both periods divide the switch time. Inspect one step before, at and after each capacity boundary and again after a complete new window. Require the newest completed cell to remain represented in a corrected rolling grid and compare its average to direct piecewise-linear integration over the retained samples. Record period estimates, saved period, projected differences and residual RMS separately. Sampling a constant-period wave alone cannot detect frozen learning. The audit reports no visible failure at 3 s in nine hours. No single onset time or acceptable closed-loop RMS follows from the capacities.

### control-5 · Dither direction and settling

The lock displacement is new minus old position, transformed to mount coordinates. Historical `GuidingDithered` adds amount divided by normalized RA rate to gear time. Feed +4 px at 2 px/s then −4 px at the same rate. Historical offsets are +2 and 0 s exactly. During dither a measured call advances dark state but returns proportional control even below minimum. For the startup settings, 0.125 px returns 0.0625 px. Successful settle still leaves one such call before normal processing resumes. Failed settle leaves the ten-call fallback countdown running. Reset clears offset and countdown. Include a negative shift larger than cadence to expose nonmonotonic gear timestamps.

To resolve physical sign, independently trace signed lock displacement through a calibrated RA pulse to actual worm advance. Compare both signs on a known wave near a zero crossing with equal positive and negative moves, including a mirrored calibration. Cancellation alone passes either sign. Keep the historical sign separate from a physical acceptance rule until that mapping is verified.

### control-6 · Timing

With successive result calls at 0 and 2.5 s, a requested exposure of 2 s and no offset, the historical measurement midpoint is 1.25 s. Subset selection targets 3.5 s and prediction ends at 4.5 s. This is a 3.25 s interval on the measured path once trained. A constant 0.125 px/s drift would contribute 0.40625 px before weighting. The historical selector omits the dither offset while the prediction endpoint includes it.

An independent timing review should compare exposure-weighted error and effective pulse time on a known drift and sinusoid, varying readout and pulse latency separately. Obtain timestamped exposure starts, ends, decisions and pulse completions for validation. Requested duration alone cannot establish the physical target or justify a fixed percentage adjustment.

## Handoff

`python3 scripts/check.py` passed the existing workspace and historical pilots during review. They supplied no Predictive PEC differential evidence. Next, capture bounded deterministic traces with injected time and record the first differing sample, expected value and actual value for each comparator, including a deliberate mismatch. The replay proposals above remain unexecuted. This review adds no production or test code and measures no new coverage.
