# Architecture hardening

January 1, 2027 · Owner-requested external review before committing. Base revision `f0954ce`. Feature integration is paused. The owner authorized a local commit only.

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

The owner supplied an [external review](architecture-hardening-review.md) and authorized a local commit of the follow-up. Wait for explicit permission before pushing or resuming production integration.

## External review follow-up

1. **Delivered corrections** · [Session](../crates/guider-session/src/lib.rs) emits `Planned` at decision time and `Correction` for a zero move or an observed completion. Stop or pause during RA removes an unissued Dec pulse and its limit flag. The daemon forwards the result. The interruption tests cover both signs, both pause modes and Stop on either side of Dec dispatch. An observed reply does not prove physical movement.
2. **Test boundaries** · The private [driver](../crates/guider-daemon/src/bridge.rs) has one set of unit tests. Worker policy uses in-memory devices. The Alpaca bench exercises HTTP behavior. The [daemon harness](../crates/guider-daemon/tests/harness/mod.rs) bounds startup, reads, expected failures and shutdown. Separate tests cover replay, image responses, rotator behavior and camera faults.
3. **Verification** · The runner lists and executes the same definitions, including prerequisites. The manifest supplies checkout variables. Shared helpers build C and C++ references, validate sample hashes and [require exactly one ignored test to pass](../scripts/ignored_test.py). A deliberately missing test failed that check. The runner supplies the import path for shared session reference code. Standalone workflows are documented in the [project README](../README.md).
4. **Calibration** · Handlers return a transition. One place applies it. The per-frame Dec setting remains an input because the [calibration contract](cal-run.md) requires detecting a mid-run mode change.
5. **Session modes** · Frame handling dispatches on the mode once. The target owns lock and average distance. Acquisition and calibration stop separately.

The smaller changes include direct shared-type imports, request-specific cancellation, one RPC target, shared reference dimensions, smaller event-loop handlers, typed test expectations and safer fake-server cleanup. A follow-up audit found two additional failures. The bridge now disconnects the pair after a failed camera abort leaves the connection uncertain. It discards buffered RPCs when the last sender closes. The [bridge integration tests](../crates/guider-daemon/tests/bridge.rs) exercise the abort after acquisition. The driver regression for queued calls failed before the fix and passed afterward.

## Local verification results

The final independent assessment confirmed both shutdown orderings.

- `python3 scripts/check.py` passed after the final shutdown fix. Fourteen verification-runner tests, four acknowledgement tests and 244 standard Rust tests passed. All 16 deliberate mismatches were detected and recovered. Formatting, Clippy with warnings denied, historical pilots, 12 ordered defect maps and the capture boundary passed.
- `python3 scripts/coverage.py` measured 4,880/4,880 Rust lines. `python3 scripts/coverage.py --branches` measured 1,046/1,046 outcomes. Thresholds and exclusions are unchanged. Counts include instrumented source and exclude standalone integration test files. They do not measure scenario completeness.
- `python3 scripts/check.py --oracles` passed with the two pinned source checkouts and local prerequisites after the follow-up. All 1,452 DESI measurements matched the fork. Manual sample and loopback checks passed. A fresh paired shadow trial matched both signed requests and limited durations on every frame across an observer restart. Its negative control detected the changed sign at frame 9. The separate package trial passed locally on x86-64 and emulated ARM64 during hardening.
- Seven tests require special execution. The bounded assistant invokes its worker separately. Additional runs covered three nine-hour simulated PEC sequences, loopback AlpacaBridge camera, telescope and rotator processes, five historical RC51 sessions, four saved daemon traces, the closed-loop simulation and the full DESI sequence. No new field observations or remote CI runs were made.
- A reply that arrives before a Stop command is processed can still complete work. Cancellation cannot retract an already issued pulse. Device timing, motion and physical recovery remain field questions. No claim of full PHD2 compatibility follows from this work.
