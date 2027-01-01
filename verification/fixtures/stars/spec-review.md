# STAR-001 independent expectation review

2026-12-31 · Preserve the finite examples below. I derived these results from
[FindStar](https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/star_find_core.cpp)
and checked the pinned C++ kernel separately. This review covers the specification only.
The [synthetic tests](https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/tests/star/test_star_find_synthetic.cpp)
also distinguish a removed hot pixel from a saturated star and exercise clipped sky with seeded noise.

## Hand checks

Use a 33 × 33 zero-filled 16-bit frame, zero-based (x, y) coordinates in pixels,
base (16, 16), search radius 4, centroid mode, HFD range [0, 99] px, pedestal 0
and known saturation 65535 ADU. No clock or randomness is involved.

1. Blank sky has no pixels at or above the minimum threshold of 1 ADU. Expect
   LowMass at the base with peak, mass, SNR and HFD all zero.
2. Set the center to 60 ADU and its right neighbor to 40. The smoothed response
   at center is (4 × 60 + 2 × 40) / 16 = 20, larger than the neighbor's 17.5.
   The sky contributes zero. Expect Ok, processed peak 60, mass 100 ADU,
   x = 16 + 40/100, y = 16 and nominal SNR = 100/√200 = √50.
   The closer sample carries 60 at radius 0.4. Interpolating from zero to
   half the flux gives diameter 2 × 0.4 × 50/60 = 2/3 px.
3. Supply a raw copy with the right neighbor set to 65535. Expect Saturated
   and found, with every measurement unchanged. The brightest processed
   sample alone would miss this saturation.
4. Switch the same pair to Peak. Expect Ok at (16, 16), peak and mass 60,
   SNR √30 and HFD 0.5 px. Peak skips saturation and HFD limits.
5. Reset the image and remove the raw plane. Set the central 3 × 3 square
   to 10 ADU. Of the 292 annulus samples in row order, set the first 146 to
   4 and leave 146 zero. Ordinary clipping retains both levels and rounds
   the threshold to 8. The censored-normal fit starts at mean and sigma 2.
   Updating the hidden half with the conditional first and second moments
   below 0.5 ADU gives mean 1.07383 and sigma 3.19812 after 15 iterations.
   The threshold rounds to 11, excluding the whole square. Expect LowMass,
   peak 10 and other fields as for blank sky.
6. A uniform positive frame of 20 ADU includes zero-weight pixels because
   threshold equality qualifies. The reference returns LowMass, peak 20,
   base coordinates, zero mass and HFD, and NaN SNR from 0/0. Treat a
   finite zero SNR here as an explicit correction.

The C++ probe below matched all six predictions. Compare flags, integer
values and zeros exactly. For the noninteger pair results allow 1e-12
absolute error in each reported unit. The evaluated HFD was
0.6666666666666643 px, within a few units of last place at the original
coordinate scale after subtraction. The allowance covers double rounding
at this scale. It does not bound fit accuracy on real sky.

## Decision boundaries and limits

- Clip the inclusive search square to the frame or inclusive subframe. A
  span under two samples on either axis returns Error. Peak scans the whole
  square. Centroid scans the interior with separable [1, 2, 1] weights.
  Strict improvements select the first positive maximum in row order.
  With no positive response the reference leaves the peak location at (0, 0).
- Center the measurement on that maximum. Clip to the frame or subframe,
  independent of the search square. Sky uses 49 < r² ≤ 144. Fewer than ten
  initial sky samples give LowSNR. Up to nine passes use sample variance
  and inclusive two-sigma rejection, stopping on a mean change below 0.5 ADU.
  A later count below ten keeps previous moments but uses the new count.
  Zero count rejects. Centroid refits only for a zero fraction strictly
  between 2% and 90% of the original annulus, retaining the rejection count
  for SNR. Extreme clipping can still admit false detections.
- Include r² ≤ 49 and values at least the rounded three-sigma threshold
  (minimum 1). Weight by value minus sky mean. For accepted count n and
  retained sky count b the nominal SNR is M / √(2M + σ² n (1 + 1/b)).
  If the integer smoothed peak fails to exceed threshold, clamp SNR ≥ 3
  to 2.9. Reject mass < 10 before SNR < 3, retaining base coordinates.
  Then compute position and diameter, retaining these on HFD rejection.
  A lone sample has diameter 0.5 px. For several samples interpolate in
  radius at the first cumulative mass strictly above half. Equal-radius
  samples of unequal weight can depend on unspecified sort order.
- For centroid saturation use raw values at the three brightest positive
  processed interior samples and sort again, leaving missing slots zero.
  Without raw data subtract pedestal from the maximum with floor zero.
  Known saturation uses ≥. Otherwise the top-to-third difference d must
  satisfy 191d < maximum below 12 bits or 65535d < 32 × maximum otherwise.
  Only Ok and Saturated count as found.
- [Issue #355](https://github.com/open-astro/openastro-guider/issues/355)
  leaves camera-specific gain and windowed centroids open. These examples
  establish neither physical SNR nor field accuracy. They exclude invalid
  buffers and thresholds outside the representable unsigned 16-bit range.

## Reproduce from the pinned checkout

Run from the reference root or its isolated source export. Result codes
0, 1 and 3 mean Ok, Saturated and LowMass. Columns then give found, peak,
x, y, mass, SNR and HFD.

```sh
out=$(mktemp)
c++ -std=c++17 -Isrc src/star_find_core.cpp -x c++ - -o "$out" <<'CPP' && "$out"
#include "star_find_core.h"
#include <cstdio>
using namespace star_find;
int main(){
 unsigned short p[1089]={}, r[1089]={};
 StarImage img;
 img.data=p; img.width=img.height=33;
 auto run=[&](Mode mode=Mode::Centroid){
   auto v=FindStar(img,16,16,4,mode,0,99,65535);
   printf("%d %d %u %.16g %.16g %.16g %.16g %.16g\n",int(v.result),v.found,v.peakVal,v.x,v.y,v.mass,v.snr,v.hfd);
 };
 run();
 p[544]=r[544]=60; p[545]=40; r[545]=65535;
 run(); img.raw=r; run(); run(Mode::Peak); img.raw=nullptr;
 int i=0;
 for(int y=-16;y<=16;y++) for(int x=-16;x<=16;x++){
   int d=x*x+y*y;
   p[544+y*33+x]=d<=2?10:(49<d && d<=144 && i++<146?4:0);
 }
 run();
 for(auto &a:p)a=20;
 run();
}
CPP
rm "$out"
```
