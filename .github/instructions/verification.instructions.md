---
applyTo: "verification/**,scripts/**,crates/**/tests/**"
---
# Verification and independent review

Follow the local [software factory workflow](../../docs/software-factory.md) for discovery, implementation, review, and handoff.

For unresolved scientific questions, use the [scientific verification guidance](scientific-verification.instructions.md) to decide when to notify the owner and what evidence to request.

## Evidence requirements

- Record the case ID, source revision, ordered inputs, time or seed, units, expected output, tolerance rationale, and reproduction command. Report the first differing step with actual and expected values.
- Keep baseline capture separate from acceptance. Never derive expectations from the candidate or loosen tolerances to make a check pass. Test comparators with a deliberate mismatch in temporary data.
- Cite independent evidence and its limitations before closing a case. Keep blocked work visible.
- Check license and attribution requirements before importing source or data. Bound historical runs, isolate them from hardware, and never run scripts from an untrusted archive.

## Verification entry points

Use `python3 scripts/check.py --list` to see routine, optional and manual checks. Add checks to the shared catalog with their prerequisites and use `oracle.pinned` for revision-bound inputs. Run ignored Rust cases through `ignored_test.run_ignored` so an empty match fails. Record multi-stage and external workflows in the [verification guide](../../README.md) with the reason they run separately.

## Coverage

Follow the [coverage policy](../../docs/coverage.md). Pair each behavior with an executable specification and each production change with automated tests. Retain a permanent regression case for each defect. Run `python3 scripts/coverage.py` for production or test changes. Check measured counts, report gaps, and update the human status page when the coverage picture changes. Never treat unmeasured branches or empty suites as passing.
