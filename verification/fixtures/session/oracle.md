# SESSION-001 · From raw frame to pulse demand

Run `python3 scripts/check.py --only session` with `GUIDER_CPP` set to a local checkout or bare repository containing [c6a483dc](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e). The [driver](../../reference/session.cpp) calls the pinned star finder, camera transform, Identity algorithm and pulse planners. A stub base replaces the GUI and mount dependencies of Identity. The check reads files with `git cat-file blob`, builds in a temporary directory and compares with [saved observations](observed.txt). No hardware or network is involved.

[Frames](frames.txt) are synthetic. Each row starts with elapsed milliseconds and contains 33 × 33 unsigned 16-bit counts in row-major order. At each target below distribute 2500 counts among the four neighboring pixels by bilinear weights. All other pixels are zero. No noise, dark, pedestal or random seed applies.

| ms | x, y (px) | RA, Dec requested (ms) | RA, Dec after limits (ms) |
|---:|---|---|---|
| 1000 | 16, 16 | 0, 0 | 0, 0 |
| 2000 | 16.4, 16.6 | 100, 120 | 100, 120 |
| 4000 | 15.2, 15.4 | −200, −120 | −200, −120 |
| 6000 | 18, 14 | 500, −400 | 300, −250 |
| 8000 | 14.4, 17.8 | −400, 360 | −300, 250 |
| 9000 | blank | no detection | no output row |

Each saved row gives milliseconds, centroid x and y, mount RA and Dec in pixels, then the four signed pulse values in table order. Positive means West or South. The centroid search uses (16,16), radius 4, HFD range 0–99 px and saturation at 65535. The lock is (16,16). The RA and Dec angles are 0 and π/2 rad, so the transform preserves both signed displacements. Divide by 0.004 and 0.005 px/ms respectively and clamp magnitudes to 300 and 250 ms in Auto mode. All quotients are integral before floating-point roundoff. Require exact times and pulses and allow 10⁻¹² px absolute for centroid and trigonometric roundoff as in [STAR-001](../stars/README.md).

The check reproduced all five rows and confirmed the blank frame had no detection. Two temporary edits to the captured values were detected at row 4 (300 to 301 ms) and row 3 (15.4 to 15.45 px). This comparison covers demands before equipment scheduling. It cannot establish pulse delivery, tracking recovery or physical response. The pinned RC51 benchmark records guide offsets and pulses without raw frames.
