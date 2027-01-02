# Real guide images from DESI DR1

On January 1, 2027 we compared the same 1,452 guide-star cutouts in Rust, OpenAstro Guider and PHD2. All three returned identical positions and detection decisions. **They also shared seven disagreements larger than a pixel with DESI.** These comparisons measure single-image behavior. DESI's estimate is an independent measurement with its own uncertainty. This test cannot establish tracking accuracy, correction quality or Phase 10 readiness.

## Source and reuse

[DESI Collaboration et al., Data Release 1 of the Dark Energy Spectroscopic Instrument](https://arxiv.org/abs/2503.14745), [exposure 83540](https://data.desi.lbl.gov/public/dr1/spectro/data/20210405/00083540/), night 20210405. See [DESI terms](https://data.desi.lbl.gov/doc/acknowledgments/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) and [full acknowledgments](ACKNOWLEDGMENTS.txt). We selected images, rounded pixel values, transformed coordinates and calculated new measurements. The derived image and centroid data retain CC BY 4.0.

## DESI-001 · Three star finders

Six cameras recorded 12 regions over 121 exposures of five seconds. Each input is a 50 × 50 image rounded to nearest integer, ties to even, without rescaling. Each search starts at (25,25) with radius 10, centroid mode, HFD range 0–99, 16 bits, saturation 65535 and zero pedestal. No previous position carries forward.

[Independent alignment review](spec-review.md) checked frame numbering, camera axes and origin. For ROI (x,y), the local column is DESI y_centroid − y + 24.5 and the row is x_centroid − x + 24.5. Only enabled, aligned rows contribute to distances. The 148 disabled entries can repeat old coordinates. All their images were processed, with 113 detections and 35 low-SNR rejections.

| Result on 1,304 usable references | All three engines |
| --- | ---: |
| Detections | 1,304 |
| Median radial difference | 0.120 px |
| 95th percentile | 0.315 px |
| Maximum | 9.545 px |

[Independent results](results-review.md) and [upstream adapter](upstream.md) document the pins and exceptions. Only Rust HFD differed, within the absolute 1e-9 tolerance. Status, found, peak and expected zeros must match exactly.

## DESI-002 · Sensitivity to one bright pixel

In GUIDE2_0 we used the existing Rust defect map to replace (35,27) with the truncated median of its eight neighbors. We compared all 121 results with the fork using independently preprocessed pixels. Across 115 usable references the maximum difference fell from 9.545 to 0.535 px and the 95th percentile from 0.258 to 0.239 px. The [independent experiment](results-review.md) rounded the median to nearest and reached the same qualitative result.

| Frame | Original distance (px) | Corrected distance (px) |
| --- | ---: | ---: |
| 85 | 5.262 | 0.050 |
| 103 | 8.751 | 0.326 |
| 105 | 8.602 | 0.232 |
| 112 | 9.545 | 0.535 |

This pixel was chosen after seeing the errors. The test preserves the original images and leaves production settings unchanged. Establish the physical cause using independent darks and validate on held-out stars before proposing automatic masking. Request specialist review of the risk to undersampled stars. GUIDE8_1 frames 87 and 93 and GUIDE7_0 frame 105 remain unexplained.

## Reproduce

Run the offline subset from the project root with `cargo test --locked -p guider-stars --test desi -- --nocapture`. The 120 cutouts include all seven large discrepancies and a frame with no enabled stars. This deliberately selected subset cannot estimate failure frequency.

- `sample.u16le` stores row-major little-endian unsigned pixels for frames 1, 85, 87, 93, 103, 105, 112, 114, 115 and 117 in that order, then by sorted region name within each frame.
- `fork.json` pairs each region/frame key with [status, x, y, peak, mass, SNR, HFD, found]. The negative check moves the first expected x by one pixel and requires the test to identify it.
- `corrections.json` contains the four keys, independent DESI positions and fork results after pixel replacement.

For all frames use a C++17 compiler, Rust and network access. Tested with Python 3.14.4.

```sh
uv venv --python 3.14 target/desi-venv
uv pip install --python target/desi-venv/bin/python astropy==8.0.3 numpy==2.6.0
target/desi-venv/bin/python scripts/check.py --only desi --fetch
```

The [runner](../../../scripts/desi.py) checks SHA-256 digests of DESI files and C++ sources before use. It caches images and metadata in `target/guide-search`, builds both references in temporary storage and writes `measurements.json`, `summary.json` and candidate fixtures under `target/desi`. It checks the committed samples without updating them.
