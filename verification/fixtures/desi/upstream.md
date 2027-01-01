# DESI-001 upstream star measurement

The [adapter](../../../scripts/phd_star_reference.py) uses the
[design revision](../../../docs/design.md) of OpenPHDGuiding/phd2,
`9174a18034f2423a5365bffea421b282a08f280c`. It downloads
[star.cpp](https://github.com/OpenPHDGuiding/phd2/blob/9174a18034f2423a5365bffea421b282a08f280c/src/star.cpp#L41-L477)
and [star.h](https://github.com/OpenPHDGuiding/phd2/blob/9174a18034f2423a5365bffea421b282a08f280c/src/star.h#L43-L101)
from raw.githubusercontent.com and checks both byte streams against the SHA-256
digests in the script before compilation. Craig Stark (2006–2010) and Bret McKee
(2012) retain copyright. The temporary sources retain the BSD notices and
disclaimers. Keep the build local and discard the scratch directory after use.

Run `python3 scripts/phd_star_reference.py` from the project root with network
access and a C++17 compiler (`CXX` defaults to `c++`). The smoke test puts 60 and
40 ADU at zero-based pixels (25, 25) and (26, 25) on a zero background. The
weighted mean gives x = 25 + 40/100 and y = 25. It checks those coordinates at
double precision, peak 60, mass 100, status Ok and found 1.

For replay, call `build(work)` with a temporary directory as a Python `Path`.
Run the returned absolute executable once per image with a timeout. Supply the
same whitespace-separated header as [stars.cpp](../../reference/stars.cpp)
followed by 2,500 unsigned 16-bit ADU values in row-major order, x fastest.

```text
50 50 25 25 10 0 0 99 65535 16 0 0
```

These fields give width, height, seed x and y, search radius in pixels, centroid
mode, minimum and maximum half-flux diameter in pixels, saturation limit in
ADU, bit depth, pedestal and separate raw plane flag. The single output line
contains status, x, y, peak ADU, mass ADU, signal-to-noise ratio, half-flux
diameter in pixels and the returned found flag. A blank image can yield a
nonfinite signal-to-noise ratio. The adapter preserves this result.

The build keeps the explicit-seed `Star::Find` implementation and its helpers
unchanged. A small shim supplies point storage, full-frame geometry, pixel
access, error and logging types. It initializes the peak to zero for errors
before the first pixel search. PHD2 takes one image plane here, so requests
with a separate raw plane fail. This comparison excludes automatic selection,
preprocessing, tracking, hardware and the GUI. Agreement with related code
cannot establish the true sky position or an astrometric error bound.
