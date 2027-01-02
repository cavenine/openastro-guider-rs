# Architecture hardening

January 1, 2027 · Owner-requested external review. Base revision `f0954ce`. See [open work](README.md#open-work) for current owner instructions.

## Scope and acceptance

| Case | Area | Evidence required |
|---|---|---|
| AH-001 | Shared types and dependencies | One definition of shared coordinates, direction and delivery outcome. Equipment contracts independent of calibration. |
| AH-002 | Session effects | Separate requests from ordered events. Verify cancellation, duplicate replies, recovery and pulse completion with stateful devices. |
| AH-003 | Session modes | Explicit mode transitions and one calibration source. Preserve interruption, loss, pause, settling and replay behavior. |
| AH-004 | JSON-RPC | Single envelope and notification policy. Exercise named and positional parameters, readback and rejected writes on fixed profiles. |
| AH-005 | Calibration phases | Own data by phase. Check the reviewed pulse sequences, refusal, retry, axis reversal, backlash and RA-only boundaries. |
| AH-006 | Device boundaries | Carry actual image geometry through HTTP, classify device errors once and preserve the simulator connection guard. |
| AH-007 | Tests | Shared daemon lifecycle with failure cleanup, separated device tests, stable replay assertions and independent pixel expectations. |
| AH-008 | Verification | Discoverable reference checks, shared compilation and pins, negative controls and documented local and CI prerequisites. |
| AH-009 | Controllers | One reset and correction interface for supported controllers. Leave inactive algorithms disconnected. |
| AH-010 | Review | Review the final diff independently and record the checks, coverage denominators, exceptions and unresolved issues. Owner review is separate. |

## Baseline

The workspace and reference checks passed before edits. The existing fixed Bridge profile accepts a positional 1000 ms exposure and named Auto Dec mode. The equivalent named exposure and positional Dec mode were rejected. Unsupported values were rejected and fixed readback was correct. The issue reproduced was inconsistent parameter parsing. The audit did not reproduce a successful change to a non-default value that was then lost.

Retain the historical fixture revisions and the explicit fixed Bridge simulator safety boundary. No hardware is required. Maintain the [coverage gates](../docs/coverage.md) and report any checks that could not run.

## Implementation evidence

- **AH-001** · [Shared types](../crates/guider-types/src/lib.rs) define coordinates, pulse directions, delivery outcomes and rotation readings. The equipment crate no longer depends on calibration. Pixel frames and calibration samples have distinct names.
- **AH-002 and AH-003** · [Session](../crates/guider-session/src/lib.rs) now has idle, single, acquiring, calibrating, guiding and stopping modes. The configuration owns the axes. A step returns ordered events, one optional request and the ID to cancel if needed. The [worker tests](../crates/guider-session/tests/worker.rs) exercise requests without a network. Capture requests specify full frame or tracking crop. The worker rejects stale IDs before I/O. The daemon logs recovery and stops the bridge on duplicate dispatch.
- **AH-004** · [Shared RPC dispatcher](../crates/guider-protocol/src/rpc.rs) owns envelopes, lookup and notification suppression. The fixed bridge profile accepts equivalent named and positional settings and rejects unsupported changes. A top-level scalar now receives -32700 on the bridge as specified by the [local protocol contract](rpc-spec.md). Bridge batches remain unsupported.
- **AH-005** · [Calibration](../crates/guider-calibration/src/run.rs) keeps measurements with the active phase. The [run tests](../crates/guider-calibration/tests/run.rs) cover refused moves, repeated gaps and RA-only results. The [existing session contract](session-review.md) rejects recalibration with Dec off. Enabling RA-only operation in the session would require a separate design for using a single measured axis.
- **AH-006 and AH-007** · The HTTP store retains frame geometry. Integration tests check 48×32 FITS and JPEG images and the preview size limit. The bridge still requires the approved 33×33 simulator. Alpaca classifies driver errors at the adapter. Device tests are grouped by camera, mount, rotator and worker. Daemon tests share a child-process guard. [Replay stdout](fixtures/rpc/README.md#rpc-002--active-replay) changed from Rust debug text to one JSON object per frame after the listening address. Consumers of the old diagnostic text must migrate. The image corpus uses independent ordered pixel selections.
- **AH-008** · [Verification runner](../scripts/check.py) lists additional reference checks and runs negative controls in the routine suite. [Shared helpers](../scripts/oracle.py) centralize pinned inputs and C++ compilation. The [manifest](reference/source.json) deliberately keeps both historical and later reference revisions so reviewed cases retain their original baselines.
- **AH-009** · [AxisController](../crates/guider-algorithms/src/lib.rs) defines correction and reset for six fixed-cadence algorithms. The existing Identity profile uses the pass-through implementation. Predictive PEC needs time input. No new controller or equipment choices are exposed.

## Supplemental comparison

Local exploratory probes compared the pre-change implementation at `f0954ce` with the refactor. Across 8,192 generated calibration sequences, 310,305 actions agreed. A second probe compared 1,000 seeded sequences of 200 session inputs covering interruptions, bad captures, stale replies and all four Dec modes. Ordered events, cancellation IDs, requests, locks and average distances agreed after translating the old API. The follow-up comparison maps the old correction to the new planned event and checks delivery separately in the interruption tests. The old API had no capture-area field. Dedicated device tests cover crop selection. These probes are local diagnostics outside the checked-in suite. They cannot establish physical mount behavior or validate the original algorithms independently.

## Independent review and corrections

The clean-context reviewer found two inherited issues in the bridge. An observed RA completion after Stop could report a Dec pulse that had never been dispatched. Shutdown also discarded the terminal input. A second reviewer confirmed those fixes and identified a recovery gap. A third confirmed the recovery fix and flagged simultaneous shutdown and job completion.

| Scenario | Regression evidence |
|---|---|
| Stop during RA, then a late successful reply | [Session interruption tests](../crates/guider-session/tests/session/interruption.rs) check both signs, Stop before and after Dec dispatch, and omission of the unissued Dec duration and limit flag. A stale request ends the driver loop. |
| Shutdown while an operation is pending | [Shutdown tests](../crates/guider-daemon/src/bridge.rs) exercise both an outstanding capture and an already completed RA job. Check for closure before consuming the reply so a simultaneous shutdown cannot schedule Dec. The loopback process test also verifies abort and device cleanup. |
| Automatic reconnect with changed or unreadable dimensions | [Bridge tests](../crates/guider-daemon/tests/bridge.rs) reproduced an incorrect connected response. The camera checks sensor size on every connection. The bridge disconnects the pair on failure and refuses guiding until an explicit successful connection. A valid reconnect retains the pair. |

The second review and follow-up are preserved in `356356c`.

## External review follow-up

1. **Delivered corrections** · [Session](../crates/guider-session/src/lib.rs) emits `Planned` at decision time and `Correction` for a zero move or an observed completion. Stop or pause during RA removes an unissued Dec pulse and its limit flag. The daemon forwards the result. The interruption tests cover both signs, both pause modes and Stop on either side of Dec dispatch. An observed reply does not prove physical movement.
2. **Test boundaries** · The private [driver](../crates/guider-daemon/src/bridge.rs) has one set of unit tests. Worker policy uses in-memory devices. The Alpaca bench exercises HTTP behavior. The [daemon harness](../crates/guider-daemon/tests/harness/mod.rs) bounds startup, reads, expected failures and shutdown. Separate tests cover replay, image responses, rotator behavior and camera faults.
3. **Verification** · The runner lists and executes the same definitions, including prerequisites. The manifest supplies checkout variables. Shared helpers build C and C++ references, validate sample hashes and [require exactly one ignored test to pass](../scripts/ignored_test.py). A deliberately missing test failed that check. The runner supplies the import path for shared session reference code. Standalone workflows are documented in the [project README](../README.md).
4. **Calibration** · Handlers return a transition. One place applies it. The per-frame Dec setting remains an input because the [calibration contract](cal-run.md) requires detecting a mid-run mode change.
5. **Session modes** · Frame handling dispatches on the mode once. The target owns lock and average distance. Acquisition and calibration stop separately.

The smaller changes include direct shared-type imports, request-specific cancellation, one RPC target, shared reference dimensions, smaller event-loop handlers, typed test expectations and safer fake-server cleanup. A follow-up audit found two additional failures. The bridge now disconnects the pair after a failed camera abort leaves the connection uncertain. It discards buffered RPCs when the last sender closes. The [bridge integration tests](../crates/guider-daemon/tests/bridge.rs) exercise the abort after acquisition. The driver regression for queued calls failed before the fix and passed afterward.

## Second-pass verification results

The final independent assessment confirmed both shutdown orderings.

- `python3 scripts/check.py` passed after the final shutdown fix. Fourteen verification-runner tests, four acknowledgement tests and 244 standard Rust tests passed. All 16 deliberate mismatches were detected and recovered. Formatting, Clippy with warnings denied, historical pilots, 12 ordered defect maps and the capture boundary passed.
- `python3 scripts/coverage.py` measured 4,880/4,880 Rust lines. `python3 scripts/coverage.py --branches` measured 1,046/1,046 outcomes. Thresholds and exclusions are unchanged. Counts include instrumented source and exclude standalone integration test files. They do not measure scenario completeness.
- `python3 scripts/check.py --oracles` passed with the two pinned source checkouts and local prerequisites after the follow-up. All 1,452 DESI measurements matched the fork. Manual sample and loopback checks passed. A fresh paired shadow trial matched both signed requests and limited durations on every frame across an observer restart. Its negative control detected the changed sign at frame 9. The separate package trial passed locally on x86-64 and emulated ARM64 during hardening.
- Seven tests required special execution at that revision. The bounded assistant invokes its worker separately. Additional runs covered three nine-hour simulated PEC sequences, loopback AlpacaBridge camera, telescope and rotator processes, five historical RC51 sessions, four saved daemon traces, the closed-loop simulation and the full DESI sequence. No new field observations or remote CI runs were made.
- A reply that arrives before a Stop command is processed can still complete work. Cancellation cannot retract an already issued pulse. Device timing, motion and physical recovery remain field questions. No claim of full PHD2 compatibility follows from this work.

## Third-pass follow-up

The third pass assessed maintainability at `356356c`. Retrieve that report with `git show 3977afa:verification/architecture-hardening-review.md`.

### Production and replay

- **A1 and A3** · [Session](../crates/guider-session/src/lib.rs) carries the pending axis and plan in one guide operation. Rust callers should consume `Event::Correction` for completion and inspect `Input::Move` for the terminal device outcome. The redundant public `Event::StepDone` variant was removed. The [timeline test](../crates/guider-recording/tests/timeline.rs) maps observed nonzero corrections to `done`. The original 27 rows are unchanged.
- **A2** · Daemon `Control` owns shared handles. Protocol `Target<'a>` borrows the setup or command sink for one dispatch. This replaces the public generic `Target<S, B>` and its `Clone` implementation. The RPC methods and wire format are unchanged.
- **Comparison** · A local probe compared `356356c` with this revision across 1,000 seeded runs of 200 inputs each in four Dec modes. Removing only `StepDone` from the earlier output yielded identical ordered events including delivered corrections, request IDs and parameters including capture area, cancellations, lock positions and average distances. This temporary differential probe tests compatibility. It cannot verify physical accuracy.

### Regression tests

- **B1, B3 and B4** · [Adapter tests](../crates/guider-alpaca/tests/device/worker.rs) send explicit requests, retaining one dither smoke test. [Session tests](../crates/guider-session/tests/session.rs) check policy, including the result of pausing before a refused RA pulse. A missing fake property reproduced a poisoned lock. Recovery now keeps the call log readable and propagates the original server failure. A clean-context reviewer flagged two coverage gaps during the split. The updated tests cover HTTP 503 during pending reconnect and three consecutive standalone exposures ending in a successful restart.
- **B2 and B5** · The [shared process guard](../crates/guider-daemon/tests/harness/process.rs) bounds subprocess I/O and exit. Startup and replay rejection require exit 1. The permanent startup test simulates exit 101 and failed against the old harness. A separate local Rust panic probe confirmed both rejection paths detect a crash.
- **B6 and B7** · The [bridge tests](../crates/guider-daemon/tests/bridge.rs) share rig setup and polling. Shutdown tests use the same job completion path as production. Session-dependent fixtures use the reference dimensions. Independent lower-level image fixtures keep their own geometry. The [RC51 checks](rc51-review.md) separate controller outputs from pulse decisions.

### Tooling and contributors

- **C1–C3** · The [runner tests](../scripts/test_verification.py) use a temporary Git tree, Cargo suite and failing subprocess. The [negative controls](../scripts/check_negative.py) share the exact pass-count check. Importing fixture modules leaves their workloads idle. Assertion-dependent scripts reject optimized Python.
- **C4–C6** · The [manifest](reference/source.json) pins ARA and AlpacaBridge. Trial builds share a [fork export and build helper](../scripts/reference_build.py). The Bridge check requires the expected checkout, embedded short revision and loopback wrappers. These checks do not prove binary reproducibility. See [local checks](../README.md#run-the-checks) for compiler, input and opt-in choices.
- **D1–D10** · The queue separates open and completed work. The [factory guide](../docs/software-factory.md#queue-statuses) defines which tasks can be claimed. The [index](../docs/agent-instructions.md) routes contributors to the coverage, verification, equipment and engine rules. [Glossary](../CONTEXT.md) entries distinguish planned corrections, observed delivery and case classes.

### Third-pass local results

- The standard Rust suite passed 266 tests. The eight special cases ran separately via the bounded assistant worker, RC51 controller and pulse replays, closed-loop simulation, shadow replay, DESI, long PEC and loopback Bridge checks. The runner passed 15 tests and the observer acknowledgement suite passed four.
- The stable line gate measured 4,933/4,933 lines and the nightly branch gate measured 1,046/1,046 outcomes. Instrumented source includes inline unit tests. The increased count includes test restructuring. Coverage does not establish physical correctness.
- The [ARA probe](fixtures/ara/Program.cs) initially compared the first replay timestamp with the entire JSON object. It now reads `elapsed_ms`. The unchanged pinned client passed idle, replay and simulator trials. The isolated AlpacaBridge ledger recorded two 250 ms West pulses. These were simulated requests.
- Manual `--only samples long-pec`, `--only bridge` and `--only package` checks passed. The package check used a fresh pinned fork build, verified x86-64 and emulated ARM64 replay and restarted C++ with disposable state. Building the fork offline requires system GoogleTest.
- `python3 scripts/check.py` passed before and after the changes. `python3 scripts/check.py --oracles` passed all 13 additional checks, including 1,452 DESI measurements. All 16 deliberate mismatches were detected and recovered.
- On both the cached and freshly instrumented fork builds, the paired simulation matched 14 frames across an observer restart. Both comparisons caught a reversed request at frame 9 after eight matches.
- Independent code review found no remaining blocker in the reviewed scope. No live hardware or remote CI was used. Mutation and fuzz campaigns were not repeated.

## Final review

On January 1, 2027 the [final review](architecture-hardening-review.md#verdict) approved the maintainability of production code, tests, tooling and agent instructions at `3977afa`. All third-pass findings are closed. The reviewer ran `python3 scripts/check.py` successfully. The review did not repeat the oracle, coverage, mutation or fuzz runs. It establishes neither guiding correctness nor field readiness.

- **G1–G3** · After review, [AGENTS.md](../AGENTS.md) names the baseline command, defines pstack and directs contributors to the current owner instruction under a general heading.
- **T1–T5 and X1–X4** · Revisit the [optional tooling and test suggestions](architecture-hardening-review.md#optional-follow-ups) only when working in the affected files.

Local checks of the optional suggestions at `3977afa` found the following.

- **T4** · The [trial](fixtures/shadow/daemon/trial.py) holds both ports while selecting the fake server port.
- **T5** · All 18 Python fixture modules imported with an empty `PATH` and downloads disabled in the extended environment. Automatic discovery in the routine suite would need to account for the optional `astropy` dependency in [migration staging](fixtures/migration/stage.py).
- **X2** · The [worker cancellation test](../crates/guider-alpaca/tests/device/worker.rs) also checks the mapped move reply and recovery state.
- **X3** · In an isolated copy, a second mount pulse after the fake server panicked on a missing property took 5.38 seconds to return `Reply::Refused`.

The owner authorized committing and pushing the review follow-up. See the [open queue](README.md#open-work) for the separate decision on production integration.
