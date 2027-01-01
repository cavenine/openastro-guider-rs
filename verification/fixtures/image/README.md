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

Run `python3 scripts/image_samples.py` from the repository root for optional source verification. It streams the selected archive member, checks pinned digests and compares both crops in ignored reports. Routine tests use the local arrays.

## Historical replay

Run `python3 scripts/image_reference.py` with a C++17 compiler and the sibling checkout or GUIDER_CPP containing [407a47ba](https://github.com/open-astro/openastro-guider/tree/407a47ba30c7355bc850844abafdf7c4e12e79d1). The [driver](../../reference/image.cpp) uses a full-frame adapter with initialized medians. It isolates original math in a temporary directory. See [notices](../../../THIRD_PARTY_NOTICES.md).

[Observations](observed.json) are flattened row-major. Mean is QuickLRecon, median is Median3, baseline is the radius-15 filtered dark on frames at least 16 pixels wide, and positive_set isolates the historical magnitude comparator before thresholding. Bin keys cover exact divisibility. The unsafe C++ remainder loops are excluded. Pedestal and corrected are paired. Repaired uses the supplied map order.

The reference covers the isolated operations. It excludes acquisition ordering, physical calibration quality, FITS parsing in the engine and star selection. See the [independent review](spec-review.md) for the three historical defects.
