# Guider vocabulary

- **PHD2** is upstream. **OpenAstro Guider** is the headless C++ fork used as a pinned historical reference. **Guider RS** is this independent Rust project.
- **ARA** is a remote client. It talks to the daemon using the PHD2-compatible protocol. **AlpacaBridge** is an equipment server. The daemon talks to it or another ASCOM Alpaca server over the network.
- **RA and Dec** mean right ascension and declination. Camera x/y pixels, projected mount-axis pixels, sky angles, and commanded pulse milliseconds have different units and frames.
- **Hysteresis** blends the current offset with the previous correction. **Minimum move** is the input threshold in pixels.
- **Guiding Assistant** estimates settings from measured motion. **ROI** means a camera region of interest. A hardware ROI can persist between exposures.
- **Replay** supplies recorded inputs. **Closed-loop simulation** lets decisions change future inputs. **Shadow guiding** observes a real session without permission to actuate anything.
- **Historical observation** records C++ behavior, including defects. **Acceptance expectation** describes what Rust should do. An independent reviewer checks the rationale and evidence.
