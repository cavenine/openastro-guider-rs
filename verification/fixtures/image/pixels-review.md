# IMG-001 and IMG-002 independent Rust review

**Pass for the isolated pixel operations, 2026-12-31.** I reviewed the pixel operations in `940726e` with SHA-256 prefixes `7a1d2954f0b68e36` for [lib.rs](../../../crates/guider-image/src/lib.rs) and `fea928195de95f75` for [corpus.rs](../../../crates/guider-image/tests/corpus.rs). The [observations](observed.json) matched the [reviewed digest](corpus-review.md).

I checked the [hand expectations and source references](spec-review.md) against openastro-guider `407a47ba30c7355bc850844abafdf7c4e12e79d1`. The histogram picks the upper median, whereas Median3 averages the middle pair on edges. The executable dark clamp reaches 65535. A signed 32-bit intermediate covers −65535 through 131070 ADU, and the largest 4×4 sum is 1048560. QuickLRecon uses the original samples to the right and below. All divisions truncate nonnegative integers. Exact matches are required throughout.

`cargo test --locked -p guider-image --test corpus` passed all six tests. The three dark cases compared 3 pedestals and 12 corrected pixels. Ten images compared 2465 means and 2465 medians. Twelve complete bin arrays compared 501 pixels. The additional ramp tests checked uneven shapes. The inclusive 60000 ADU mask survived dark subtraction at both crossings even though both corrected samples fell below the limit.

Raw flags, discarding incomplete tiles and clipping singleton median neighborhoods are independent expectations. The historical processed peak test and unguarded border reads cannot validate these choices. Matching crop origins remains the caller's responsibility. This review excludes acquisition sequencing, stellar saturation classification and defect maps.

## Additional boundary checks

From the repository root, run the following with Rust on PATH. The ordered inputs are row-major unsigned 16-bit ADU with no clock or seed. The nonempty overflow example reaches checked multiplication, which the empty input in the suite short-circuits. A bottom-row crop tests both offsets. A single bright sample moves through every position in each complete square and both discarded margins. It must flag exactly the tile containing it. The filters retain only its original flag. With a one-pixel frame both filters are identities.

```sh
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
rustc --edition=2024 --crate-type=lib --crate-name guider_image crates/guider-image/src/lib.rs -o "$tmp/libguider_image.rlib"
rustc --edition=2024 --extern guider_image="$tmp/libguider_image.rlib" -o "$tmp/check" - <<'RS'
use guider_image::{Frame, ImageError::*};
fn main() {
    assert_eq!(Frame::new(usize::MAX, usize::MAX, vec![1], 1), Err(Geometry));
    let a = Frame::new(3,2,vec![1,2,3,4,5,6],6).unwrap();
    assert_eq!(a.crop(1,1,2,1), Frame::new(2,1,vec![5,6],6));
    assert_eq!(a.crop(1,1,usize::MAX,1), Err(Region));
    assert_eq!(a.crop(1,1,1,usize::MAX), Err(Region));
    for v in [0,1,65535] {
        let f = Frame::new(1,1,vec![v],1).unwrap();
        assert_eq!(f.mean2(),f);
        assert_eq!(f.median3(),f);
        assert_eq!(f.bin(1).unwrap(),f);
        assert_eq!(f.bin(2),Err(Bin));
    }
    for b in 2..=4 {
        let w = 2*b+1;
        for k in 0..w*w {
            let mut p = vec![0;w*w];
            p[k] = 65535;
            let f = Frame::new(w,w,p,65535).unwrap();
            for out in [f.mean2(), f.median3()] {
                assert_eq!((out.width(),out.height()),(w,w));
                assert_eq!(out.saturated(),f.saturated());
            }
            let out = f.bin(b).unwrap();
            for j in 0..4 {
                let hit = k%w/b == j%2 && k/w/b == j/2;
                assert_eq!(out.saturated()[j],hit);
                assert_eq!(out.pixels()[j],if hit {65535/(b*b) as u16} else {0});
            }
        }
    }
}
RS
"$tmp/check"
```

The additional checks passed for all 155 positions across the three shapes. As a negative control, adding 1 to the expected nonzero bin value in a temporary copy failed at factor 2, source (0,0), output (0,0), with 16383 ADU actual and 16384 expected.
