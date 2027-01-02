# OpenAstro Guider RS · Project status

**Updated January 1, 2027 · Maintainability review complete · Phase 11 preparation · Phase 10 field evidence pending · Alpha pending**

**Can I replace the C++ guider yet?** No. Keep using `openastro-guider` for imaging. ARA now drives a [simulated guiding session](verification/fixtures/ara/README.md#alpha-001--ara-session-with-two-alpacabridge-fakes) through Rust and AlpacaBridge. The trial uses a fixed star and calibration. [ARA’s full tuning wizard](verification/ara-wizard-review.md) still needs measured calibration and assistant support. No physical equipment has been tested.

**Next up** — The owner authorized publishing the reviewed changes. Resuming production integration still requires [owner clearance](verification/README.md#open-work).

**Field evidence** — Use the [field checklist](verification/field-night.md) with C++ during normal imaging. After integration clearance, verify saved captures and profile changes in the simulator, then load migrated settings and calibration assets. In parallel, arrange an authorized [synchronized field capture](verification/shadow-source-review.md#evidence-that-would-change-the-verdict) with C++ in sole control. Ordinary GuideStep logs omit essential inputs. Keep the short simulator probe off working rigs.

**Fork coverage** — [128 issues mapped by phase](verification/fork-review.md). Defect-map noise thresholds, assistant recommendations and parts of Predictive PEC remain open.

**Before field use** — [Interruption tests](verification/session-review.md) verified controller resets and pulse limits under replay. Keep predictive guiding disabled until the remaining estimator differences are resolved. Physical dither direction, camera timing and actual pulse delivery still need evidence.

## Contents

- [Major milestones](#major-milestones)
- [Test coverage](#test-coverage)
- [Phase checklist](#phase-checklist)
  - [0 · Scientific baseline](#phase-0-scientific-baseline)
  - [1 · Automated comparisons](#phase-1-automated-comparisons)
  - [2 · Guide algorithms](#phase-2-guide-algorithms)
  - [3 · Image processing](#phase-3-image-processing)
  - [4 · Star detection and tracking](#phase-4-star-detection-and-tracking)
  - [5 · Calibration](#phase-5-calibration)
  - [6 · Guiding state machine](#phase-6-guiding-state-machine)
  - [7 · Equipment and Alpaca](#phase-7-equipment-and-alpaca)
  - [8 · Daemon and client compatibility](#phase-8-daemon-and-client-compatibility)
  - [9 · Closed-loop simulation](#phase-9-closed-loop-simulation)
  - [10 · Shadow deployment](#phase-10-shadow-deployment)
  - [11 · Supervised imaging](#phase-11-supervised-imaging)
  - [12 · Production adoption](#phase-12-production-adoption)
- [Future guiding and tuning goals](#future-guiding-and-tuning-goals)
- [Decisions and evidence](#decisions-and-evidence)

## Major milestones

- [x] **Architecture hardening** · [Implementation, verification and independent agent review](verification/architecture-hardening.md) completed locally.
- [x] **Final review** · [Maintainability approved](verification/architecture-hardening-review.md#verdict) at `3977afa` after [third-pass verification](verification/architecture-hardening.md#third-pass-local-results).
- [x] **Baseline** · [Phase 0](#phase-0-scientific-baseline) — Both pilot expectations independently reviewed.
- [x] **Automated verification** · [Phase 1](#phase-1-automated-comparisons) — Every change can be checked for regressions.
- [x] **Guide algorithms** · [Phase 2](#phase-2-guide-algorithms) — [Seven controllers passed local review](verification/phase2-review.md).
- [x] **Image processing** · [Phase 3](#phase-3-image-processing) — [Independent review](verification/phase3-review.md) verified the reference corpus.
- [x] **Star tracking** · [Phase 4](#phase-4-star-detection-and-tracking) — [Field motion](verification/phase4-review.md) verified on simulated shifts.
- [x] **Real guide images** · [DESI comparison](verification/fixtures/desi/README.md) — All three finders agreed on positions. Seven differed from DESI by more than a pixel.
- [x] **Calibration** · [Phase 5](#phase-5-calibration) — [Six simulated runs and independent checks](verification/fixtures/calibration/README.md).
- [x] **Guiding engine** · [Phase 6](#phase-6-guiding-state-machine) — Rust makes reviewed guiding decisions from recorded sessions.
- [x] **Simulated equipment** · [Phase 7](#phase-7-equipment-and-alpaca) — [Independent review](verification/phase7-review.md) verified failure handling over loopback HTTP.
- [x] **Read-only daemon** · [Phase 8](#phase-8-daemon-and-client-compatibility) — ARA followed a replay across reconnect. Independent readers verified [images](verification/fixtures/http/README.md) and [guide logs](verification/fixtures/insight/README.md).
- [x] **Linux trial** · [Phase 8](#phase-8-daemon-and-client-compatibility) — [Two packages and C++ rollback](verification/fixtures/package/README.md) tested locally.
- [x] **Client integration** · [Phase 8 review](verification/phase8-review.md) — ARA configured the simulator and independently followed replay across disconnect.
- [x] **End-to-end simulated guiding** · [Independent review](verification/alpha-review.md) — ARA started guiding, dithered, settled and stopped through the Rust daemon and AlpacaBridge.
- [ ] **Alpha** · [Phase 8](#phase-8-daemon-and-client-compatibility) — First candidate for a drop-in trial with existing clients and simulated equipment.
- [x] **Closed-loop simulation** · [Phase 9](#phase-9-closed-loop-simulation) — [Identity guiding](verification/phase9-review.md) matched the fork across eight simulated sessions.
- [x] **Offline shadow comparison** · [Phase 10 review](verification/shadow-offline-review.md) — The isolated observer matched 120 synthetic frames and rejected five previously ambiguous records.
- [x] **Simulated daemon capture** · [Full C++ trial](verification/shadow-daemon-review.md) — Rust matched 14 frames and all four guiding pulses after offline replay.
- [x] **Concurrent simulation** · [Observer review](verification/shadow-concurrent-review.md) — C++ kept guiding while Rust was suspended. Rust matched all 14 frames after restart.
- [x] **Supervised imaging rehearsal** · [Phase 11 simulation](verification/supervised-imaging.md) — Tested stop, restart and recovery during a dither with loopback equipment.
- [ ] **Field validation** · [Phase 10](#phase-10-shadow-deployment) — Rust observes live sessions while C++ retains exclusive control.
- [ ] **Beta** · [Phase 11](#phase-11-supervised-imaging) — Rust has guided real equipment under supervision.
- [ ] **General availability** · [Phase 12](#phase-12-production-adoption) — Production replacement and rollback have been demonstrated.

Alpha, Beta and general availability are proposed release targets. The [design](docs/design.md#9-implementation-sequence) defines phase completion. The checklists below break each outcome into smaller steps. Checked items have supporting evidence. An empty box means the outcome is still unverified.

## Test coverage

The original baseline covered all 23 instrumented lines. The first branch run caught five missing assistant outcomes (13/18). The [coverage policy](docs/coverage.md) applies to the current workspace.

**4933 of 4933 measured Rust lines and 1046 of 1046 measured branch outcomes executed.** This covers seven guide algorithms, image processing, star tracking, calibration, session replay, simulated equipment, the Guiding Assistant pilot, the daemon with simulated equipment control, the closed-loop model and passive comparison. These counts exclude C#, Python, C++ and test drivers.

| Measure | Local result | Target |
|---|---|---|
| Workspace lines | 4933/4933 · 100% | 100% of instrumented lines |
| [Hysteresis](crates/guider-algorithms/tests/hysteresis.rs) | 29/29 lines · 2/2 branch outcomes · 10/10 reviewed outputs | All algorithm lines and branches |
| [ResistSwitch](crates/guider-algorithms/tests/resist_switch.rs) | 76/76 lines · 20/20 branch outcomes · 92/92 observations | Preserve direction, decision and ten-sample history |
| [Identity, Lowpass, Lowpass2 and ZFilter](verification/fixtures/filters/implementation-review.md) | 164/164 lines · 22/22 branch outcomes · 453/453 observations | Match corrections and reset behavior |
| [Predictive PEC](verification/phase2-review.md) | 297/297 lines · 58/58 branch outcomes · 141/141 steps | Match the short trace and learn across rollover |
| [Shared types](crates/guider-types/src/lib.rs) | 35/35 lines · no instrumented branches | Preserve geometry and device contracts |
| [Alpaca and session worker](verification/fixtures/alpaca/README.md) | 436/436 lines · 106/106 branch outcomes · 49 focused tests | Verify observed state and recovery under faults |
| [Session decisions and replay](verification/fixtures/session/README.md) | 631/631 lines · 138/138 branch outcomes · 37 focused tests | Compare ordered requests, events and interruption behavior |
| [Calibration](verification/fixtures/calibration/README.md) | 764/764 lines · 210/210 branch outcomes · 32 tests | All measured lines, branches and approved cases |
| [Star measurements](verification/fixtures/stars/README.md) | 608/608 lines · 216/216 branch outcomes | All measured lines and reviewed outputs |
| [Image processing](crates/guider-image/tests/corpus.rs) | 270/270 lines · 46/46 branch outcomes | All lines and reviewed pixels |
| [Guiding Assistant](crates/guider-core/tests/assistant.rs) | 80/80 lines · 18/18 branch outcomes · 4/4 reviewed cases | Termination and correct recommendations |
| [Daemon and protocol](verification/rpc-review.md) | 1296/1296 lines · 156/156 branch outcomes · 51 focused tests | Verify client isolation, wire behavior and compatibility |
| [Closed-loop simulator](verification/fixtures/simulation/README.md) | 54/54 lines · 10/10 branch outcomes · 960 matching pulse pairs | Match the fork and satisfy independent performance limits |
| [Passive observer](verification/fixtures/shadow/README.md) | 193/193 lines · 44/44 branch outcomes · five process tests | Compare complete captures and reject ambiguous records |
| Phase 1 pilot cases | 2 of 2 pass locally and in CI | Both locally and in CI |
| Guide algorithm mutation tests | Prior run caught 51/51 compilable changes · [11/11 targeted Phase 2 changes caught](verification/phase2.md#verification-controls) | Investigate survivors |
| [Image mutation tests](verification/fixtures/image/README.md#rust-comparison) | 14 caught · 1 equivalent | Investigate survivors |
| Guiding Assistant fuzzing | 10,000 generated inputs, no failure | [Window invariants](docs/coverage.md#extended-checks) |

The [coverage checks](scripts/coverage.py) rejected earlier runs with uncovered lines and five missed branch outcomes. Both now pass locally. [Session tests](crates/guider-session/tests/session.rs) exercise selected transitions. The [equipment tests](crates/guider-alpaca/tests/device.rs) use an exclusive worker and a simulated bin-1 monochrome camera. Hardware behavior, real-sky accuracy and full client initialization remain unmeasured.

## Phase checklist

### Phase 0. Scientific baseline

**Complete · December 31, 2026** — We can distinguish behavior to preserve from defects to correct.

- [x] **Reproduce the historical calculations.**
  - [x] Pin the [C++ source revision and checksums](verification/reference/source.json).
  - [x] Reproduce [ten corrections, the control result and the timeout](verification/reference/observed.json) with the [isolated runner](scripts/baseline.py).
- [x] **Review what Rust should do.**
  - [x] Assign owners and proposed classifications to [all 46 audit reports](verification/audit-review.md).
  - [x] Approve the [Hysteresis correction sequence](verification/fixtures/hysteresis/review.md) including reset and threshold behavior.
  - [x] Approve the [Guiding Assistant gap example](verification/fixtures/assistant-gap/review.md) including a second signal that exposes incorrect window selection.

### Phase 1. Automated comparisons

**Complete · December 31, 2026** — Both pilots passed independently and in [hosted CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53050275942). Extended coverage, mutation and fuzz checks passed locally and remain manual in CI.

- [x] **Make failures easy to diagnose.**
  - [x] [Detect the first changed correction](crates/guider-algorithms/tests/hysteresis.rs) and report its step, expected value, actual value and units.
  - [x] [Distinguish a wrong result, a failed process and a timeout](crates/guider-core/tests/assistant.rs).
- [x] **Measure test coverage and effectiveness.**
  - [x] Run the [line coverage gate](scripts/coverage.py) and verify that a regression fails.
  - [x] Exercise the [minimum-move property](crates/guider-algorithms/tests/hysteresis.rs) with generated histories.
  - [x] Verify [branch coverage, mutation testing and fuzz infrastructure](docs/coverage.md#extended-checks) locally.
- [x] **Run both pilots repeatably.**
  - [x] Compare both Rust pilots with reviewed expectations, including [both gap-test amplitudes](verification/fixtures/assistant-gap/README.md).
  - [x] [Independently review the implementations and coverage controls](verification/phase1-review.md).
  - [x] Confirm [deliberate failure and recovery](https://github.com/cavenine/openastro-guider-rs/actions/runs/53050275942) for both pilots locally and on GitHub.

### Phase 2. Guide algorithms

**Complete · December 31, 2026** — [Independent review](verification/phase2-review.md) approved the tested single-axis corrections.

- [x] **Match the reviewed controller behavior.**
  - [x] Match the [Hysteresis pilot](verification/fixtures/hysteresis/review.md).
  - [x] Match [ResistSwitch](verification/fixtures/resist-switch/README.md) on eight reviewed sequences and [3,473 independently generated inputs](verification/fixtures/resist-switch/implementation-review.md).
  - [x] Verify [Identity, Lowpass, Lowpass2 and ZFilter](verification/fixtures/filters/implementation-review.md).
  - [x] Exercise [thresholds, reversals, resets and settings changes](crates/guider-algorithms/tests/filters.rs).
- [x] **Check long-running prediction.**
  - [x] Test Predictive PEC through [dithers](verification/fixtures/predictive-pec/implementation-review.md) and [history buffer rollover](verification/phase2.md#correct).
  - [x] Resolve or document [differences and remaining physical questions](verification/phase2.md#investigate-before-field-use).

### Phase 3. Image processing

**Complete · December 31, 2026** — [Independent review](verification/phase3-review.md) confirmed the tested pixel operations. Star detection follows in Phase 4.

- [x] **Build a [repeatable image collection](verification/fixtures/image/README.md).**
  - [x] Include synthetic frames with known pixel values and representative real frames.
  - [x] Cover noise, saturated pixels, hot pixels and uneven frame dimensions.
- [x] **Verify each processing step.**
  - [x] Verify [dark subtraction and raw saturation](crates/guider-image/tests/corpus.rs).
  - [x] Check [binning and filtering](crates/guider-image/tests/corpus.rs).
  - [x] Check [defect maps and repairs](verification/fixtures/image/README.md#rust-comparison).
  - [x] Compare processed images with [reviewed reference values](verification/fixtures/image/corpus-review.md) across the collection.

### Phase 4. Star detection and tracking

**Complete · December 31, 2026** — [Independent review](verification/phase4-review.md) confirmed motion from supplied stars. Automatic selection near calibration edges, wrong-lock rates and physical guiding remain open.

- [x] **Find and follow individual stars.**
  - [x] Validate [position, brightness, saturation and rejection of empty sky](verification/fixtures/stars/implementation-review.md).
  - [x] Compare [1,452 real cutouts](verification/fixtures/desi/results-review.md) against both C++ finders and isolate four large discrepancies with a test defect map.
  - [x] Exercise [star loss and recovery near frame edges](crates/guider-stars/tests/tracking.rs).
- [x] **Verify multi-star accuracy.**
  - [x] Compare single-star and multi-star estimates against [known field motion](verification/fixtures/stars/README.md#sustained-shift).
  - [x] Check [true displacement and mean lock offset](verification/fixtures/stars/README.md#known-motion) alongside reported tracking error.

### Phase 5. Calibration

**Complete · December 31, 2026** — [Independent review](verification/phase5-review.md) passed simulated calibration and reuse. Sky-only rotators require recalibration on reuse. Physical rotation and high-declination accuracy still need field checks.

- [x] **Measure both axes.**
  - [x] Check [rates, angles](verification/cal-run.md) and direction under drift, backlash and failed pulses.
  - [x] Test [mirrored views](verification/cal-transform.md), different declinations and non-square measured axes.
- [x] **Keep calibration valid as the telescope moves.**
  - [x] Exercise [meridian flips, simulated mechanical turns and logical synchronization](verification/cal-adjust.md).
  - [x] Verify [reuse and invalidation](crates/guider-calibration/tests/adjust.rs) and [failure recovery](verification/cal-run-review.md).

### Phase 6. Guiding state machine

**Complete · December 31, 2026** — [Independent approval](verification/phase6-review.md) covers 27 synthetic inputs and 51 ordered outputs. The five real logs include offsets and pulse records but lack camera frames. Seven planned pulses have zero duration in the logs. Their delivery is unknown.

- [x] **Coordinate a session.**
  - [x] Cover [capture, guiding](verification/session-review.md), pause, dithering, settling and stop.
  - [x] Exercise [star recovery, delayed completions](crates/guider-session/tests/session.rs) and cancellation.
  - [x] [Reset stale predictions](verification/session-review.md) before resuming interrupted tracking and verify pulse limits.
- [x] **Replay recorded sessions deterministically.**
  - [x] Supply [frames, timestamps, commands and device results](verification/fixtures/session/README.md).
  - [x] Compare [events and pulses](verification/phase6-review.md) in order. Review [each log difference](verification/rc51-review.md).

### Phase 7. Equipment and Alpaca

**Complete · December 31, 2026** — The [loopback simulator](verification/fixtures/alpaca/README.md) verified camera, mount and rotator behavior over ASCOM Alpaca. Recovery requires a new frame. A driver that mislabels old pixels as current can still defeat this check.

- [x] **Exercise equipment operations.**
  - [x] Connect a [simulated camera, mount and rotator](verification/fixtures/alpaca/README.md) without vendor libraries.
  - [x] Confirm commanded state against [observed device responses](crates/guider-alpaca/tests/device.rs).
- [x] **Recover from faults.**
  - [x] [Restore the full sensor](verification/fixtures/alpaca/README.md#alpaca-003) after losing a star in a cropped exposure.
  - [x] Test [partial writes, connection loss, failed pulses and late responses](crates/guider-alpaca/tests/device.rs).

### Phase 8. Daemon and client compatibility

**Design exit passed · Alpha pending** — [Independent review](verification/phase8-review.md) verified ARA integration and client disconnects. The additional replacement checks remain open below.

- [x] **Verify ARA setup and disconnect isolation.**
  - [x] Verify the [AlpacaBridge camera, telescope and rotator](verification/bridge-spec.md) with the Rust device adapters.
  - [x] Verify [ARA profile initialization and simulator configuration](verification/ara-connect-spec.md).
  - [x] Check [read-only RPCs and event order](verification/fixtures/rpc/README.md), errors, ports and [replay image endpoints](verification/fixtures/http/README.md).
  - [x] Verify [slow, disconnected and reconnecting clients](verification/rpc-review.md) leave guiding decisions unchanged during replay.
  - [x] Verify the [ARA event listener and read-only calls](verification/fixtures/ara/README.md) against the Rust process.
- [ ] **Drive a simulated imaging session for alpha.**
  - [x] [Guide through ARA and AlpacaBridge](verification/fixtures/ara/README.md#alpha-001--ara-session-with-two-alpacabridge-fakes) with unchanged client and Bridge production code and a custom fake star.
  - [x] Verify [early stop, pulse interruption, reconnect and shutdown](verification/alpha-review.md#reassessment-after-corrections).
  - [ ] Verify commands that change equipment, session state and stored profiles, including asynchronous completion and saved captures.
- [ ] **Run [Get guiding ready](verification/ara-wizard-review.md) through unchanged ARA.**
  - [ ] Measure mount response after forced recalibration and verify no-motion failure, cancellation and reconnect.
  - [ ] Verify drift measurement, backlash, recommendations and the guided check with a simulated clock.
  - [ ] Confirm settings restoration and the shorter repeat-night path.
- [ ] **Test the proposed drop-in installation.**
  - [x] Check [offline migration on synthetic copies](verification/fixtures/migration/README.md) of profiles, calibration, dark library and defect map.
  - [ ] Load migrated settings and assets in Rust and compare calibrated measurements with C++.
  - [x] Check [replay guide logs](verification/fixtures/insight/README.md) with the OpenAstro Guide Insight parser.
  - [x] Trial [Linux packages, temporary service startup and C++ rollback](verification/fixtures/package/README.md) on native x86-64 and emulated ARM64.

### Phase 9. Closed-loop simulation

**Complete · December 31, 2026** — [Independent review](verification/phase9-review.md) confirmed matching pulses on 960 frames with fixed calibration. Worst true radial RMS was 0.122 px against a 0.25 px limit. This comparison covers the fork’s Identity kernels. A direct upstream PHD2 comparison and real-sky measurements remain open.

- [x] **Compare independently evolving simulations.**
  - [x] Give [both engines](crates/guider-simulator/tests/feedback.rs) the same starting conditions and disturbances.
  - [x] Exercise [seeing, wind, periodic error, drift, backlash and camera latency](verification/fixtures/simulation/README.md).
- [x] **Evaluate performance against agreed targets.**
  - [x] Define [motion, peak, recovery and latency limits](verification/sim-spec-review.md) before the comparison.
  - [x] Publish [motion, recovery, latency and control results](verification/fixtures/simulation/README.md#results). All eight runs met the approved limits.

### Phase 10. Shadow deployment

**In progress** — The [isolated C++ capture](verification/fixtures/shadow/README.md) pairs synthetic pixels with decisions. Real-session verification remains open.

- [ ] **Isolate the Rust observer.**
  - [x] Verify the [bounded capture queue](verification/fixtures/shadow/pressure.cpp) with a stalled reader and concurrent delivery.
  - [x] Match [six isolated C++ observations](verification/fixtures/shadow/README.md), including signed pulses before and after limits.
  - [x] Verify [OS restrictions, replay and restart](verification/shadow-offline-review.md) on x86-64 Linux.
  - [x] Recompute primary centroids, controller decisions and signed pulse plans from a [disposable daemon trial](verification/fixtures/shadow/daemon/README.md).
  - [x] Compare [simulated runs with and without a reader](verification/shadow-reader-review.md) through a stall, forced exit and restart.
  - [x] Match the [concurrent Rust observer](verification/shadow-concurrent-review.md) against a control run and catch a reversed RA request at frame 9 during replay.
  - [ ] Verify isolation and dispatch timing with the production guider.
  - [ ] Feed both engines the same field observations and command timeline.
- [ ] **Explain field differences.**
  - [ ] Turn the first unexplained difference in each session into a reproducible case.
  - [ ] Resolve or approve differences before granting Rust control of hardware.

### Phase 11. Supervised imaging

**Preparation in progress · Beta target** — [Supervised trial checklist](verification/supervised-imaging.md). Only loopback rehearsal is underway. Field operation still requires Phase 10 evidence and operator authorization.

- [x] **Rehearse cancellation on simulated equipment.**
  - [x] Verify [stop before each mount request](verification/trial-stop-review.md) and suppress Dec after uncertain RA delivery.
  - [x] Reject restart while a correction is outstanding and ignore its late duplicate.
- [x] **Rehearse a dither with simulated star loss.**
  - [x] Verify [direction, full-frame recovery and a fresh settling interval](verification/trial-dither-review.md).
  - [x] Cancel the next exposure before any camera request.
- [ ] **Prepare a supervised trial.**
  - [ ] Confirm operator authorization, exclusive control, stop procedure and fallback.
  - [ ] Check calibration, pulse direction and star recovery on the test setup.
- [ ] **Complete supervised sessions.**
  - [ ] Exercise guiding, dithering, settling and recovery during imaging.
  - [ ] Review guiding logs and resulting images for tracking quality and operational failures.

### Phase 12. Production adoption

**Planned · General availability target** — Decide when Rust can replace the current daemon for routine observing.

- [ ] **Demonstrate reliable operation.**
  - [ ] Review unattended session results, restart behavior and remaining operational risks.
  - [ ] Document supported configurations, known limitations and troubleshooting.
- [ ] **Prove the migration is reversible.**
  - [ ] Rehearse upgrade and rollback with saved configuration and calibration data.
  - [ ] Record the release decision and conditions for retiring the C++ service.

## Future guiding and tuning goals

**Aim for less setup time while preserving or improving guiding quality.** First reproduce [Get guiding ready in Phase 8](#phase-8-daemon-and-client-compatibility) under ALPHA-004. The proposals below are open research goals outside the current release criteria.

The [wizard review](verification/ara-wizard-review.md) explains the value of a full run on a new rig or after mechanical adjustments. Calibration measures how pulses move the star. Ten minutes of drift observations with corrections off and a separate Dec backlash test inform exposure, minimum movement and Dec settings. A three-minute guided check informs aggressiveness, settling and dithering. Budget about 21 minutes overall. On an unchanged rig, Auto can reuse prior tuning and still calibrate and check star signal in roughly three minutes. After a mechanical change that leaves the rig identity unchanged, choose Always to repeat the measurements.

ARA owns the workflow, user choices and tuning policy. Rust should expose measurements, calibration, assistant recommendations and safe settings operations through the headless API so other clients can use them too. Keep ordinary PHD2 guiding independent of ARA.

- [ ] **TUNE-001 · Adaptive duration.** Compare early stopping with the full observation on identical traces. Measure time saved and errors in drift and minimum-move estimates. Keep observing when the data are inconclusive.
- [ ] **TUNE-002 · Equipment history.** Test whether prior sessions predict a rig’s response on a later night. Check that changes to the optics, mount or mechanics invalidate stale measurements and allow a manual reset.
- [ ] **TUNE-003 · Continuous optimization.** Generate recommendations during normal guiding with settings held fixed. Compare them offline with the full wizard under changing seeing, dithers and star loss before considering live changes.
- [ ] **TUNE-004 · Confidence scores.** Report uncertainty for each recommendation and explain when to withhold it. Check whether stated confidence matches observed reliability on independent sessions, including weak stars and missing frames.
- [ ] **TUNE-005 · Verify changes and roll back.** Compare matched runs before and after tuning. Demonstrate that a harmful change triggers automatic restoration of the previous settings. Verify readback and report failed restoration to the client.
- [ ] **TUNE-006 · Automatic guide exposure.** Choose exposure using measured mount motion, seeing, guide-star signal and end-to-end correction latency. Start with the [AM5 comparison](verification/field-night.md#tune-006-guide-exposure-comparison). Verify image quality on independent sessions and retain the current exposure when evidence is inconclusive.

Track experiments by ID in the [work queue](verification/README.md#future-investigation). Compare setup time, true field motion in simulation, settling time, pulse activity and lost locks against the unchanged workflow. Confirm field claims with independent observations. Link the reviewed result here before checking a goal.

## Decisions and evidence

| Date | Decision | Evidence |
|---|---|---|
| 2027-01-01 | Closed the maintainability review of `3977afa`. Field evidence and release readiness remain unchanged. | [Final review and follow-up](verification/architecture-hardening.md#final-review) |
| 2027-01-01 | Third review of `356356c` found no production blockers. A daemon panic now fails a rejection test. Consult the queue for current owner instructions. | [Review follow-up](verification/architecture-hardening.md#third-pass-follow-up) · [Open work](verification/README.md#open-work) |
| 2027-01-01 | Addressed the external review. The session reports delivered corrections. Tests cover cancellation, failed camera aborts and queued requests during shutdown. The previous permission applied to `356356c` only. | [Architecture hardening](verification/architecture-hardening.md) |
| 2027-01-01 | [Real image comparisons](verification/fixtures/desi/README.md) and [offline CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53106427311) passed. Keep Phase 10 open for synchronized field evidence. |
| 2027-01-01 | The fixed simulator passed with local x86-64 and remote ARM64 Bridge processes. Keep Alpha pending until saved captures, profile control and migration are verified. | [ARA trial](verification/fixtures/ara/README.md#alpha-001--ara-session-with-two-alpacabridge-fakes) · [Review](verification/alpha-review.md) · [Workspace CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53102682745) |
| 2027-01-01 | Begin Phase 11 simulation while Phase 10 awaits field observations. Keep hardware control with C++. | [Stop rehearsal](verification/trial-stop-review.md) · [Workspace CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53096497562) |
| 2026-12-31 | Phase 8 started. [Read-only CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53083348730) passed. Keep the endpoint on loopback and drain queued events at replay exit. | [Replay and client checks](verification/rpc-review.md) |
| 2026-12-31 | Phase 8 passed [hosted checks](https://github.com/cavenine/openastro-guider-rs/actions/runs/53084088530) and independent review for ARA integration and disconnect handling. Keep C++ for imaging until end-to-end control and migration work in Rust. | [Exit review](verification/phase8-review.md) · [Service trial](verification/fixtures/package/README.md) |
| 2026-12-31 | The concurrent simulation passed locally. Keep C++ in control pending synchronized field observations. | [Independent review](verification/shadow-concurrent-review.md) · [Workspace CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53088571393) |
| 2026-12-31 | The Phase 10 offline comparison passed [CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53086911554). A GuideStep can omit failed pulses. Require paired frames and pre-dispatch requests before judging field parity. | [Source review](verification/shadow-source-review.md) · [Offline recheck](verification/shadow-offline-review.md) |
| 2026-12-31 | Phase 9 passed locally and in [CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53085348812). Preserve this schedule as a regression case and keep active equipment control with C++. | [Independent limits](verification/sim-spec-review.md) · [Exit review](verification/phase9-review.md) |
| 2026-12-31 | Phase 7 passed locally and in [CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53081266421). Keep full frames after star loss and withhold Dec if RA completion is uncertain. | [Independent exit review](verification/phase7-review.md) · [Camera limits](verification/alpaca-camera-review.md) |
| 2026-12-31 | Phase 6 passed locally and in [CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53079662488). Retain the verified exceptions for the five historical logs. | [Session replay](verification/phase6-review.md) · [RC51 comparison](verification/rc51-review.md) |
| 2026-12-31 | Phase 5 passed locally and in [CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53068835418). Require evidence of mechanical motion before rotating saved axes. | [Compatibility decisions](verification/fixtures/calibration/README.md#compatibility-decisions-and-remaining-work) · [Exit review](verification/phase5-review.md) |
| 2026-12-31 | Phase 4 passed locally and in [CI](https://github.com/cavenine/openastro-guider-rs/actions/runs/53065215510). The newer fork is the reference for star tracking. Earlier phases have follow-ups. | [Fork review](verification/fork-review.md) · [Recovery](verification/fixtures/stars/tracking-verdict.md) · [Field motion](verification/phase4-review.md) |
| 2026-12-31 | Phase 3 passed locally and in CI. All 12 image tests passed and the defect selection regression was independently verified. | [Hosted checks](https://github.com/cavenine/openastro-guider-rs/actions/runs/53061390482) · [Corpus](verification/fixtures/image/README.md) · [Exit review](verification/phase3-review.md) |
| 2026-12-31 | A review found that pixel order changed a defect threshold. Replaced the running variance and added six regression examples. | [Counterexample](verification/fixtures/image/defect-review.md) · [Regression](crates/guider-image/tests/corpus.rs) |
| 2026-12-31 | Phase 2 passed locally and in CI. Keep the newest prediction history. Phase 3 can begin. | [Hosted checks](https://github.com/cavenine/openastro-guider-rs/actions/runs/53059833715) · [Scenarios and checks](verification/phase2.md) · [Independent exit review](verification/phase2-review.md) |
| 2026-12-31 | Both Rust pilots passed locally. GA-001 handles the synthetic gap. The production cutoff remains open. | [Results](verification/fixtures/assistant-gap/README.md) · [Extended checks](docs/coverage.md#extended-checks) |
| 2026-12-31 | Phase 2 started. Rust matched the pinned ResistSwitch kernel locally. | [Independent expectations](verification/fixtures/resist-switch/review.md) · [Tests](crates/guider-algorithms/tests/resist_switch.rs) |
| 2026-12-31 | Phase 1 passed. GitHub detected both induced mismatches and confirmed recovery on commit `11176b3`. | [Hosted run](https://github.com/cavenine/openastro-guider-rs/actions/runs/53050275942) · [Independent review](verification/phase1-review.md) |
| 2026-12-31 | Phase 1 started. Rust matched HYS-001 and identified a deliberately changed seventh output. | [Pilot checks](verification/fixtures/hysteresis/README.md) · [Coverage policy](docs/coverage.md) |
| 2026-12-31 | Phase 0 passed. Phase 1 can begin. The general gap threshold and daemon responsiveness remain open. | [Exit record](verification/README.md) · [Independent gap review](verification/fixtures/assistant-gap/review.md) |

[Back to contents](#contents) · [Agent work queue](verification/README.md) · [Design and phase criteria](docs/design.md#9-implementation-sequence)
