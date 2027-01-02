# Architecture hardening: code quality review, third pass

January 1, 2027 · Review of commit `356356c` against base revision `f0954ce`, plus the files that instruct agents. This replaces the second-pass report at the same path; that version is in the history of this file.

**Provenance and scope.** This report was produced by an AI review session at the owner's request, with two clean-context sub-reviewers for tests and tooling. It is a maintainability review of structure, boundaries and test design. It is not a correctness audit, a scientific review or approval of guiding behavior. `AGENTS.md` and [architecture-hardening.md](architecture-hardening.md) cite it as the external review; read that citation with this scope in mind.

## How to use this document

- It is a handoff: an agent can work from it without the conversation that produced it.
- Each finding names the files, says what is wrong, gives the intended structure and, where useful, states what "done" looks like.
- Line numbers refer to `356356c`. They drift with any edit; locate code by the names given.
- Sections A to C are ranked within themselves. Nothing here blocks approval of the production code. Work through "Suggested order" at the end.
- Each section says which claims were confirmed against the source by the lead reviewer and which rest on a sub-reviewer's report. Confirm the latter before acting.

## Constraints for follow-up work

Read `AGENTS.md` and [architecture-hardening.md](architecture-hardening.md) first. At the time of this review:

- A local commit is authorized. Do not push or open a PR without explicit owner authorization.
- New production integrations are paused pending owner clearance.
- Preserve supported behavior. Everything below is restructuring, test hardening or documentation.
- Run `python3 scripts/check.py` from the project root before and after.
- No live hardware. No network except what `--fetch` allows. Sibling checkouts stay read-only.

## What was checked

- All production sources under `crates/*/src` at `356356c`, compared with the second-pass findings.
- Rust tests and Python tooling by two clean-context reviewers; their main claims were spot-checked.
- The agent-facing files: `AGENTS.md`, `CLAUDE.md`, `docs/agent-instructions.md`, `.github/instructions/*.md`, `.github/copilot-instructions.md`, `.cursor/rules/project.mdc`, `CONTEXT.md`, `docs/software-factory.md`, `docs/coverage.md` and the work queue in `verification/README.md`. All relative links in these files resolve.
- `python3 scripts/check.py` passed on `356356c` (exit 0).
- Not run: `scripts/check.py --oracles`, `scripts/coverage.py`, mutation and fuzz jobs, anything against hardware.

## Verdict

**The production code meets the bar.** Every second-pass finding in production code is fixed at the source, not relocated. What remains is test hygiene, tooling edges and the agent instructions. None of it is a structural regression.

No file exceeds 1,000 lines. The largest are `crates/guider-calibration/src/run.rs` (560) and `crates/guider-session/src/lib.rs` (540).

## Status of the second-pass findings

| # | Second-pass finding | Status at `356356c` |
|---|---|---|
| 1 | Daemon re-derived what the session delivered | Fixed. The session emits `Planned` at decision time and `Correction` on observed completion. `Pending::Ra`/`Pending::Dec` carry the plan; `cancel_deferred_dec` removes an unissued Dec pulse. `Driver::complete` forwards events unchanged. `PendingCorrection` is gone. |
| 1b | `Rig::execute` rewrote the worker result | Fixed. `AlpacaCamera::require_size` validates on every connect; the rig only releases the mount when the camera is invalid. |
| 2a | `Driver` public only for tests | Fixed. Private, one test module, shutdown tests go through `complete`. `tests/driver.rs` removed. |
| 2b | Worker policy tested twice | Partly fixed. Policy tests live in `crates/guider-session/tests/worker.rs`. See B1. |
| 2c | Daemon harness without deadlines | Fixed. Every blocking call is bounded and every expected-failure launch uses the harness. See B2 for a new gap. |
| 3 | Tooling: table, checkout resolver, vacuous ignored test, imports, orphans | Fixed. See C for what remains. |
| 4 | Calibration phase restored by hand | Fixed. Handlers return a `Transition`; `advance` is the only writer. `dec_enabled` stays an input, justified by the calibration contract. |
| 5 | Session modes probed repeatedly | Fixed. `measure` dispatches on the mode once; `Target` owns lock and average. |
| Minor | Re-export chain, sticky cancel flag, RPC entry points, 33×33 literals, session test file, `select!` bodies | Fixed in production code. Test-side literals remain; see B6. |

