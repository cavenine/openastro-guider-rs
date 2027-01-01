# DESI-001 independent results review · 2027-01-01

**Accept single-image parity. Investigate the shared position failures.**
I checked the [coordinate derivation](spec-review.md) against every key,
reference and exclusion in `target/desi/measurements.json` from
`python3 scripts/desi.py`. The [upstream adapter](upstream.md), fork
driver at revision `c6a483dcfeceb6f2a3ebb637c4a261530a821b4e` of the
fork kernel, and Rust test all use the same rounded pixels, centroid mode,
(25,25) seed, radius 10, HFD limits 0 and 99, saturation 65535,
16 bits, zero pedestal and no separate raw image.

Across 1,452 cutouts, upstream and fork results agreed exactly as parsed.
Rust matched every field exactly except HFD, with a maximum absolute
difference of 1.51 × 10⁻¹⁴ pixels. The 10⁻⁹ absolute allowance for
nonzero floating outputs accommodates arithmetic roundoff at this
scale. Status, peak, found and expected zeros use exact comparison.
Changing the first x by 0.01 in memory failed comparison at GUIDE0_0/1
with expected 24.702475068248184 and actual 24.712475068248185.

All 1,304 valid references had a detection. All engines also reported
113 detections among the 148 excluded rows. I recomputed median, 95th
percentile and maximum radial differences of 0.119690, 0.314956 and
9.545440 pixels. Seven exceeded one pixel. Three were GUIDE8_1/87
(1.227), GUIDE8_1/93 (1.074) and GUIDE7_0/105 (1.040). Their cause
remains open. The four larger discrepancies are below.

I independently extracted the 120 cutouts in frames 1, 85, 87, 93, 103,
105, 112, 114, 115 and 117, frame first then sorted extension name, and
verified the 600,000 little-endian bytes and all named fork records.
This deliberate selection includes all seven large discrepancies and
a decline to zero enabled stars at 114 followed by recovery. It contains
73 valid references and 47 excluded rows. The 106 Ok and 14 LowSnr
outcomes test parity. Use the complete exposure for rates.

## GUIDE2_0 sensitivity check

The pixel at zero-based (column 35, row 27) stays between 1,254 and
1,539 counts across all 121 images. A centroid search scores centers
16 through 34 inclusive using a 3 × 3 weighted sum. That pixel affects
the score at (34,27) even though the reported peak uses only interior
samples. On frame 112 the reported peak is 170 and the finder returns
Ok at (33.6330,26.7471) against DESI (24.3660,24.4586).

I replaced only that pixel in temporary copies with the rounded median
of its eight neighbors. The pinned fork changed as follows.

| Frame | Counts before → after | Winning center before → after | Difference from DESI in pixels before → after |
|---|---|---|---|
| 85 | 1289 → 98 | (34,27) → (27,25) | 5.262 → 0.050 |
| 103 | 1289 → 91 | (34,27) → (24,23) | 8.751 → 0.326 |
| 105 | 1313 → 100 | (34,27) → (24,24) | 8.602 → 0.232 |
| 112 | 1285 → 96 | (34,27) → (24,25) | 9.545 → 0.535 |

This isolates a shared sensitivity to an isolated bright pixel.
Its physical origin remains uncertain. Preserve the unmodified images
for regression checks. Any proposed rejection or calibration rule needs
independent images with genuine compact stars and known detector defects
to test both missed stars and erroneous detections.

Reproduce the perturbation from the project root with the replay dependencies.

```sh
python3 - <<'PY'
import sys, tempfile
from pathlib import Path
import numpy as np

sys.path.insert(0, "scripts")
import desi

with tempfile.TemporaryDirectory() as tmp:
    binary = desi.star_reference.build(Path(tmp), desi.fork_source)
    for frame, name, image, ref in desi.samples():
        if name != f"GUIDE2_0/{frame}" or frame not in (85, 103, 105, 112):
            continue
        p = image.copy()
        for run in range(2):
            kernel = [1, 2, 1]
            windows = np.lib.stride_tricks.sliding_window_view(p, (3, 3))
            scores = windows[15:34, 15:34] @ kernel @ kernel
            xy = np.array(np.unravel_index(scores.argmax(), scores.shape))[::-1] + 16
            result = desi.cpp(binary, p)
            print(name, p[27, 35], xy, np.linalg.norm(result[1:3] - np.array(ref)))
            neighbors = np.delete(p[26:29, 34:37].ravel(), 4)
            p[27, 35] = np.rint(np.median(neighbors))
PY
```
