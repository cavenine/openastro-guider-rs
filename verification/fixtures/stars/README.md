# Phase 4 reference and comparisons

[OpenAstro Guider c6a483d](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e) includes the [newer fixes](../../fork-review.md). Routine tests use local data.

## STAR-001 · Locate and measure

Run `cargo test --locked -p guider-stars --test stars`. To rebuild [the 18 observations](observed.json), run `python3 scripts/star_reference.py` with GUIDER_CPP set to a checkout containing that commit. The [driver](../../reference/stars.cpp) runs the fork kernel in isolation. The [independent specification](spec-review.md) and [implementation review](implementation-review.md) identify the measurements and exceptions.

Each case supplies width, height, integer seed x and y, search radius, peak-mode flag, lower and upper half-flux diameter, saturation limit, bit depth, pedestal and a raw-plane flag. Data and optional raw planes contain row-major unsigned camera counts. Observations give status, local x and y in pixels, processed peak, mass, nominal SNR, half-flux diameter in pixels and found flag. No timing or random seed applies.

The [image corpus](../image/README.md) supplies the Palomar and synthetic field samples. The 41×41 simimage.fit crop at (452,56) uses the fork's own golden source. The crop includes the search and measurement support. See [notices](../../../THIRD_PARTY_NOTICES.md). Exact flags and zeros, 10⁻¹² for small examples and 10⁻⁹ absolute for sums and derived values on the three larger cases allow floating-point rounding. A temporary pair x change from 16.4 to 16.5 must fail before restoration.

Stable row order resolves radius ties. A blank search cannot draw aperture flux from the origin. A flat field reports finite zero SNR. For known limits the raw plane wins, followed by the frame mask and pedestal-adjusted peak. Keep the frame threshold consistent with the search setting. For unknown limits supply the raw plane after calibration. Peak mode retains the fork's limited behavior. Calibrated camera SNR and alternate centroid weighting remain research questions.

## STAR-002 · Recover the primary

Run `cargo test --locked -p guider-stars --test tracking`. The [independent probes](tracking-review.md) follow #261 and #342 through loss, the five-second wait and cloud clearing. The [recheck](tracking-verdict.md) covers three exposure-history regressions. Pass detections in capture order. The caller decides when jump checking applies and supplies the guiding average. Keep the last accepted seed on loss.

## STAR-003 · Measure field displacement

Run `cargo test --locked -p guider-stars --test field -- --nocapture`. The [tests](../../../crates/guider-stars/tests/field.rs) start with selected seeds. The finder receives stable indices, even after a rejection removes a star (#262). It must handle usable image bounds. After a lock move, remeasure at the original separation and establish fresh references. The [ordered probes](tracking-review.md) define the 0.4375 px weighted result when the primary reports only 0.25 px (#343). The follow-up correction divides each discrepancy by the frame count directly. Multiplication by the reciprocal admitted an extra star at the 0.08 px boundary.

### Known motion

Twenty 128×48 synthetic images have sky level 100, peak amplitude 20000 and Gaussian width 1.4 px per axis. The field moves from +0.300 to +0.338 px in X with Y fixed at −0.125 px. To isolate centroid jitter, X offsets alternate by ±0.04 px on the primary, with half and quarter amplitudes of opposite sign on the two companions. Each measurement uses the image pixels. Truth comes from the generator. All values are in pixels.

| Signal | Mean X from lock | Mean Y from lock | RMS distance from lock | RMS error against truth |
|---|---:|---:|---:|---:|
| Injected | 0.319000 | −0.125000 | 0.342810 | 0 |
| Primary | 0.319015 | −0.125024 | 0.345044 | 0.040005 |
| Three stars | 0.319088 | −0.125013 | 0.342903 | 0.003251 |

RMS uses the square root of the mean squared vector length. The 0.01 px allowance equals the smallest injected jitter amplitude. This deliberately favorable cancellation checks signed displacement and averaging. Another probe exercises 0.09 px disagreement and fallback after four primary misses.

### Sustained shift

The [fork experiment](https://github.com/open-astro/openastro-guider/blob/c6a483dc/tests/guiding/test_multistar_refine.cpp#L609-L647) supplies the 0.95–1.10 acceptance interval. Rust uses independent Box–Muller draws with seeds 1–200, noisy initial references and noisy measured positions, 20 warm-up frames and two 40-frame windows. Compare the difference of mean projections along the injected direction after subtracting common motion, divided by shift. Across 2, 3 and 9 stars, common noise of 0 or 0.1 px per axis and six shifts from 0.1 to 0.8 px, all 36 gains fell between 1.0004 and 1.0309. This checks response to persistent motion. The separate image probe tests centroid extraction.

Keep [star-1](../../audit.md) open for closed-loop validation with real seeing, close neighbors, drift and periodic error. Automatic selection near calibration edges (#140), camera-specific SNR and centroid weighting (#355), session timing and physical lock recovery still need evidence.
