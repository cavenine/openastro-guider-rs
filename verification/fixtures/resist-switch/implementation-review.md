# RS-001 independent Rust implementation review

Codex rs_code · 2026-12-31 · **Approve Preserve for the reviewed single-axis decisions.**

I checked the [Rust controller](../../../crates/guider-algorithms/src/resist_switch.rs) and [integration tests](../../../crates/guider-algorithms/tests/resist_switch.rs) against the kernel and wrapper setters at [407a47ba30c7355bc850844abafdf7c4e12e79d1](https://github.com/open-astro/openastro-guider/tree/407a47ba30c7355bc850844abafdf7c4e12e79d1/src). The Rust source SHA-256 was `4cc70c2c97c5c0e2e5ff25df6f053a813adac33fedaec0753164258ad685d89c`.

Both append before vetoing. Rust checks fast switching earlier, which is equivalent for a positive minimum because the strict three-minimum threshold excludes every below-minimum input. This also makes the different sign convention at zero harmless. A threshold tie contributes no vote. The oldest and newest sums follow the pinned order, and a voted direction persists through an overshoot veto. Only the minimum setter clears direction. All three setters retain history. Reset clears both. The public module has no normal dependencies according to `cargo tree --workspace --edges normal`.

## Local checks

- `cargo test --locked -p guider-algorithms --test resist_switch` passed all four tests, including separate gain and fast toggles and axis reflection.
- `python3 scripts/check.py` passed formatting, Clippy, workspace tests and historical checks. All 92 measurements in eight traces matched. Each comparison covers the signed pixel correction, direction, veto, both flags and ten retained pixel offsets. Ordered binary64 operations justify exact equality with either sign of zero.
- `python3 scripts/check_negative.py` detected the forced false switch flag at switch-and-veto measurement 11 and passed after restoration.
- Existing LLVM reports showed 73/73 lines and 20/20 branch outcomes for ResistSwitch. Workspace totals were 176/176 and 40/40 respectively. I did not regenerate coverage or assess mutation adequacy.

## Additional differential check

In a disposable workspace copy, I used Python 3.14.4 to generate one trace starting at 0.2 px minimum, 0.8 gain and fast mode enabled.

```python
import random
r = random.Random(173)
choices = ["reset", {"min_px": 0.2}, {"min_px": 0.25}, {"fast": False},
           {"fast": True}, {"gain": 0.0}, {"gain": 0.7}, {"gain": 1.0}]
choices += [k / 20 for k in range(-20, 21)]
choices += [0.6000000000000001, 0.7500000000000001, -0.6000000000000002, -0.0]
steps = [r.choice(choices) for _ in range(4096)]
```

To replay, use these steps as the sole case in the temporary case.json. Compile the hash-checked snapshot as in [baseline.py](../../../scripts/baseline.py), write its `resist_traces(binary)` result as the temporary observed.json and run `cargo test --offline --locked --test resist_switch reproduces_resist_switch_trace -- --exact`. All 3,473 measurements matched, including 1,562 passes, 697 BelowMinMove, 676 Overshoot, 485 NotCompelling and 53 NotGettingWorse.

This samples finite offsets with validated settings. It shares the historical driver and Rust comparator with the fixed traces. Invalid settings, nonfinite inputs, diagnostics, session integration and physical guiding performance remain outside this verdict.
