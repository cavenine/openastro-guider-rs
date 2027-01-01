# Phase 3 independent exit review

Codex image_final · 2026-12-31 · **Pass for the reference image corpus.** IMG-001 through IMG-003 meet the [Phase 3 exit criterion](../docs/design.md#9-implementation-sequence) locally. The [previous IMG-003 hold](fixtures/image/defect-review.md) is resolved.

## Threshold recheck

For a 2×2 dark [7, 7, 11, 13] ADU, the six squared pairwise differences sum to 108 ADU². Dividing by 4 × 3 gives sample variance 9. Every clipped window has upper median 11. At 50% cold and hot aggression, only the two −4 ADU residuals reach 3 ADU. The former extra hot coordinate (1,1) is absent.

I inspected [defects.rs](../crates/guider-image/src/defects.rs) at SHA-256 prefix `a869bb8d09bfaa1e`. With sum nc + r, subtracting c times (sum + r) from the sum of squares gives the exact sum of squared distances from integer c. Here c = 9 and r = 2, giving 28 before subtracting r²/n = 1. The final sample deviation is exactly 3. Integer accumulation removes order dependence. Conversion to floating point and threshold scaling still limit precision in general.

I also called `Frame::defect_map(50, 50)` on every distinct row-major permutation at offsets 0, 1, 32768 and 65522 ADU. All 48 maps returned exactly the two coordinates of the translated sevens in row-major order. No seed or clock applies.

## Corpus and limits

- `cargo test --locked -p guider-image --test corpus` passed all 12 [tests](../crates/guider-image/tests/corpus.rs), including the permanent order regression. They check three dark and pedestal pairs, both filters on ten inputs, twelve bin arrays, four baselines and historical positive sets, and two ordered repairs. The [independent rules](fixtures/image/spec-review.md) govern tied coordinates, raw saturation and incomplete tiles.
- I reran the [independent corpus calculation](fixtures/image/corpus-review.md). All 48 arrays and 8,835 entries matched exactly. The local capture from openastro-guider `407a47ba30c7355bc850844abafdf7c4e12e79d1` matched the reviewed observations byte for byte.
- This verdict covers isolated pixel operations on the [stored inputs](fixtures/image/README.md). The two observed crops come from different cameras. Cloud and measured seeing conditions, star-level saturation and tracking, acquisition order, and physical detector tuning still need separate evidence.