## A. Production code (minor only)

Confirmed against the source.

1. **`Event::StepDone` has no production consumer.** Since the driver stopped reading it, only tests and recordings see it. `Correction` already marks an observed completion. Either publish failed and unknown pulse outcomes through telemetry, or drop the event. Where: `crates/guider-session/src/lib.rs` (`Event`, `move_done`), `crates/guider-protocol/src/telemetry.rs`.
2. **`Target<S, B>` shares a shape, not a meaning.** `crates/guider-protocol/src/rpc.rs` defines one generic enum used as `Target<&mut Setup, Bridge<'_>>` for dispatch and as `Target<Arc<Mutex<Setup>>, bridge::Handle>` for the daemon's `Control`. The `B` parameter is a borrowed command sink in one and a channel handle in the other, and the daemon's `Bridge` arm never dispatches through `Target` (`crates/guider-daemon/src/main.rs`, `reply`). A plain three-variant `Control` enum in the daemon is more direct. Low priority.
3. **`move_done` binds then re-tests.** The arm `Some(Pending::Ra(delta, plan)) | Some(Pending::Dec(delta, plan))` immediately re-matches to learn which variant it had. One `Pending::Guide { axis, delta, plan }` variant removes the second test. Nit.

## B. Tests

B2, B1's event assertions, B3's lock and the `observer.rs` claim in B5 were confirmed against the source. The rest rests on the test reviewer's report.

1. **Alpaca worker tests still run the session state machine.** `crates/guider-alpaca/tests/device/worker.rs`: five of seven tests assert session events and requests (`reacquire_outside_crop`, `suppress_second_axis`, `standalone_camera_after_mount_failure`, `supervised_stop_and_restart`, `supervised_dither_recovery`).
   - `supervised_stop_and_restart` repeats `crates/guider-session/tests/session/interruption.rs` (about lines 153-173); its transport half is already in `device/mount.rs`.
   - `supervised_dither_recovery` is about 90 lines with three transport assertions.
   - Intended: drive `Worker` with explicit `Request`s and assert device properties, call logs and the returned `Input`/`Recovery`. Keep at most one closed-loop smoke test; `crates/guider-daemon/tests/bridge.rs` covers end to end.
2. **Expected-failure checks accept crashes.** `crates/guider-daemon/tests/harness/mod.rs`: `fails_within` accepts any non-zero exit code (about lines 65-68), including 101 from a panic. `Daemon::finish` returns a `bool` (about lines 131-134), so `assert!(!daemon.finish())` in `tests/replay.rs` (about line 100) also passes when the replay thread panics.
   - Intended: `finish` returns the `ExitStatus`, and one `rejected(status)` helper requires the specific exit code the daemon uses for a rejected input.
   - Done when: a deliberate `panic!` on the rejection path fails these tests.
3. **The Alpaca fake can still poison its mutex.** `crates/guider-alpaca/tests/support/mod.rs`: `State::handle` runs under the lock (about line 166) and can panic on an unexpected request; `Fake::lock` unwraps (about line 96), so the test reports `PoisonError` instead of the cause. Inferred from the code, not reproduced. Intended: have `handle` return a `Result` that is unwrapped outside the lock, or recover the guard with `PoisonError::into_inner`.
4. **Session tests were moved more than split.** `crates/guider-session/tests/session/`:
   - Misfiled: `calibration.rs` (about lines 77-90) is a guiding-pause scenario; `interruption.rs` (about lines 224-245) is a mount-fault budget.
   - The pause half of `interruption.rs` (about lines 281-299) asserts nothing.
   - Calibration bring-up is typed four times in `calibration.rs`; add a `calibrating()` helper beside `guiding_with(cfg)`.
