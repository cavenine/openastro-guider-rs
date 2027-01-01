# Phase 4 reference and comparisons

[OpenAstro Guider c6a483d](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e) includes the [newer fixes](../../fork-review.md). Routine tests use local data.

## STAR-001 · Locate and measure

Run `cargo test --locked -p guider-stars --test stars`. To rebuild [the 18 observations](observed.json), run `python3 scripts/star_reference.py` with GUIDER_CPP set to a checkout containing that commit. The [driver](../../reference/stars.cpp) runs the fork kernel in isolation. The [independent specification](spec-review.md) and [implementation review](implementation-review.md) identify the measurements and exceptions.

Each case supplies width, height, integer seed x and y, search radius, peak-mode flag, lower and upper half-flux diameter, saturation limit, bit depth, pedestal and a raw-plane flag. Data and optional raw planes contain row-major unsigned camera counts. Observations give status, local x and y in pixels, processed peak, mass, nominal SNR, half-flux diameter in pixels and found flag. No timing or random seed applies.

The [image corpus](../image/README.md) supplies the Palomar and synthetic field samples. The 41×41 simimage.fit crop at (452,56) uses the fork's own golden source. The crop includes the search and measurement support. See [notices](../../../THIRD_PARTY_NOTICES.md). Exact flags and zeros, 10⁻¹² for small examples and 10⁻⁹ absolute for sums and derived values on the three larger cases allow floating-point rounding. A temporary pair x change from 16.4 to 16.5 must fail before restoration.

Stable row order resolves radius ties. A blank search cannot draw aperture flux from the origin. A flat field reports finite zero SNR. For known limits the raw plane wins, followed by the frame mask and pedestal-adjusted peak. Keep the frame threshold consistent with the search setting. For unknown limits supply the raw plane after calibration. Peak mode retains the fork's limited behavior. Calibrated camera SNR and alternate centroid weighting remain research questions.
