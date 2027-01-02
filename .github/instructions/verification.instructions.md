---
applyTo: "verification/**,scripts/**,crates/**/tests/**"
---
# Verification and independent review

Follow the local [software factory workflow](../../docs/software-factory.md) for discovery, implementation, review, and handoff.

## Evidence requirements

- Record the case ID, source revision, ordered inputs, time or seed, units, expected output, tolerance rationale, and reproduction command. Report the first differing step with actual and expected values.
- Keep baseline capture separate from acceptance. Never derive expectations from the candidate or loosen tolerances to make a check pass. Test comparators with a deliberate mismatch in temporary data.
- Cite independent evidence and its limitations before closing a case. Keep blocked work visible.
- Check license and attribution requirements before importing source or data. Bound historical runs, isolate them from hardware, and never run scripts from an untrusted archive.

## Verification entry points

Use `python3 scripts/check.py --list` to see routine, optional and manual checks. Add checks to the shared catalog with their prerequisites and use `oracle.pinned` for revision-bound inputs. Run ignored Rust cases through `ignored_test.run_ignored` so an empty match fails. Record multi-stage and external workflows in the [verification guide](../../README.md) with the reason they run separately.

Give each executable Python check a `main()`. Register checks in the catalog unless they have a documented separate entry point. Keep imports free of work. Document standalone workflows and their prerequisites.

Test policy in the crate that owns it. Exercise transport and device mapping in adapter tests. Bound every child process and read with the shared [process harness](../../crates/guider-daemon/tests/harness/process.rs). Check the specific rejection exit code so crashes cannot pass.

## Coverage

Apply the [coverage policy and local checks](../../docs/coverage.md).
