# Architecture hardening: code quality review, final pass

January 1, 2027 · Review of commit `3977afa` against the previously reviewed `356356c` (base revision `f0954ce`). This replaces the third-pass report at the same path; earlier versions are in the history of this file.

**Provenance and scope.** This report was produced by an AI review session at the owner's request, with two clean-context sub-reviewers for tests and tooling. It is a maintainability review of structure, boundaries, test design and the files that instruct agents. It is not a correctness audit, a scientific review or approval of guiding behavior.

## How to use this document

- It is a handoff: an agent can work from it without the conversation that produced it.
- **Nothing in it is required work.** The review is closed with no open finding that blocks approval. The items under "Optional follow-ups" are small, and each should be taken only when a change already touches the file.
- Line numbers refer to `3977afa` and drift with any edit; locate code by the names given.
- Each follow-up says whether the lead reviewer confirmed it against the source or whether it rests on a sub-reviewer's report. Confirm the latter before acting.

## Constraints

This report does not carry the current owner instruction. Read the first row of [Open work](README.md#open-work) before doing anything; it governs. At the time of this review that row forbade staging or committing further changes, pushing, opening a PR and resuming production integration.

Independently of that row: preserve supported behavior, run `python3 scripts/check.py` from the project root before and after any change, use no live hardware, and keep sibling checkouts read-only.

## What was checked

- The full diff `356356c..3977afa`: production sources, tests, scripts, fixtures and agent-facing documents.
- Production changes in `crates/guider-session/src/lib.rs`, `crates/guider-protocol/src/rpc.rs`, `crates/guider-daemon/src/{main,bridge}.rs`, read in full by the lead reviewer.
- Test and tooling changes by two clean-context reviewers; their main claims were spot-checked against the source.
- Agent-facing files: `AGENTS.md`, `docs/agent-instructions.md`, `.github/instructions/*.md`, `.cursor/rules/project.mdc`, `CONTEXT.md`, `docs/software-factory.md`, `docs/coverage.md`, `verification/README.md`. All relative links and anchors in them resolve.
- `python3 scripts/check.py` passed on `3977afa` (exit 0). The tooling reviewer ran 13 of 15 runner unit tests and the four acknowledgement tests; all passed. Two were skipped because they compile code.
- Not run by this review: `scripts/check.py --oracles`, `scripts/coverage.py`, mutation and fuzz jobs, anything against hardware.

## Verdict

**Approved at the maintainability bar.** Production code, tests, tooling and agent instructions have no open structural finding. Every third-pass item is fixed or deliberately resolved, and the commit introduced no regression.

No file exceeds 1,000 lines. The largest are `crates/guider-calibration/src/run.rs` (560) and `crates/guider-session/src/lib.rs` (555).

Further maintainability passes would return progressively smaller items. The decisions that remain are the owner's: clearance to push, and clearance to resume production integration.

## Status of the third-pass findings

| Item | Third-pass finding | Status at `3977afa` |
|---|---|---|
| A1 | `Event::StepDone` had no production consumer | Fixed. The variant is removed; `Correction` marks observed completion. |
| A2 | Generic `Target<S, B>` with two meanings for `B` | Fixed. `Target<'a>` borrows state for one dispatch; the daemon has its own `Control` enum. |
| A3 | `move_done` bound then re-tested the pending variant | Fixed. One `Pending::Guide { axis, delta, plan }`. |
| B1 | Alpaca worker tests ran the session state machine | Fixed in substance. Eight of nine tests drive `Worker` with explicit requests; one closed-loop smoke test remains by design. See X2. |
| B2 | Expected-failure checks accepted crashes | Fixed. `harness::rejected` requires exit code 1, and a permanent test pins that exit 101 fails. |
| B3 | Alpaca fake could poison its mutex | Resolved by tolerating it. `Fake::lock` recovers the guard and `Drop` re-raises the server panic. See X3. |
| B4 | Session tests misfiled, one asserted nothing | Fixed. Scenarios moved, every test asserts, `calibrating(cfg)` added. |
| B5 | Process guard not shared across crates | Fixed. One `harness/process.rs`, included by path. See X1. |
| B6 | Pasted bring-up and bare literals in bridge tests | Fixed. `rig`, `camera`, `connected`, `wait_for_call`; reference dimensions used where `Config` is reachable. |
| B7 | `main.rs` tests between production functions; driver tests re-implemented the loop | Fixed. `mod tests` in `main.rs`; `finish_job` owns wait and completion. |
| C1 | Runner tests mostly mocked | Fixed. Real temporary git tree, real failing step, real throwaway Cargo crate. One mocked test remains; see T5. |
| C2 | Negative controls not a table | Fixed. One `CASES` table and a shared exactly-one-pass assertion. |
| C3 | Scripts worked at import; assertion guard copied | Fixed. Every runnable script has a guarded `main()`; `oracle.require_assertions` is defined once. |
| C4 | Reference inputs outside the manifest | Fixed. `ara` and `bridge` are pinned in `verification/reference/source.json`; the fork build is shared. |
| C5 | Repeated export, musl build and root derivation | Fixed. `oracle.export` and `reference_build.musl`. Two scripts still derive the root. |
| C6 | Checkout tuple, `clang++` versus `CXX`, fetch override, port literals, hand-run ignored tests | Fixed. |
| D1 to D3 | Next task led to paused work; conflicting push rules; queue buried open work | Fixed. Open work is a separate table, blocked rows say so, statuses are defined, and the owner row overrides the default policy. |
| D4 | Path globs missed code their rules discuss | Fixed. The index is declared the canonical router and the globs were widened. |
| D5 | Coverage document stated a threshold the gate does not use | Fixed. |
| D6 to D10 | Missing durable rules, restated rules, hold state in four places, glossary gaps, smaller items | Fixed. See G1 to G3 for what the de-duplication left behind. |

## Optional follow-ups

None of these blocks anything. Ranked within each group.

### Tooling

- **T1. Two daemon trial scripts are each one long function.** `verification/fixtures/shadow/daemon/trial.py` (`main`, about 130 lines) threads three run modes through `if live` and `if observe` branches and a `nonlocal observer`. `inspect_trace.py` (`main`, about 100 lines) reads, validates and summarizes in one body. They were wrapped in `main()` without being restructured. Intended: in `trial.py`, a subscriber object with start, acknowledge, suspend, kill and finish, plus a no-op variant for the control run; in `inspect_trace.py`, separate read, stream-check and step-check functions. Confirmed against the source.
- **T2. The trace record layout is positional in several scripts.** Column indices appear in `inspect_trace.py`, `compare.py` (`fields[15]`) and `scripts/check_negative.py`, and the frame size `640 * 480 * 2` is repeated in `trial.py`, `compare.py` and `inspect_trace.py`. Intended: one small trace module beside `ack.py` with named fields and a reader, and `compare.py` calling the inspector as a function instead of a subprocess plus column indices. Partly confirmed (`compare.py` and the size literal).
- **T3. `scripts/oracle.py` and `scripts/reference_build.py` are split by weight, not by concept.** `oracle` holds pins, compilers and a runner guard; `reference_build` holds one pin export and two builders. The hardened git invocation is written three times (`oracle.py`, `reference_build.py`, `verification/fixtures/bridge/run.py`). Intended: one `oracle.git(key, *args)`, pins in `oracle`, compilers and builders in `reference_build`. Sub-reviewer's report.
- **T4. `trial_ports.port_pair` is a context manager whose reservation ends before the port is used.** A plain function returning free ports would remove the base-port arithmetic in `trial.py` and `package/check.py`. Sub-reviewer's report.
- **T5. Smaller.** The import-inertness test in `scripts/test_verification.py` keeps a hand-written file list that omits several fixture scripts; glob instead. One test there still patches `subprocess.run` and asserts argv. `compare.py` hard-codes the musl output path that `reference_build.py` computes. `scripts/coverage.py` and `scripts/fork_review.py` still derive the repository root. Sub-reviewer's report.

### Tests

- **X1. Cross-crate `#[path]` includes hide a dependency.** `crates/guider-daemon/tests/harness/process.rs` is compiled into the tests of `guider-core`, `guider-shadow` and `guider-simulator`, and the Alpaca fake into the daemon tests, with no `Cargo.toml` showing it. Each includer uses only part of the module. This is the structure the third-pass report suggested, so it is a known trade-off, not a defect. If it becomes awkward, move `process` and the fake into one unpublished dev-dependency crate. Confirmed against the source.
- **X2. Two worker tests are really mount tests.** In `crates/guider-alpaca/tests/device/worker.rs`, `stop_before_and_after_pulse_write` duplicates cases in `device/mount.rs`, and `post_pulse_status_is_observed_only_on_idle` exercises only `AlpacaMount::pulse` because the worker's pulse arm is a pass-through. Delete the first and move the second. Sub-reviewer's report.
- **X3. The fake's handler still panics while holding the lock.** The poisoning is now recovered and the original panic is re-raised on drop, so the cause is reported. After such a panic the fake's thread is gone, and later requests wait out the client timeout before the cause surfaces. Confirmed for the lock recovery; the timeout behavior is inferred.
- **X4. One assertion on the fake is incidental.** `crates/guider-alpaca/tests/device.rs` (about line 86) asserts `Reply::Refused`, which depends on what the HTTP library sends when a request is dropped mid-panic. The two lines after it are the real evidence. Sub-reviewer's report.

### Agent-facing instructions

Confirmed against the files.

- **G1. `AGENTS.md` no longer names the baseline command.** Step 3 of "Start here" links to `docs/coverage.md#run-locally` "before editing and at handoff". That section also covers installing coverage tools and running `scripts/coverage.py`, so the step now reads as running all of it before editing. Name `python3 scripts/check.py` inline in step 3 and keep the link for the rest. A command is not a duplicated rule.
- **G2. "pstack" is now an undefined term.** The Method section says "Use pstack when available" with no link or definition. Define it in a clause or drop the name; the steps that follow are sufficient on their own.
- **G3. The heading "Active owner instruction · Architecture hardening"** names one topic while its body is now a general pointer to the first open row. Rename it to "Active owner instruction".

## Checked and found clean

- Session: explicit modes, one dispatch per frame, one pending guide operation carrying axis and plan, planned versus delivered corrections owned by the session.
- Daemon driver: forwards session events unchanged, per-request cancel token, one completion path shared by production and tests.
- Calibration: single writer for phase and pending pulse.
- Protocol: one envelope, one notification policy, one method table, a borrowed target per dispatch.
- Shared types imported directly from `guider-types`; reference dimensions and seed defined once on `Config`.
- Tests: bounded child processes everywhere, specific exit code on rejection, no Debug-string oracles, no test-only public API in production crates, policy tested in the crate that owns it.
- Tooling: one catalog for execution and listing, one manifest-driven checkout resolver, every ignored-test wrapper asserts exactly one pass, no work at import, no `global`, no `sys.path` edits.
- Agent instructions: one router, open work separated from history, defined statuses, one place for the owner's current restriction, glossary covering the session and verification vocabulary.

## What this review does not establish

- That guiding, calibration or protocol behavior is correct. It relied on the project's own checks for that.
- Anything about physical equipment, field performance or PHD2 compatibility beyond what those checks state.
- The results of `--oracles`, coverage, mutation or fuzz runs at `3977afa`; those are reported by the author in [architecture-hardening.md](architecture-hardening.md#third-pass-local-results) and were not repeated here.
