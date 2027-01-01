# IMG-003 independent defect selection review

Codex img_exit · 2026-12-31 · **Hold for a threshold correction.** The initial [defect implementation](../../../crates/guider-image/src/defects.rs) (SHA-256 `3844fe5c2fb675c47097de3885bdb6a1b6588f594b6b833cee3190f27e5d0253`) selected a spurious hot pixel. Keep both orientations below as regression tests and request fresh review after correction.

## Integer threshold failure

Use a 2×2 master dark in row-major order with values [7, 7, 11, 13] ADU. The entire frame fits in every radius-15 window, giving upper median 11. The mean is 9.5 and the squared deviations sum to 27 ADU². The sample standard deviation is exactly √(27/3) = 3 ADU. At 50% aggression on both sides the strict candidate floor is 0 and the inclusive selection threshold is 3. The [selection rule](spec-review.md) requires both −4 samples and excludes +2. Coordinate equality is exact. No time or seed enters the calculation.

The first difference was an extra third coordinate (1,1) after the expected [(0,0), (1,0)]. The running variance calculation gave a standard deviation of 2.9999999999999996 and truncation lowered the threshold to 2. Reversing the input gave the correct [(0,1), (1,1)]. A rotation cannot change these whole-frame statistics. The historical `GetImageStats` uses the same recurrence in `src/image_math.cpp` at `407a47ba30c7355bc850844abafdf7c4e12e79d1`. The narrow example uses independent arithmetic because the historical filter expects at least 16 columns.

Run from the repository root.

```sh
cargo build --locked -p guider-image
tmp=$(mktemp -d)
rustc --edition 2021 --extern guider_image=target/debug/libguider_image.rlib -o "$tmp/probe" - <<'RS'
use guider_image::Frame;
fn main() {
    for pixels in [[7,7,11,13], [13,11,7,7]] {
        let frame = Frame::new(2,2,pixels.to_vec(),0).unwrap();
        println!("{:?}", frame.defect_map(50,50).unwrap());
    }
}
RS
"$tmp/probe"
```

## Passing evidence and limits

- `cargo test --locked -p guider-image` passed all 11 original [integration tests](../../../crates/guider-image/tests/corpus.rs). `python3 scripts/check.py` passed. Local reports showed 267/267 image source lines and 46/46 instrumented branch outcomes. C++ and Python coverage remain unmeasured.
- The local historical capture matched [all 48 arrays](corpus-review.md) byte for byte. The tests cover both filters on all ten frames, twelve bin arrays, three dark and pedestal pairs, four baselines and historical positive sets, and two ordered repairs. The tied +80 ADU locations both survive (star-6). Raw 60000 and 60001 ADU remain flagged after subtraction (star-7). The uneven tile sweep verifies floor-sized output and row alignment (star-8).
- Separately I varied width and height independently over [1,2,15,16,17,30,31,32,48] with row-major sample i equal to (13i² + 65535 − 27i) mod 65536. Sorting each clipped square and taking index count/2 matched all 36,864 baseline samples. For nonsingletons, comparing ordered maps at equal settings 0, 50 and 100 passed across 240 cases. I used integer square roots after scaling the exact variance (nΣx² − (Σx)²)/(n(n−1)) by 64, 1 or 1/64 and flooring. These cases missed the exact threshold failure above.
- This review covers isolated pixel operations. The samples do not establish behavior under clouds or measured poor seeing, star-level saturation, detector tuning, or camera sequencing. The observational crops come from different instruments.
