# Phase 3 image corpus

These are full, tightly packed frames. Coordinates start at the top left of the supplied array with x increasing across each row, then y increasing down the array. A crop's first row is the first selected storage row, with no sky orientation implied. Intensities use unsigned 16-bit ADU. Compare dimensions, flags, coordinates and every pixel exactly. There is no clock or random input.

## Inputs

[Cases](cases.json) contain a light array or the name of a local sample, optional dark or ordered defect coordinates, and an inclusive raw saturation threshold. Zero disables the threshold. Calibration uses fresh upper medians. Each operation starts independently from the input array.

- The [hand calculations](spec-review.md) cover pedestal and reverse clipping, a known saturation threshold, a 2×2 filter, adjacent repairs and tied hot pixels. The 7×5 edge case has a bright corner, a low outlier and incomplete tiles.
- The [37×33 synthetic field](field.json) exercises gradients, overlapping sources, elongation, an edge source and an isolated 65535 sample. Background is 100 + (157x + 13y + 23xy) mod 17. Add integer elliptical profiles max(0, floor(peak × (1 − dx²/a² − dy²/b²))) for (x,y,a,b,peak) in [(3,1,3,3,3200), (12,12,7,3,12000), (27,22,6,6,2400), (31,24,4,4,5300)]. Overwrite (22,13) with 65535. This tests pixel operations, with no claim about a physical point spread function.

## Observational data and attribution

The two samples are 24×24 crops. Both datasets are licensed under [Creative Commons Attribution 4.0](https://creativecommons.org/licenses/by/4.0/). The only changes are cropping in FITS storage order, converting signed samples with BZERO 32768 and BSCALE 1, omitting metadata and encoding rows in JSON. These instruments are unrelated. Never calibrate one with the other.

- [Palomar field](palomar.json) from Erik Tollerud and Matthew Craig, [Sample raw images from cryogenically cooled Large Field Camera chip 0 at Palomar Observatory](https://doi.org/10.5281/zenodo.3254683). Source ccd.037.0.fits, origin (951,2018).
- [Aspen dark](aspen.json) from Matthew Craig, Adam Kline and Isobel Snellenberger, [Single 1,000 sec dark exposure from Andor Aspen CG16M](https://doi.org/10.5281/zenodo.3312535). Source dark-test-0002d1000.fit, origin (927,1936).

Run `python3 scripts/check.py --only samples` from the repository root. Add `--fetch` to allow missing archives to be downloaded. The check verifies cached archive hashes, extracts the selected data in memory and checks the original pixel digests before comparing both crops. Routine tests use the local arrays.

## Historical replay

Run `python3 scripts/image_reference.py` with a C++17 compiler and the sibling checkout or GUIDER_CPP containing [407a47ba](https://github.com/open-astro/openastro-guider/tree/407a47ba30c7355bc850844abafdf7c4e12e79d1). The [driver](../../reference/image.cpp) uses a full-frame adapter with initialized medians. It isolates original math in a temporary directory. See [notices](../../../THIRD_PARTY_NOTICES.md).

[Observations](observed.json) are flattened row-major. Mean is QuickLRecon, median is Median3, baseline is the radius-15 filtered dark on frames at least 16 pixels wide, and positive_set isolates the historical magnitude comparator before thresholding. Bin keys cover exact divisibility. The unsafe C++ remainder loops are excluded. Pedestal and corrected are paired. Repaired uses the supplied map order.

The reference covers the isolated operations. It excludes acquisition ordering, physical calibration quality, FITS parsing in the engine and star selection. See the [independent review](spec-review.md) for the three historical defects.

## Rust comparison

Run the following from the repository root. The [corpus tests](../../../crates/guider-image/tests/corpus.rs) need no camera, Internet connection or sibling checkout.

```sh
cargo test --locked -p guider-image --test corpus
python3 scripts/check.py
python3 scripts/check_negative.py
python3 scripts/coverage.py
python3 scripts/coverage.py --branches
cargo mutants --file 'crates/guider-image/src/*.rs' -F 'replace (> with >=|< with <=|>= with >|>= with ==|>= with <) in' -o target/image-mutations
```

- **IMG-001** covers geometry, region bounds, upper medians, single-clamp subtraction and the inclusive raw saturation mask. A deliberate change to pedestal-case pixel (1,0) from 30 to 31 ADU failed at that coordinate and passed after restoration. For star-7, two raw threshold crossings survive even though all calibrated samples fall below 60000 ADU.
- **IMG-002** compares all ten forward means and centered medians, twelve bin arrays and additional ramps with non-divisible dimensions. For star-8 the top-left complete tile in a 3×3 ramp of 1…9 is the only output at factor two. Its mean is 3 ADU. A bin inherits saturation from any contributing pixel. Spatial filtering keeps flags at sensor locations. See [pixel review](pixels-review.md).
- **IMG-003** compares all four reference baselines and the two ordered repair arrays. The [historical diagnostics](corpus-review.md) count distinct positive residuals before thresholding. Rust separately tests all qualifying coordinates, with cold pixels first, increasing residual magnitude within each group and row-major tie breaks. Both equal +80 ADU residuals pass in star-6. The Rust tests read [twelve ordered maps](selection.json) for three samples at four settings. Run `python3 verification/fixtures/image/selection.py` to check them with an [independent oracle](selection.py). It recomputes clipped medians and sample variance from the source arrays. Exact squared and tenth-power comparisons avoid floating-point square roots and rounded thresholds. A map supersedes dark subtraction. A single pixel has no neighbors and remains unchanged.

**IMG-003 regression.** The [first defect review](defect-review.md) found that an exact sample standard deviation of 3 could round below 3 and admit an extra +2 ADU defect. The failing regression returned three positions instead of two. Rust now accumulates the sum and sum of squares as integers, centers on the integer part of the mean and corrects for the fractional remainder before the final standard deviation. This makes the result independent of sample order. Three orderings at two brightness offsets select only the two cold positions.

All 12 local tests passed. The targeted mutation command reported 14 caught and one equivalent survivor. Changing `v > local` to `v >= local` in [defect selection](../../../crates/guider-image/src/defects.rs) changes only the sign classification of a zero residual. The strict candidate floor rejects zero before either hot or cold threshold can matter. The command therefore returns a nonzero status. Other mutations are unmeasured.

Frame coordinates are local. The caller must match light and dark sensor origins and translate any defect map after cropping. Raw flags do not decide whether a star is usable. Phase 4 must test that decision with star apertures and camera thresholds. Per-camera tuning, live capture order and on-sky performance remain open.
