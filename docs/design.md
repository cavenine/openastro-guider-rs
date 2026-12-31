# OpenAstro Guider — A greenfield Rust reimplementation of PHD2

**Design proposal · December 31, 2026**

Use [openastro-guider](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/README.md) as the primary behavioral reference for the Rust implementation and [upstream PHD2](https://github.com/OpenPHDGuiding/phd2) as the reference for guiding theory, algorithms, and broader functionality.

**Preserve proven behavior and correct verified defects.** The C++ implementation tells us what the guider does today. Independent measurements and physical models tell us whether it guides correctly. The guiding engine must run independently of every user interface. All physical equipment access uses ASCOM Alpaca. Vendor SDKs, USB and serial drivers, vendor protocols, and hardware libraries stay in external equipment servers such as AlpacaBridge. Linux and ARA are the proposed first deployment and client targets. The Rust core should remain independent of those choices.

Reference revisions reviewed for this proposal were `openastro-guider` at `407a47ba` and [PHD2 at `9174a180`](https://github.com/OpenPHDGuiding/phd2/tree/9174a18034f2423a5365bffea421b282a08f280c). Source links use the reviewed revision. See the [verification backlog](../verification/README.md) for baseline status.

## 1. What to borrow from Shopify

The most useful part of [Shopify’s Rust rewrite](https://shopify.engineering/rust) was its approach to establishing correctness.

Shopify built a verification system before attempting the bulk of the implementation. The team captured existing behavior in language-independent specifications, executed those specifications against both implementations, and used the differences to drive development. They complemented that with production traffic replay, shadow execution, and simulation.

| Shopify | OpenAstro Guider |
|---|---|
| Existing Ruby renderer | Existing C++ guiding engine |
| Rust renderer | Rust guiding engine |
| Recorded HTTP requests | Recorded guiding sessions |
| Database fixtures | Equipment profiles and calibration data |
| Rendered HTML | Computed corrections and guiding events |
| Side effects | Mount pulses and equipment commands |
| Production traffic replay | Recorded camera frame replay |
| Shadow deployment | Passive parallel guiding |
| Production simulation | Closed-loop telescope simulation |

**Guiding is a stateful, closed-loop control system.** A difference in a correction pulse changes the next image received from the camera. That difference can propagate through the entire session.

Matching individual calculations is necessary, but insufficient. We also need to establish that the complete system behaves correctly over time.

## 2. Why start with openastro-guider?

Upstream PHD2 has significant architectural coupling between its GUI and its guiding engine.

- [`Guider` inherits from `wxWindow`](https://github.com/OpenPHDGuiding/phd2/blob/9174a18034f2423a5365bffea421b282a08f280c/src/guider.h#L137).
- [`MyFrame` handles exposure completion and schedules subsequent exposures](https://github.com/OpenPHDGuiding/phd2/blob/9174a18034f2423a5365bffea421b282a08f280c/src/myframe_events.cpp#L580-L592).
- [`Guider::UpdateGuideState()`](https://github.com/OpenPHDGuiding/phd2/blob/9174a18034f2423a5365bffea421b282a08f280c/src/guider.cpp#L1261-L1552) combines guiding logic, mount scheduling, graph updates, alerts, and UI state.
- The [JSON-RPC event server](https://github.com/OpenPHDGuiding/phd2/blob/9174a18034f2423a5365bffea421b282a08f280c/src/event_server.cpp) accesses the application frame directly.

This architecture reflects PHD2’s history as a desktop application. The OpenAstro fork has already removed the GUI, narrowed equipment integration to Alpaca, established a remote-control API, and extracted portions of the guiding logic.

| Existing work | Value to a Rust rewrite |
|---|---|
| [Guide algorithm kernels](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/src/guide_algorithm_kernels.cpp) | Isolated mathematical implementations |
| [Algorithm parity tests](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/tests/algorithms/test_algorithm_parity.cpp) | Existing differential verification |
| [Calibration state machine](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/src/calibration_run.cpp) | Extracted calibration behavior |
| [Calibration parity tests](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/tests/closed_loop/test_calibration_run_parity.cpp) | Thousands of seeded scenarios |
| [Simulated mount](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/tests/closed_loop/sim_mount.cpp) | Closed-loop verification foundation |
| [Fake Alpaca equipment](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/scripts/fake_alpaca_camera.py) | Hardware-independent integration tests |
| [End-to-end guiding scenarios](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/scripts/e2e_guide_scenarios.py) | Complete daemon verification |
| [API contract](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/design/API_CONTRACT.md) | Compatibility requirements for ARA |

The algorithm parity tests already exercise floating-point boundary conditions, internal state, configuration changes, and resets. This is the foundation for the equivalent of Shopify’s verification infrastructure.

### What the December audit changes

The December 31 guider audit (`guider-audit-2026-12-31.zip`, external input) contains six investigations and three verification reviews. The full JSON contains 137 checks. The auditors rated 53 correct, 51 correct within limits, 32 incorrect, and one undecided. The [independent review](../verification/audit-review.md) found that `checked-table.txt` omits all 22 star checks. The separate `findings-ranked.txt` lists 46 reports (8 high, 12 medium, 26 low). Reviewers marked 44 confirmed and two partially confirmed. These are audit verdicts. Reports overlap, and some describe ARA or equipment configuration. Count unique defects only after reconciling the reports.

Use `audit-full.json` for the underlying experiments and reviewer qualifications, and `gaps-and-notes.txt` for limitations. Archive SHA-256 is `dfd20eb05f2f8502e41cc09b79d5038493f36ac977edcd96114c820d0cd9bfb6`. The revisions above identify the source reviewed here. Establish the exact revision used by each experiment before promoting it to a release test.

| Priority and owner | Evidence | Acceptance test to add |
|---|---|---|
| Immediate · Guider | [Guiding Assistant window calculation](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/src/guiding_assistant_math.cpp#L209) timed out in a local isolated C++ reproduction. A daemon-wide freeze remains unverified. | Require termination and valid output or an explicit insufficient-data result after a sampling gap. Check daemon responsiveness separately. |
| Immediate · Alpaca camera adapter | [Capture skips full-frame writes](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/src/cam_alpaca.cpp#L814) and caches the requested region. A driver can retain the old crop. | Use a camera that retains its region. Capture full frame, subframe, then full frame after star loss. Check actual dimensions and recovery outside the former crop. Inject a failed region write. |
| High · Tracking | [Multi-star refinement](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/src/multistar_refine.h#L238) accepts an average only when its magnitude is smaller. The audit observed worse field motion despite favorable reported RMS. | Measure true field displacement, mean lock offset, and reported RMS separately. Repeat with production controllers, drift, periodic error, and independent image data. |
| High · Rotator and calibration | [Alpaca reads logical position](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/src/rotator_alpaca.cpp#L230). A sync can change the reported angle without physical rotation. | For an off-axis guider, distinguish a coordinate sync from a real camera rotation. Only physical rotation should change the transform. |
| High · Calibration | Audit reports overlap on drift during calibration and RA leakage into Dec. Reviewers disagree on the remedy. | Inject known drift and pure-axis moves across camera angles, mirrored views, and pier sides. Separate noisy angle estimates from actual non-orthogonality before choosing a transform. |
| High · Guider and ARA, separate issues | The [guider polar estimate](https://github.com/open-astro/openastro-guider/blob/407a47ba30c7355bc850844abafdf7c4e12e79d1/src/guiding_assistant_math.cpp#L184) divides by cos(Dec). ARA has separate concerns about undelivered pulses and fit confidence. | Verify projected drift with an independent sky model across declinations and hour angles. Test ARA separately with backlash and inconsistent solves. |
| Follow-up · Control algorithms | Audit reviewers qualified the onset of Predictive PEC degradation and identified overlapping backlash findings. | Exercise buffer rollover at several cadences and compare measured backlash against injected motion and noise. |

The audit’s multi-star simulation used a simplified controller. Its real-session analysis lacked raw guide frames. The numerical results motivate tests and should not become universal performance thresholds. Track urgent C++ fixes independently of the Rust schedule. Keep the original baseline pinned and record each fixed revision alongside it.

## 3. Proposed greenfield architecture

Create an independent Rust repository, provisionally called `openastro-guider-rs`. Carry over the established behavior while giving the implementation a new architecture.

```mermaid
flowchart TB
    A[OpenAstro ARA]
    B[Desktop UI]
    C[Web UI]
    D[CLI / Automation]

    A & B & C & D --> API

    subgraph Daemon["Rust Guider Daemon"]
        API[Command and Event API]
        SESSION[Guiding Session Controller]
        CONFIG[Profiles and Configuration]
        TELEMETRY[Telemetry and Recording]

        API --> SESSION
        CONFIG --> SESSION
        SESSION --> TELEMETRY
        TELEMETRY --> API

        subgraph CORE["Deterministic Guiding Engine"]
            IMAGE[Image Processing]
            STAR[Star Detection and Tracking]
            CAL[Calibration]
            GUIDE[Guide Algorithms]
            CORR[Correction Calculation]

            IMAGE --> STAR
            STAR --> CAL
            STAR --> GUIDE
            CAL --> GUIDE
            GUIDE --> CORR
        end

        SESSION --> CORE
        CORE --> SESSION

        EQUIP[Equipment Interfaces]
        SESSION --> EQUIP
    end

    EQUIP --> ALPACA[ASCOM Alpaca]
    EQUIP --> SIM[Simulator]
    EQUIP --> REPLAY[Session Replay]
```

**The guiding engine must be executable without a UI, network connection, filesystem, hardware driver, asynchronous runtime, or real-time clock.** All of those belong outside the engine. This makes the engine independently testable, deterministic, embeddable, and portable.

### The UI boundary

Run each UI as a separate process.

- The daemon owns the equipment, guiding session, calibration, and configuration.
- The daemon makes all guiding decisions.
- The UI submits commands and consumes telemetry.
- The UI can disconnect, crash, upgrade, or restart while guiding continues.

ARA would be a first-class client. A future native desktop application or browser interface would use the same API. No local UI should have privileged access to engine internals.

Make this a release test. Run the same deterministic session with no client, a slow telemetry consumer, and a client that crashes and reconnects. Compare exposure scheduling, pulse decisions, and session state. Bound client queues and allow stale display frames to be dropped. Reconnecting clients must be able to retrieve a current snapshot without interrupting guiding.

## 4. Proposed Rust workspace

Organize the implementation around domain boundaries.

```text
openastro-guider-rs/
├── Cargo.toml
├── crates/
│   ├── guider-types/
│   ├── guider-image/
│   ├── guider-stars/
│   ├── guider-algorithms/
│   ├── guider-calibration/
│   ├── guider-core/
│   ├── guider-equipment/
│   ├── guider-alpaca/
│   ├── guider-session/
│   ├── guider-protocol/
│   ├── guider-recording/
│   ├── guider-simulator/
│   └── guider-daemon/
├── verification/
│   ├── reference/
│   ├── fixtures/
│   ├── scenarios/
│   ├── differential/
│   └── replay/
└── docs/
```

| Crate | Responsibility |
|---|---|
| `guider-types` | Coordinates, units, measurements, domain types |
| `guider-image` | Raw frames, dark subtraction, defect correction, filtering |
| `guider-stars` | Centroids, SNR, HFD, star selection, multi-star tracking |
| `guider-algorithms` | Mathematical guide algorithms |
| `guider-calibration` | Calibration state machine and transformations |
| `guider-core` | Guiding decisions and state transitions |
| `guider-equipment` | Camera, mount, and rotator interfaces |
| `guider-alpaca` | Alpaca implementation |
| `guider-session` | Equipment orchestration and timing |
| `guider-protocol` | PHD2 compatibility and native API |
| `guider-recording` | Session recording and playback |
| `guider-simulator` | Synthetic equipment and telescope dynamics |
| `guider-daemon` | Process lifecycle and service integration |

Enforce dependency direction through Cargo. The mathematical and guiding crates should have no dependency on the daemon, protocol, equipment implementations, or presentation layer.

## 5. The guiding engine

Model the engine as an explicit state machine that consumes inputs and produces decisions. The following Rust sketches illustrate the proposed interfaces.

```rust
pub struct GuidingEngine {
    state: GuidingState,
    calibration: Calibration,
    tracker: StarTracker,
    ra: GuideAlgorithm,
    dec: GuideAlgorithm,
    settings: GuideSettings,
}

impl GuidingEngine {
    pub fn step(&mut self, input: Input) -> Output {
        // Evaluate input and advance guiding state.
        todo!()
    }
}
```

Inputs represent things that have happened.

```rust
pub enum Input {
    FrameReceived(Frame),
    ExposureFailed(CameraError),
    PulseCompleted(PulseResult),
    MountPositionChanged(MountPosition),
    Command(Command),
    TimerElapsed(TimerId),
}
```

Outputs describe what should happen next.

```rust
pub struct Output {
    pub effects: Vec<Effect>,
    pub events: Vec<Event>,
}

pub enum Effect {
    StartExposure(ExposureRequest),
    PulseGuide(GuidePulse),
    ScheduleTimer(TimerRequest),
    AbortExposure,
}
```

The session controller executes those effects and feeds results back into the engine. This separation allows the same guiding implementation to run in four environments without modification.

| Environment | Effect execution |
|---|---|
| Real telescope | Alpaca equipment |
| Integration testing | Simulated equipment |
| Recorded session | Recorded responses |
| Shadow guiding | Capture decisions without actuating equipment |

### Guiding state

Use Rust’s type system to make invalid state combinations difficult to represent.

```rust
pub enum GuidingState {
    Idle,
    Looping(LoopingState),
    SelectingStars(SelectionState),
    Calibrating(CalibrationRun),
    Guiding(TrackingState),
    Dithering(DitherState),
    Settling(SettleState),
    Recovering(RecoveryState),
    Stopping(StopState),
    Faulted(GuidingFault),
}
```

This is an illustrative starting point. Derive the actual state model from existing behavior, including independent concerns such as capture, pause, and settling that may overlap.

Introduce explicit domain types to distinguish coordinate systems, units, and direction conventions.

```rust
pub struct Pixels(pub f64);
pub struct Arcseconds(pub f64);
pub struct Milliseconds(pub u32);
pub struct Degrees(pub f64);

pub struct CameraOffset {
    pub x: Pixels,
    pub y: Pixels,
}

pub struct MountOffset {
    pub ra: Pixels,
    pub dec: Pixels,
}
```

## 6. The Shopify-style verification system

The [Shopify approach](#1-what-to-borrow-from-shopify) turned failing specifications into a work queue. Agents claimed work, implemented missing behavior, ran specifications locally, and submitted changes for independent review and regression testing. A separate discovery process converted production differences into new specifications.

For OpenAstro, use one factory with five coordinated workflows. Add independent scientific verification because matching a biased measurement can still produce poor tracking.

```mermaid
flowchart TD
    A[Extract existing C++ behavior] --> D[Reviewed specifications]
    B[Independent physical models] --> D
    C[Replay and shadow observations] --> D
    D --> Q[Queue of failing specifications]
    Q --> I[Implement in Rust]
    I --> T[Run C++ and Rust on shared inputs]
    T --> V[Compare against approved expectations]
    D --> V
    V --> R[Independent review and regression CI]
    R -->|Revise| Q
    R -->|Accept| G[Candidate build]
    G --> C
```

### How a finding becomes work

For the current agent procedure, follow the [local software factory workflow](software-factory.md). The steps below describe the planned system as it grows to support concurrent work and CI.

1. **Discover behavior.** Import existing tests and group the audit reports by root cause. Preserve all source reports and assign each case to the guider, equipment adapter, ARA, or configuration owner.
2. **Establish expected results.** Record a stable ID, classification, reference revision, inputs, seed, timing, units, expected outputs, tolerances, evidence, and known limits. Validate the expected result independently of the implementation being changed.
3. **Implement.** Claim a failing specification and list the paths likely to change. Use expiring claims to avoid duplicate work. Reproduce locally, implement the smallest complete behavior, and submit the change with its test results.
4. **Review independently.** Have a separate reviewer challenge the model, fixture, and tolerances. Run all previously passing specifications in CI. Changes to expected results require separate justification and approval. A candidate cannot pass by silently relaxing its own test.
5. **Discover real-world differences.** Reduce replay and shadow discrepancies to the smallest reproducible case. Record the first divergent observation or effect and return it to triage. Shadow runners must have no access to physical actuators.

### Which result should pass?

| Classification | Acceptance rule |
|---|---|
| Preserve | Match the pinned C++ result within the documented numerical or timing tolerance. |
| Correct | Demonstrate the legacy failure and pass an independently justified expectation. Retain both results in the report. |
| Investigate | Record the discrepancy and missing evidence. Keep the case unresolved until reviewed. |
| Replace | Agree on a new capability contract and migration impact before implementation. Test against that contract. |

Track passing, failing, and unresolved cases separately by classification. A known failure stays visible until resolved. Block release of affected capabilities when an unresolved issue could stall guiding or issue incorrect mount commands.

### Two pilot specifications

- **Preserve — Hysteresis.** Feed the same ordered inputs, settings, and resets to C++ and Rust. Compare each output and the state used by the next step. Include values immediately below, at, and above the minimum move.
- **Correct — Guiding Assistant progress.** Sample once per second from 0 through 300 seconds with displacement `sin(t)` pixels. Run a control with all samples and a second case omitting seconds 61 through 120. The local C++ control returned, while the second case exceeded a one-second watchdog. The sliding window can restart at the same index. Require each iteration to advance or terminate. Run the historical case in a bounded subprocess and check the returned recommendation separately from termination.

The following six levels apply these rules from individual calculations through full sessions.

### Level 1 — Algorithm parity

Start with the simplest mathematical components and expand coverage to Hysteresis, ResistSwitch, Lowpass, Lowpass2, Identity, ZFilter, and Predictive PEC.

An illustrative shared fixture for Hysteresis follows.

```json
{
  "name": "hysteresis-min-move-boundary",
  "algorithm": "hysteresis",
  "settings": {
    "aggression": 0.7,
    "hysteresis": 0.1,
    "min_move": 0.2
  },
  "steps": [
    { "input": 1.0, "expected": 0.63 },
    { "input": 0.1, "expected": 0.0 },
    { "input": 0.2, "expected": 0.126 },
    { "reset": true },
    { "input": -1.0, "expected": -0.63 }
  ]
}
```

For this Preserve case, record full-precision expected values from the pinned C++ implementation. The numbers above illustrate the behavior. For simple mathematical kernels, initially target bit-for-bit parity where arithmetic and platform behavior permit it.

### Level 2 — Image processing parity

Feed identical raw images into both implementations. Compare background and noise estimates, star detection, centroid coordinates, star mass, signal-to-noise ratio, half-flux diameter, saturation detection, rejection reasons, multi-star selection and weighting, dark subtraction, and defect-map correction.

Build a representative image corpus covering poor seeing, hot pixels, clouds, saturated stars, elongated stars, crowded fields, and edge-of-frame stars.

### Level 3 — Calibration parity

Run both implementations against identical simulated mounts using the existing calibration parity infrastructure. Compare calibration direction, pulse duration and sequence, RA and Dec rates, axis angles, orthogonality, backlash clearing, calibration completion, failure conditions, calibration reuse, and adjustment.

Every divergence should produce a standalone reproducible scenario.

### Level 4 — Recorded session replay

Introduce a first-class session recording format.

```text
session/
├── manifest.json
├── profile.json
├── calibration.json
├── equipment.json
├── timeline.jsonl
├── frames/
│   ├── 000001.fits
│   ├── 000002.fits
│   └── ...
├── reference/
│   ├── measurements.jsonl
│   ├── corrections.jsonl
│   └── events.jsonl
└── diagnostics/
```

A conventional PHD2 guide log is useful, but it lacks the data needed to reproduce the entire image-processing and guiding pipeline. Capture the following inputs and observations.

- Raw camera frames and exposure metadata
- Equipment state
- Commands and their ordering
- Configuration changes
- Monotonic timestamps
- Calibration state
- Intermediate measurements
- Requested and completed mount pulses
- Random seeds where applicable

This would let developers replay an entire night of guiding and investigate the first point at which the two implementations diverge.

### Level 5 — Closed-loop simulation

Recorded replay establishes whether both engines make the same decisions given identical observations. Closed-loop simulation establishes whether their decisions produce equivalent guiding performance.

Model periodic error, polar alignment error, atmospheric seeing, declination backlash, mechanical stiction, mount response latency, camera noise, exposure duration, star loss, wind disturbances, dithering, and equipment failures.

Give each implementation its own independently evolving simulation with identical initial conditions and disturbances. Then compare outcomes.

| Metric | Purpose |
|---|---|
| RA RMS | Tracking performance |
| Dec RMS | Tracking performance |
| Total RMS | Overall guiding quality |
| Peak excursion | Worst-case behavior |
| Settling time | Dither recovery |
| Pulse frequency | Overcorrection |
| Direction reversals | Oscillation and backlash |
| Star-loss recovery | Resilience |
| Calibration success | Reliability |
| Frame-to-command latency | Runtime performance |

Keep open-loop replay and closed-loop simulation as permanent parts of the project.

### Level 6 — Shadow guiding

```mermaid
flowchart TD
    CAM[Guide Camera] --> FAN[Frame Distribution]
    FAN --> CPP[Production C++ Guider]
    FAN --> RS[Shadow Rust Guider]
    CPP --> MOUNT[Physical Mount]
    CPP --> CMP[Decision Comparator]
    RS --> CMP
    CMP --> REPORT[Divergence Report]
```

The existing C++ guider continues controlling the telescope. The Rust implementation observes the same frames, equipment information, configuration, and command timeline. It calculates corrections but has no ability to send them to the physical mount.

This could run during actual imaging sessions. Shadow guiding establishes decision parity under real conditions. Subsequent frames reflect the C++ engine’s corrections, which is why independent closed-loop simulation remains essential.

## 7. API strategy

Preserve PHD2’s JSON-RPC event-server compatibility, particularly for ARA. Internally, establish a strongly typed command and event model.

```text
                   Native Rust API
                          │
                  Command / Event Model
                          │
              ┌───────────┴───────────┐
              │                       │
        PHD2 JSON-RPC            Native API
           Adapter                Adapter
              │                       │
         ARA / NINA              Future clients
```

The PHD2 protocol becomes an adapter. This allows the engine to evolve independently while existing clients continue working.

Preserve existing method names and parameters, event names and payloads, error behavior, asynchronous operation semantics, observable event ordering, OpenAstro-specific extensions, and existing image retrieval endpoints.

**Telemetry delivery must never block guiding.** A slow graph, image viewer, or disconnected network client must have no influence on correction timing.

## 8. Technology choices

| Concern | Initial preference |
|---|---|
| Language | Stable Rust |
| Project organization | Cargo workspace |
| Async equipment and networking | Tokio |
| Guiding calculations | Synchronous Rust |
| Serialization | Serde |
| HTTP | Axum / Reqwest |
| Linear algebra | nalgebra |
| Mathematical testing | proptest |
| Benchmarking | Criterion |
| Diagnostics | tracing |
| FITS | Evaluate `fitsio` and pure Rust alternatives |
| Configuration | Versioned Serde schemas |
| Service management | systemd |
| Primary deployment | Linux ARM64 and x86-64 |

Retain `f64` throughout the guiding calculations during the parity phase. Defer SIMD optimization, GPU acceleration, algorithm modernization, and changes to numerical methods until the applicable parity and independent correctness checks pass.

## 9. Implementation sequence

See the [project status checklist](../STATUS.md) for progress and release targets.

| Phase | Deliverable | Exit criterion |
|---|---|---|
| 0 | Scientific baseline and software factory | Pin a reproducible C++ build, map all 46 reports to owners and classifications, and approve both pilot specifications |
| 1 | Differential verification infrastructure | Run both pilot cases locally and in CI, including a deliberate mismatch to verify failure reporting |
| 2 | Guide algorithms | Existing algorithm scenarios pass |
| 3 | Image processing | Reference image corpus passes |
| 4 | Star detection and tracking | Preserved cases match and independent field-motion tests pass |
| 5 | Calibration | Legacy cases and independent drift, rotation, and axis tests meet their approved expectations |
| 6 | Guiding state machine | Every decision difference in recorded sessions is explained and approved |
| 7 | Equipment and Alpaca | Stateful fake equipment passes recovery and failure tests |
| 8 | Daemon and API | ARA integration and client disconnect tests pass |
| 9 | Closed-loop simulation | Meet approved field-motion, recovery, and latency targets |
| 10 | Shadow deployment | Explained or eliminated real-world divergences |
| 11 | Controlled hardware operation | Successful supervised imaging sessions |
| 12 | Production adoption | Operational confidence and rollback readiness |

Each phase follows the [coverage and acceptance policy](coverage.md). Phase 1 establishes the measurement tools and regression gates. Later phases expand the measured behavior as algorithms, devices and API operations land.

## 10. What to avoid in the initial rewrite

- Designing a new guiding algorithm
- Replacing Predictive PEC with a different model
- Changing calibration mathematics
- Building a new GUI
- Adding equipment protocols simply because upstream PHD2 supports them
- Assuming Rust automatically improves guiding accuracy
- Treating successful compilation or unit tests as proof of behavioral equivalence
- Porting the existing C++ class hierarchy directly into Rust

Distinguish intentional behavioral changes from implementation differences and record them explicitly. A discovered PHD2 bug should become a documented compatibility decision with a regression test.

## 11. Why Rust is particularly interesting here

The original PHD2 engine is already C++. Shopify’s performance gains from moving Ruby workloads to Rust are unlikely to translate directly.

The more compelling benefits for OpenAstro are explicit ownership of camera frames, strongly typed coordinate systems and units, safer equipment concurrency, explicit state transitions, predictable resource consumption, removal of the remaining wxWidgets dependency, easier deterministic testing, and headless deployment on small ARM computers.

The greatest opportunity may be making the guiding engine a reusable library. The same implementation could support live guiding, offline analysis, simulation, calibration diagnostics, and experimentation with new algorithms. This also creates an opportunity to integrate with `openastro-guide-insight`.

## 12. Where to start

**Start with two tests of the factory itself.** Reproduce Hysteresis behavior and demonstrate that the same harness can accept an intentional correction to the Guiding Assistant hang. Establish both C++ baselines before implementing their Rust counterparts.

```text
openastro-guider-rs/
├── crates/
│   ├── guider-algorithms/src/hysteresis.rs
│   └── guider-core/src/guiding_assistant.rs
└── verification/
    ├── reference/
    │   ├── algorithm_runner.cpp
    │   └── assistant_runner.cpp
    ├── fixtures/
    │   ├── hysteresis/
    │   └── assistant-gap/
    ├── differential/
    └── reports/
```

That exercise would establish the reference build, fixture format, numerical comparison rules, regression workflow, and CI architecture before committing to the larger rewrite. Extend the same mechanism to ResistSwitch, calibration, image processing, and eventually entire sessions.

## Recommendation

Use `openastro-guider` at a pinned revision to capture existing behavior. Use upstream PHD2 for domain context and independent physical models to evaluate disputed results. Let the reviewed specifications drive implementation and release decisions.

The most valuable deliverable may ultimately be the verification platform itself. Once the team can reliably establish how a guiding implementation behaves across thousands of simulated and recorded sessions, it can evaluate changes to the science and algorithms against measured guiding performance.