5. **The process guard is not shared across crates.** `crates/guider-shadow/tests/observer.rs` (about lines 9-15) spawns the binary and calls `wait_with_output` with no deadline in non-ignored tests. `crates/guider-simulator/tests/feedback.rs` and `crates/guider-core/tests/assistant.rs` have their own loops. Share the daemon harness `Process` through a `#[path]` module, as `crates/guider-daemon/tests/bridge.rs` already does for the Alpaca fake.
6. **Bring-up and literals are pasted in the daemon bridge tests.** `crates/guider-daemon/tests/bridge.rs` constructs the camera and telescope fake pair about eight times with a bare `33`, repeats `set_connected`, and has two hand-rolled poll loops with different deadlines. Intended: `rig(star)`, `wait_for_call(&fake, op)` on the harness deadline, and `Config::REFERENCE_SIZE` wherever tests build the reference frame (five copies of the single-star frame across crates).
7. **Smaller.** Driver unit tests re-implement the `run` loop because `Rig` holds concrete Alpaca types (`crates/guider-daemon/src/bridge.rs`, test module). `crates/guider-daemon/src/main.rs` keeps its tests between production functions with no `mod tests`. Several multi-scenario tests remain: `device/mount.rs`, `tests/startup.rs`, `crates/guider-protocol/tests/rpc.rs` (about lines 64-147), `crates/guider-core/tests/rc51.rs` (ignored).

## C. Verification tooling

C2, C3 and C4 were confirmed against the source. The rest rests on the tooling reviewer's report, which ran 13 of the 14 runner unit tests (all passed; one skipped because it compiles C++).

1. **`scripts/test_verification.py` still mostly mocks.** The success path of `oracle.local_blob` is never exercised, and the failing-step and cargo-output tests assert against mocked data. Intended: `git init` a temporary repository with one blob, point a pin at it, and assert bytes, digest mismatch and absent path. For propagation, patch `ROUTINE` with two trivial Python steps and assert the second never ran.
2. **`scripts/check_negative.py` is not a table.** The 15 mutators are module-level functions, but the cases are sequential `check(...)` calls inside `__main__`, far from their mutators. Its own "1 passed" test is a weaker copy of `ignored_test.run_ignored`. Intended: one `CASES` tuple and a loop, sharing the exactly-one-test assertion.
3. **Seven scripts do their work at import.** No `__main__` guard in `verification/fixtures/migration/check.py`, `shadow/check.py`, `simulation/check.py` and `shadow/daemon/{build,compare,inspect_trace,trial}.py`. The `if not __debug__` guard is copied into four of them and `scripts/check.py`, and is missing from other assert-based scripts that the README allows running directly. Intended: a `main()` in each and one assertion guard in `scripts/oracle.py`.
4. **Three reference inputs sit outside the manifest.** `verification/reference/source.json` pins `historical`, `fork`, `phd2` and `insight`. `verification/fixtures/ara/run.sh` hard-codes an ARA revision and `../openastro-ara`. `verification/fixtures/bridge/{run,alpha}.py` expect AlpacaBridge binaries at a revision recorded only in prose. `verification/fixtures/package/check.py` expects a hand-built fork binary. Intended: `ara` and `bridge` pins, and one shared fork-export helper.
5. **Repeated sequences that want one helper.** "Write pinned files, then compile" appears six times (`baseline.py`, `calibration_reference.py`, `session_kernel.py`, `star_reference.py`, `insight/check.py`, `phase2_reference.py`); add `oracle.export(key, dest, names)`. The musl build is inline in three places. The repository root is re-derived by counting parents in many scripts that already import `oracle`.
6. **Smaller.** `oracle.checkout` returns a `(path, explicit)` tuple that one caller discards; raise inside or return a named type. `phase2_reference.py` forces `clang++` and ignores `CXX` while every other check honors it. `bridge/run.py` forces `CARGO_NET_OFFLINE`, overriding `--fetch`. The port-pair literals 3680 and 4399 are repeated in three fixture scripts. `shadow/daemon/README.md` and `verification/phase2.md` describe ignored tests run by hand with no pass count asserted.

## D. Agent-facing instructions

Confirmed against the files.

1. **"Take the next task" currently leads to paused or unavailable work.** `AGENTS.md` step 2 says to take the first ready item in the queue. In `verification/README.md` the ready rows are ALPHA-002, ALPHA-003 and ALPHA-004 (new daemon capabilities, which the active owner instruction pauses), "Field preparation" (private field evidence that an agent cannot collect) and DESI-003 (open, needs scientific review). Nothing tells an agent that no row is takeable.
   - Fix: mark the paused rows "Blocked · owner clearance" and the field row "Owner only", and have the active instruction name what an agent may take now (for example the follow-ups in this report).
2. **Two push rules conflict.** The active instruction at the top of `AGENTS.md` forbids pushing without explicit authorization. The section "Commits and milestone pushes after the hold" tells agents to push when a milestone completes. The heading's "after the hold" is now ambiguous because the hold is lifted for commits only.
   - Fix: one sentence in the active instruction stating that it overrides the commit and push section until the owner removes it, and what removes it.
