# Guider vocabulary

- **PHD2** is upstream. **OpenAstro Guider** is the headless C++ fork used as a pinned historical reference. **Guider RS** is this independent Rust project.
- **ARA** is a remote client. It talks to the daemon using the PHD2-compatible protocol. **AlpacaBridge** is an equipment server. The daemon talks to it or another ASCOM Alpaca server over the network.
- **RA and Dec** mean right ascension and declination. Camera x/y pixels, projected mount-axis pixels, sky angles, and commanded pulse milliseconds have different units and frames.
- **Hysteresis** blends the current offset with the previous correction. **Minimum move** is the input threshold in pixels.
- **Guiding Assistant** estimates settings from measured motion. **ROI** means a camera region of interest. A hardware ROI can persist between exposures.
- **Replay** supplies recorded inputs. **Closed-loop simulation** lets decisions change future inputs. **Shadow guiding** observes a real session without permission to actuate anything.
- **Historical observation** records C++ behavior, including defects. **Acceptance expectation** describes what Rust should do. An independent reviewer checks the rationale and evidence.

## Session vocabulary

- A **step** processes one input and returns ordered **events** describing what happened, at most one **request** for equipment work and an optional cancellation ID.
- The **worker** executes a request and returns a terminal input. The **capture area** selects a full image or tracking crop.
- A **planned correction** contains requested and limited axis durations. A **delivered correction** reports the axes whose completion was observed. A zero move completes immediately. Neither establishes physical displacement.

## Verification vocabulary

- A **pin** identifies a particular source revision or input digest. An **oracle** supplies an independently justified expectation for comparison. A **negative control** deliberately introduces a known difference to check that verification detects it.
- A **pilot** exercises the workflow on a narrow example before broader adoption.
- The [case classes](docs/software-factory.md#decide-what-counts-as-passing) specify the goal. **Preserve** reproduces approved behavior. **Correct** fixes a demonstrated defect. **Investigate** leaves an unresolved expectation open. **Replace** implements an agreed change in behavior.
