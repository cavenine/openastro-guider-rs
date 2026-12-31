# How to work one guider case

Start with the [work queue](../verification/README.md). Each case describes one observable behavior. The same case tells you what to build, how to check it, and what future changes must preserve.

## Pick the right task

Claim one ready row. Record your identifier, date, and affected paths. Check for overlapping work. Claims are local to this checkout.

Follow the role in the row. **A review task ends with an evidence-backed verdict.** Leave implementation to a separate task. If you authored the change, use a [clean-context reviewer](../AGENTS.md#independent-review) or another contributor.

## Decide what counts as passing

Run `python3 scripts/baseline.py` for the historical pilots. Choose the expectation before editing the candidate.

| Class | Evidence needed |
|---|---|
| Preserve | Reproduce the reviewed reference behavior. For [HYS-001](../verification/fixtures/hysteresis/README.md), compare every correction, including the first one after reset. |
| Correct | Show the old failure and independently justify the desired result. For [GA-001](../verification/fixtures/assistant-gap/README.md), the C++ timeout reproduces the defect. Rust must finish and produce a defensible recommendation. |
| Investigate | Isolate the discrepancy. Record what evidence would settle it and leave it open. |
| Replace | Document the agreed new behavior and its impact on existing clients before implementing it. |

If the expected result itself is in doubt, apply the [scientific verification guidance](../.github/instructions/scientific-verification.instructions.md) before adopting it as a test expectation.

## Work the case

- **Discovery.** Reduce an audit finding, replay difference, or shadow observation to the smallest repeatable example. Keep enough preceding frames to reproduce state. Add the case to the queue with a command and the first observed difference.
- **Implementation.** Show the focused test failing for the expected reason. Make the smallest change that passes. Rerun previously passing cases to catch regressions.
- **Review.** Derive the expected outcome independently. Challenge the inputs, units, and tolerances. If the evidence falls short, explain which observation would change your verdict.

## Leave a reproducible handoff

Run `python3 scripts/check.py`. Record the command, result, limitations, and next action in the case directory. Update the queue and apply the [human status update rule](../AGENTS.md#keep-the-human-status-page-current). Keep accepted cases as regression tests. Give any newly discovered discrepancy its own case so the next agent can reproduce it.

[Design background and source](design.md#1-what-to-borrow-from-shopify) are optional reading.
