# Work queue

See [project status](../STATUS.md) for release readiness and [queue rules](../docs/software-factory.md#queue-statuses) for eligibility and handoff.

## Open work

| ID | Status | Task and completion evidence |
|---|---|---|
| Architecture hardening · owner decisions | Blocked · owner clearance · 2027-01-01 | The [maintainability review](architecture-hardening.md#final-review) is closed. The owner authorized committing the final review follow-up and pushing the accumulated commits to `main`. No unclaimed task is ready. **Do not stage, commit or push additional changes, open a PR or resume production integration without explicit authorization.** This overrides the normal commit and milestone policy. Only an explicit owner instruction lifts the specified restriction. Record it here before resuming that action. |
| Phase 10 · SHADOW-008 | Blocked · awaiting field observations | Triage the first divergence per authorized session. See [required evidence](shadow-source-review.md#evidence-that-would-change-the-verdict). |
| Phase 11 · TRIAL-003 | Blocked · awaiting field comparison and operator authorization | Follow the [trial checklist](supervised-imaging.md#operator-checklist-for-a-future-trial) after the client and equipment path is verified. |
| Alpha · ALPHA-002 | Blocked · owner clearance | Verify saved captures against the fork and ARA. Check frame identity across consecutive sessions, error responses and image bytes using an isolated temporary directory. |
| Alpha · ALPHA-003 | Blocked · owner clearance | Verify profile switching and persistence across daemon restarts. Compare migrated assets and calibrated measurements with the pinned reference. |
| Alpha · ALPHA-004 | Blocked · owner clearance | The Rust simulator rejects forced calibration requested by the [ARA tuning wizard](ara-wizard-review.md). Start with known pulse response, no motion and cancellation, then verify the assistant, guided check and repeat-night path. |
| Field preparation | Owner only | [Collect normal C++ session evidence](field-night.md) privately. Full synchronized replay remains open. |
| DESI-003 | Investigate · scientific review needed | Investigate the remaining three disagreements and test the pixel hypothesis on independent data. Seek scientific review before automatic rejection of compact peaks. |

## Completed cases

| ID | Status | Task and completion evidence |
|---|---|---|
| Architecture hardening | Reviewed · 2027-01-01 | [Final review](architecture-hardening-review.md#verdict) approved maintainability at `3977afa`. [Local results](architecture-hardening.md#third-pass-local-results) and [follow-up decisions](architecture-hardening.md#final-review). |
| HYS-001 review | Reviewed · Codex phase0_review · 2026-12-31 | [Preserve approved](fixtures/hysteresis/review.md). All ten corrections agree exactly. Compare the future Rust trace to the table. |
| GA-001 review | Reviewed · Codex phase0_review · 2026-12-31 | [Correct approved for the synthetic pilot](fixtures/assistant-gap/review.md). Check both amplitudes and exact windows. General gap policy remains open. |
| Audit review | Reviewed · Codex phase0_review · 2026-12-31 | [Triage accepted](audit-review.md). All 46 IDs mapped once. Pin each experiment before promotion and keep unresolved investigations open. |
| Phase 0 exit | Passed · 2026-12-31 | The [pinned calculations](reference/source.json) reproduced both historical outcomes. Both independent pilot verdicts and the 46-report ownership map meet the [exit criteria](../docs/design.md#9-implementation-sequence). Approval covers only the reviewed cases. |
| Phase 1 · HYS-001 | [Reviewed](phase1-review.md) | [Rust trace and mismatch tests](../crates/guider-algorithms/tests/hysteresis.rs) pass. Review against the independently approved trace. |
| Phase 1 · GA-001 | [Reviewed](phase1-review.md) | [Rust results](fixtures/assistant-gap/README.md) match both reviewed amplitudes. Review window progress and the three [failure controls](../crates/guider-core/tests/assistant.rs). |
| Phase 1 · Coverage | [Reviewed](phase1-review.md) | [Line and branch gates, Hysteresis mutations and assistant fuzz smoke](../docs/coverage.md) ran locally. Check scope and negative controls. |
| Phase 1 · Independent review | Reviewed · Codex phase1_review · 2026-12-31 | [Both pilots and local coverage approved](phase1-review.md). The [assistant runner fix](phase1-review.md#ga-001-runner-regression) passed a deliberate mismatch and recovery check. Repeat in hosted CI. |
| Phase 1 · CI | Passed · 2026-12-31 | [Run 53050275942](https://github.com/cavenine/openastro-guider-rs/actions/runs/53050275942) on `11176b36e640607ad7f1f900f9fc458730a54a25` detected the HYS-001 step 7 and GA-001 Dec mismatches and passed both restored cases. Extended checks passed locally. |
| Phase 2 · ResistSwitch | Reviewed locally · 2026-12-31 | [Eight reference traces](fixtures/resist-switch/review.md) and [independent Rust verification](fixtures/resist-switch/implementation-review.md) passed for validated settings and finite inputs. |
| Phase 2 · Filters | Reviewed locally · 2026-12-31 | [453 observations and Hysteresis settings](fixtures/filters/implementation-review.md) passed. |
| Phase 2 · Predictive PEC | Reviewed locally · 2026-12-31 | [141 steps](fixtures/predictive-pec/implementation-review.md) and [three nine-hour feedback replays](phase2.md#correct) passed. Keep the latest 2048 cells. |
| Phase 2 exit | Passed locally · 2026-12-31 | [Independent approval](phase2-review.md) covers the reviewed algorithm scenarios. [Commands, coverage and intentional differences](phase2.md). [Hosted checks](https://github.com/cavenine/openastro-guider-rs/actions/runs/53059833715) passed on `9a26dab`, including all five mismatch and recovery checks. |
| Phase 3 · Corpus | [Reviewed](fixtures/image/corpus-review.md) | [Ten cases](fixtures/image/README.md) including two real CCD crops. [Independent contracts](fixtures/image/spec-review.md) define preserve and correct cases. |
| Phase 3 · IMG-001 | Passed locally · 2026-12-31 | [Three tests](../crates/guider-image/tests/corpus.rs) cover geometry, raw saturation and correction. A 31 ADU mutation at (1,0) failed against 30 and recovered. |
| Phase 3 · IMG-002 | Passed locally · 2026-12-31 | [Twelve bin arrays, ten frames per filter and uneven sizes](../crates/guider-image/tests/corpus.rs) matched. |
| Phase 3 · IMG-003 | Passed locally · 2026-12-31 | [Defect baselines, ordered repairs, selection and tied residuals](fixtures/image/README.md#rust-comparison) passed. Corrected the [integer threshold error](fixtures/image/defect-review.md). [Recheck passed](phase3-review.md). |
| Phase 3 exit | Passed · 2026-12-31 | [Independent approval](phase3-review.md) covers all ten cases. Workspace checks, six deliberate mismatches and both coverage gates passed locally. [Hosted checks](https://github.com/cavenine/openastro-guider-rs/actions/runs/53061390482) passed the workspace, reference and mismatch checks on `25411b4`. |
| Fork review | Triaged · 2026-12-31 | [Open and closed issues](fork-review.md) mapped. Recheck GA-002 (#344, #345, #352, #354), PEC-005 (#353) and IMG-004 (#351 noise floor) before those features are integrated. |
| Phase 4 · STAR-001 | Reviewed locally · 2026-12-31 | [18 single-star comparisons](fixtures/stars/README.md) including #355, clipped sky and raw saturation. |
| Phase 4 · STAR-002 | Passed locally · 2026-12-31 | [Nine tracking tests](fixtures/stars/tracking-verdict.md) passed after three exposure fixes. |
| Phase 4 · STAR-003 | Reviewed · 2026-12-31 | [15 tests](phase4-review.md) cover #343, #262, noise, reference drift and 36 sustained shifts. |
| Phase 4 exit | Passed · 2026-12-31 | [32 star tests](fixtures/stars/README.md), workspace, seven negative controls and both coverage gates passed locally. [Hosted checks](https://github.com/cavenine/openastro-guider-rs/actions/runs/53065215510) passed workspace, reference and negative controls on `7806541`. |
| Phase 5 · CAL-001 | Passed locally · 2026-12-31 | [Reviewed transforms](cal-transform.md) and [signed demands](../crates/guider-calibration/tests/axes.rs) including #348. |
| Phase 5 · CAL-002 | Passed locally · 2026-12-31 | [Fit tests](../crates/guider-calibration/tests/fit.rs) cover both engagements, drift, slack and unreliable histories. |
| Phase 5 · CAL-003 | Passed locally · 2026-12-31 | [Six reference sequences](fixtures/calibration/runs.txt) and [interruption probes](cal-run.md) in [run.rs](../crates/guider-calibration/tests/run.rs). |
| Phase 5 · CAL-004 | Passed locally · 2026-12-31 | [Backlash trials](../crates/guider-calibration/tests/backlash.rs) reject secondary stalls after a provisional result. |
| Phase 5 · CAL-005 | Reviewed · 2026-12-31 | [Adjustment, rotation and restore](cal-adjust.md) plus the [clear guard review](phase5-review.md). |
| Phase 5 exit | Passed · 2026-12-31 | [30 calibration tests](fixtures/calibration/README.md), six C++ replays, eight negative controls and both coverage gates passed. |
| Phase 6 · PEC-005 gap | Passed locally · 2026-12-31 | [Gear midpoint regression](../crates/guider-algorithms/src/predictive_pec/tests.rs) changed the first dark prediction at 5401 s from 1374.99 px to zero. Keep PEC out of session control pending grid, fit subset and signed dither checks. |
| Phase 6 · SESSION-001 | Passed locally · 2026-12-31 | [Reference inputs](fixtures/session/oracle.md), [controller and settling probes](session-spec.md) and [pulse limits](session-pulses.md). |
| Phase 6 · SESSION-002 | Reviewed · 2026-12-31 | [18 session tests and corrections](session-review.md), including calibration, full pause, pulse order, cancellation and stop. |
| Phase 6 · RC51 | Reviewed · 2026-12-31 | [Five historical sessions](rc51-review.md) pinned all threshold, missing and in-flight observations. Reproduce separately with the local fork pin. |
| Phase 6 · SESSION-003 | Reviewed · 2026-12-31 | [Capture and replay](fixtures/session/README.md) verified 51 ordered events and requests. |
| Phase 6 exit | Passed · 2026-12-31 | [Independent approval](phase6-review.md), workspace checks, nine negative controls and both coverage gates passed locally. Release replay passed including RC51. [Hosted checks](https://github.com/cavenine/openastro-guider-rs/actions/runs/53079662488) verified workspace, reference pilots and negative controls on `222c355`. |
| Phase 7 · ALPACA-001 | [Reviewed](alpaca-camera-review.md) · 2026-12-31 | [Loopback camera](fixtures/alpaca/README.md) checked readbacks, recovery, cancellation and delayed replies against the [reference probes](alpaca-camera.md). |
| Phase 7 · ALPACA-002 | Passed locally · 2026-12-31 | [Pulse deadlines, failed observations and rotator coordinates](fixtures/alpaca/README.md#alpaca-002). |
| Phase 7 · ALPACA-003 | Passed locally · 2026-12-31 | [Session worker](fixtures/alpaca/README.md#alpaca-003) exercised full-frame recovery, standalone camera operation, reconnect and uncertain RA pulses. |
| Phase 7 exit | Passed locally · 2026-12-31 | [Independent approval](phase7-review.md), workspace checks, 41 optimized equipment and session tests, ten negative controls and both coverage gates passed. [Hosted checks](https://github.com/cavenine/openastro-guider-rs/actions/runs/53081266421) verified workspace, reference and mismatch recovery on `4c30845`. |
| Phase 8 · RPC-001 | Passed locally · 2026-12-31 | [Idle wire contract](fixtures/rpc/README.md) and [unchanged ARA transport](fixtures/ara/README.md) verified startup, string IDs and disconnection. |
| Phase 8 · RPC-002 | [Reviewed](rpc-review.md) · 2026-12-31 | [Active replay](fixtures/rpc/README.md#rpc-002--active-replay) matched the no-client control under slow, dropped and reconnecting clients. [ARA](fixtures/ara/README.md) consumed signed guide steps. |
| Phase 8 · LOG-001 | Reviewed · 2026-12-31 | [Guide Insight parser](fixtures/insight/README.md) verified all four pulse pairs and one excluded frame. |
| Phase 8 · HTTP-001 | Reviewed · 2026-12-31 | [HTTP replay](fixtures/http/README.md) verified both data routes, cache identity and 8712 FITS samples. |
| Phase 8 · Read-only daemon | Passed · 2026-12-31 | [Hosted verification](https://github.com/cavenine/openastro-guider-rs/actions/runs/53083348730) on `354277e`, workspace checks, both coverage gates and 11 negative controls. |
| Phase 8 · BRIDGE-001 | Reviewed · 2026-12-31 | [Isolated AlpacaBridge integration](bridge-spec.md) checked connection readback, 48 exact pixels, W250, mechanical angle and disconnect. |
| Phase 8 · RPC-003 | Reviewed · 2026-12-31 | [Public ARA Connect](ara-connect-spec.md) with independent readbacks of the volatile simulator settings. |
| Phase 8 · PACKAGE-001 | Passed locally · 2026-12-31 | [Service trial](fixtures/package/README.md) checked native amd64, emulated arm64 and pinned C++ rollback. |
| Phase 8 · MIGRATE-001 | Passed locally · Codex · 2026-12-31 | [Offline synthetic trial](fixtures/migration/README.md) verified selection, independent copies, conversions and four rejection cases. Rust import remains open. |
| Phase 8 exit | Reviewed · Codex exit8 · 2026-12-31 | [Hosted checks](https://github.com/cavenine/openastro-guider-rs/actions/runs/53084088530) passed on dfb82b4. [Independent review](phase8-review.md) verified ARA and disconnect behavior. Alpha gaps remain in the [replacement checklist](../STATUS.md#phase-8-daemon-and-client-compatibility). |
| Phase 9 · SIM-001 | Reviewed · Codex sim_spec · 2026-12-31 | [Independent envelopes](sim-spec-review.md) and [plant checks](../crates/guider-simulator/tests/plant.rs) for the 120-cycle Identity case. |
| Phase 9 · SIM-002 | Passed locally · Codex · 2026-12-31 | [Closed-loop comparison](fixtures/simulation/README.md) matched all 960 signed pulse pairs. |
| Phase 9 exit | Reviewed · Codex review9 · 2026-12-31 | [Independent integer replay](phase9-review.md) confirmed all eight trajectories. Workspace and both local coverage gates passed. [CI on b8a90c9](https://github.com/cavenine/openastro-guider-rs/actions/runs/53085348812) passed the workspace and all 12 deliberate mismatch and recovery checks. |
| Phase 10 · SHADOW-001/002 | Passed locally · Codex · 2026-12-31 | [Capture and pressure checks](fixtures/shadow/README.md) paired six frames with C++ decisions and bounded copying under reader stalls. |
| Phase 10 · SHADOW-003–005 | Passed locally · Codex · 2026-12-31 | [Replay and comparison](fixtures/shadow/README.md) detect a changed pre-limit request at frame 4. [Source review](shadow-source-review.md) found no eligible field trace. |
| Phase 10 · SHADOW-006 | Reviewed · 2026-12-31 | [Independent recheck](shadow-offline-review.md) verified rejection of five false matches, 120 generated frames, 204 pulses and isolated restart. |
| Phase 10 · SHADOW-007 | Reviewed · 2026-12-31 | [Full simulated daemon](fixtures/shadow/daemon/README.md) matched 14 synchronized images and all guiding commands in [independent review](shadow-daemon-review.md). |
| Phase 10 · SHADOW-007 delivery | Reviewed · 2026-12-31 | [Reader restart](shadow-reader-review.md) recovered all 14 pairs. Commands matched the control. The [previous daemon CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53087699901) passed all 14 negative controls. |
| Phase 10 · SHADOW-007 observer | Reviewed · 2026-12-31 | [Concurrent comparison](shadow-concurrent-review.md) matched all 14 frames after restart. A reversed RA request failed at frame 9 in confined replay. [Workspace CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53088571393) passed. The connected trial runs locally. |
| Phase 11 · TRIAL-001 | Reviewed · 2027-01-01 | [Loopback stop rehearsal](supervised-imaging.md) passed at each request boundary. [Independent review](trial-stop-review.md) covers delayed completions and restart. |
| Phase 11 · TRIAL-002 | Reviewed · 2027-01-01 | [Dither rehearsal](trial-dither-review.md) passed including loss, recovery, settling and stop before exposure. [Workspace CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53096497562) passed on `2e107f4`. |
| Alpha · ALPHA-001 | Reviewed · 2027-01-01 | [ARA through Rust to Bridge](fixtures/ara/README.md#alpha-001--ara-session-with-two-alpacabridge-fakes) passed on two Bridge architectures. [Independent review](alpha-review.md#reassessment-after-corrections) verified event ordering, cancellation and disconnect. [Workspace CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53102682745) passed on `8d1cc6a`. |
| DESI-001 | Reviewed · 2027-01-01 | [Three finders](fixtures/desi/README.md) agreed on positions for 1,452 real cutouts. [Independent review](fixtures/desi/results-review.md) found seven shared deviations over a pixel. [Offline CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53106427311) passed on `1c54954` with 120 samples and 15 workspace negative controls. |
| DESI-002 | Tested · 2027-01-01 | [Known pixel control](fixtures/desi/README.md) reproduced the fork across 121 cutouts. Only a test mask was applied. |

## Future investigation

**TUNE-001 through TUNE-005 · Proposed** · The [tuning checklist](../STATUS.md#future-guiding-and-tuning-goals) tracks adaptive duration, equipment history, continuous optimization, confidence and rollback. Preserve the [ALPHA-004 workflow](ara-wizard-review.md) as the comparison baseline. A first experiment for TUNE-004 could compare reported drift uncertainty with known simulated drift across exposure cadences and missing frames. When work starts, add a queue row under the selected ID with the hypothesis, baseline, reproducible check and evidence. Apply [scientific review](../.github/instructions/scientific-verification.instructions.md) to disputed models or acceptance thresholds.

**TUNE-006 · Proposed** · [Automatic guide exposure](../STATUS.md#future-guiding-and-tuning-goals). Test whether shorter exposures reduce tracking error on a strain-wave mount without amplifying seeing noise. Use the [AM5 field comparison](field-night.md#tune-006-guide-exposure-comparison) to inform offline replay. Compare recommendations against fixed exposures under varying mount motion, seeing and latency. Validate on separate nights and use TUNE-004 confidence and TUNE-005 rollback before enabling automatic changes.

**Performance relative to upstream PHD2** · Match or improve true guiding performance. Compare the [pinned upstream revision](../docs/design.md) directly under matched settings and disturbances, then validate with field observations. Record regressions in motion, recovery or latency separately. The Phase 9 Identity result covers only the OpenAstro fork.

**Predictive PEC** · [Shorter interruptions can produce large predictions](phase2-review.md). Phase 6 tested controller resets, pulse limits and the 5400 s PEC gap guard. Keep predictive control disabled pending the other PEC-005 differences. Keep [physical quadrature, dither sign and forecast timing](fixtures/predictive-pec/spec-review.md) open for specialist review against calibration and timing measurements.

**Kalman filtering** · After the parity baseline, test whether a [Kalman filter](https://en.wikipedia.org/wiki/Kalman_filter) can estimate guide-star position and drift under noisy measurements and missing exposures. Compare with Hysteresis under identical simulated motion, latency and disturbances. Measure true field error, settling time and pulse activity. Review the model assumptions independently before adopting it. This experiment does not block Phase 1.

## Running the reference

Run `python3 scripts/check.py` for the routine offline suite, including the [Phase 2 traces](phase2.md), historical pilots and deliberate mismatches. Use `--list` to see registered checks and prerequisites. Use `--only phase2` to rebuild Phase 2 references, `--oracles` for the extended suite, or `--only package` for the separate package check. No physical hardware is needed.

The [source manifest](reference/source.json) keeps the historical fork at `407a47ba` for its original fixtures and the later fork at `c6a483dc` for the cases reviewed against it. Read the pinned Git objects from `../openastro-guider` or set `GUIDER_CPP` to a checkout containing them. Use `GUIDER_HISTORICAL` when the earlier revision is in a different checkout. The routine CI command adds `--fetch` to allow dependency and checksum-verified reference downloads. It does not update approved observations.

The [driver](reference/pilots.cpp) calls the original calculation functions. A minimal `phd.h` supplies standard headers without wxWidgets. The driver resets the Hysteresis state directly. The gap case tests a function in a bounded child process. Neither test exercises the entire daemon.

## Evidence so far

The [historical observations](reference/observed.json) were recorded with GCC 15.2.0 on Linux using C++17, -O2 and floating-point contraction disabled. HYS-001 produced ten corrections in pixels. GA-001 returned 0.2 pixels on the complete series and exceeded a one-second watchdog with missing samples. The comparison uses exact numeric equality for the recorded doubles. The reviews above record the independent expectations. Rust must terminate on the gap case and return the reviewed recommendation.

Fresh pilot observations and compiler information go to ignored `reports/baseline.json`. The 92 ResistSwitch rows go to `reports/resist-switch.json`. Check command status before using the report. A changed output, crash, control timeout or unexpected gap return fails the command. Keep observations separate from approved Rust expectations. Use `scenarios/` for future simulations, `differential/` for comparators and `replay/` for replay tools. Private recordings belong under ignored `replay/local/`.
