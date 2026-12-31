# RS-001 · Preserve ResistSwitch decisions

Run `python3 scripts/baseline.py` to replay [the cases](case.json) against the pinned C++ kernel in the [source manifest](../../reference/source.json). Each case begins with ten zero offsets and a neutral direction. Numeric steps are camera offsets projected on the guiding axis in pixels. A reset clears state. A valid minimum-move update clears direction and retains history. Fast-switch and gain changes retain state. The [driver](../../reference/pilots.cpp) models these wrapper operations from the [pinned implementation](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/src/guide_algorithm_resistswitch.cpp).

Each numeric input produces one [observation](observed.json) in this order.

1. Signed correction in pixels
2. Selected direction (-1, 0, +1)
3. Veto reason
4. Fast switch flag
5. History switch flag
6. Ten retained offsets in pixels, oldest first

Compare the whole row after every measurement. Use exact finite binary64 arithmetic in the reference order, treating signed zeros as equal. No device, time or random seed enters. Only validated settings and finite offsets are in scope. Debug formatting, invalid parameter handling and device integration remain separate.

## Local verification

Run `cargo test --locked -p guider-algorithms --test resist_switch` for the complete [reviewed trace](review.md), mirrored-axis property and isolated settings changes. Run `python3 scripts/check.py` followed by `python3 scripts/check_negative.py` for both languages and the failure control. The latter changes only the switch flag at measurement 11 in a disposable copy of switch-and-veto. The expected correction stays zero, so a correction-only comparator would miss the defect.

The initial guide algorithm mutation run caught 51 of 51 buildable changes. Two additional generated replacements attempted to default-construct Decision and Veto, which do not implement Default. The mutation count covers Hysteresis and ResistSwitch together.