3. **The queue buries open work and has no status vocabulary.** About 70 rows, with the handful of actionable ones at the bottom. Statuses in use include Reviewed, Passed, Passed locally, Triaged, Tested, Ready, Open, Awaiting and "Local commit authorized", none defined.
   - Fix: an "Open work" table first and a "Completed cases" table after it. Define the statuses once in `docs/software-factory.md`.
4. **`applyTo` globs miss code their own rules discuss.**
   - `.github/instructions/scientific-verification.instructions.md` applies to algorithms, calibration, stars and simulator, but its worked example GA-001 lives in `crates/guider-core` (the Guiding Assistant), which is not listed. `crates/guider-image` is also absent.
   - `.github/instructions/equipment.instructions.md` states "Shadow runners must lack actuator access" but does not apply to `crates/guider-shadow/**`, nor to `guider-recording` or `guider-simulator`.
   - The index in `docs/agent-instructions.md` routes by kind of work while these files route by path, so the two can disagree. Keep the index as the canonical router and widen the globs to match it.
5. **`docs/coverage.md` states a threshold the gate does not use.** It gives "at least 95% line coverage" and "the initial workspace baseline is 100% of 23 lines". `scripts/coverage.py` uses `max(95, BASELINE_PERCENT)` with the baseline at 100, and the hardening record reports 4,880 of 4,880 lines. State the effective rule (100% of instrumented lines, never lowered) and move the history to `STATUS.md`.
6. **Durable rules from these three review rounds are only partly written down.** `.github/instructions/engine.instructions.md` now covers state ownership, planned versus delivered corrections and shared types. Missing, and worth one line each:
   - In engine: fix a defect in the layer that owns the knowledge; nothing is `pub` solely for a test.
   - In verification: test policy in the crate that owns it and keep adapter tests to transport; bound every child process and read with the shared harness; an expected-failure check asserts the specific exit code; every script has a `main()` and runs through the catalog.
7. **Rules are restated across files.** Coverage obligations appear in `AGENTS.md` (Method), `verification.instructions.md` and `docs/coverage.md`. The scientific-escalation pointer appears four times. "Run `scripts/check.py`" appears three times. `AGENTS.md` itself requires one canonical rule per topic; reduce the copies to links.
8. **The hold state lives in four places.** `AGENTS.md`, the top queue row, `STATUS.md` and `architecture-hardening.md` each describe it and must be edited together. Keep the state in the queue row and leave a one-line pointer in `AGENTS.md`.
9. **The glossary lags the instructions.** `CONTEXT.md` does not define terms the instruction files now rely on: step, request, event, planned versus delivered correction, worker, capture area, pin, oracle, negative control, pilot, and the case classes Preserve, Correct, Investigate and Replace.
10. **Smaller.** The first line of `AGENTS.md` addresses the human ("You can start with just 'Take the next task.'"). The Method section links an external plugin repository that the following sentence makes unnecessary. `.cursor/rules/project.mdc` and `.github/copilot-instructions.md` word the same pointer differently ("in full" appears in one).

## Checked and found clean

- Session: explicit modes, one dispatch per frame, plan carried with the pending move, per-request IDs.
- Daemon driver: forwards session events unchanged, per-request cancel token, no result rewriting.
- Calibration: single writer for phase and pending pulse.
- Protocol: one envelope, one notification policy, one method table.
- Shared types imported directly from `guider-types`; equipment independent of calibration.
- `Config::REFERENCE_SIZE` replaces the production 33×33 literals.
- Tooling: one catalog feeds both execution and `--list`; one checkout resolver driven by the manifest; every ignored-test wrapper asserts exactly one pass; no `sys.path` edits; C and C++ builds go through `scripts/oracle.py`.
- Tests: daemon harness bounds every blocking call; no Debug-string oracles; no hand-written `Step` literals in the session tests.

## Suggested order

1. D1 and D2. They change what an agent does next and cost a few lines.
2. B2. It is the only item that can hide a real failure.
3. B1, then B3 and B5.
4. C3 and C2, then C1.
5. D3 to D6.
6. The remaining minor items when the next change touches those files.

After each step run `python3 scripts/check.py` and report the working tree state and residual risks. Do not push.
