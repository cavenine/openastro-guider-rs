# Phase 6 independent review

**Pass for the reviewed decisions · 2026-12-31.** The [session review](session-review.md), SESSION-003 replay below and [independent RC51 assessment](rc51-review.md) support the [Phase 6 exit](../docs/design.md#9-implementation-sequence) for this corpus. There were no unexplained differences between the compared engines. I accept the five rounding cases and the single prior-policy axis in RC51 as documented. Both engines also distinguish seven missing pulse observations from duration matches. Their delivery remains unknown. RC51 lacks the raw frames for a full historical session replay.

## SESSION-003

I checked the [timeline](fixtures/session/timeline.csv) against the [frame oracle](fixtures/session/oracle.md), [pulse calculations](session-pulses.md) and [controller sequences](session-spec.md) at fork `c6a483dcfeceb6f2a3ebb637c4a261530a821b4e`. Rust base `c9bcb47`, SHA-256 prefixes [recorder](../crates/guider-recording/src/lib.rs) `2f035b16c33c8db5`, [test](../crates/guider-recording/tests/timeline.rs) `4e86785f75bd72a4`, timeline `bdab45d2faaea8c7`.

The test uses the reference configuration with 400 ms exposures, monotonic input times from the CSV and no randomness. Frames 1–6 select the oracle pixels by row. Frame 7 places 2500 counts at (17,16) px on black. Compare the 51 events and requests across 27 inputs exactly, including nine pulses, operation identifiers and two silent inputs. Integer pulse demands here are far from rounding boundaries. The CSV checks plans and event order. Two fresh replays also check the entire Rust output, including the correction vector that the CSV omits. This second check establishes repeatability.

- The first four moves require West 100 then South 120, East 200 then North 120, West 300 then North 250, and East 300 then South 250 ms. Each Dec request waits for RA success. The first settle runs from the 2000 ms sample to 4000 ms, with two frames and no drops.
- A blank at 9000 ms loses the star. Recovery at lock requires no pulse. The +1 px RA dither puts frame 7 at lock. The failed capture at 12100 ms counts as a drop and preserves the run from 11100 ms. Success at 13100 ms coincides with the 3000 ms timeout, with three frames and one drop.
- Full pause consumes the frame at 14100 ms silently. After resume the (16.4,16.6) px target differs from the shifted lock by (−0.6,+0.6) px. Dividing by (0.004,0.005) px/ms gives East 150 and South 120 ms. Stop cancels operation 21 before Dec dispatch. Its terminal result finishes the step before guiding stops. Its duplicate produces nothing.

## Reproduction

Run from the Rust root with the pinned fork mirror available.

```bash
GUIDER_CPP="$PWD/target/fork.git" python3 verification/fixtures/session/check.py
cargo test --locked -p guider-core --test guidance
cargo test --locked -p guider-session --test session
cargo test --locked -p guider-recording --test timeline
python3 scripts/check_negative.py
python3 scripts/check.py
```

The oracle reproduced five centroids and one lost frame. All 4 guidance, 18 session and 2 timeline tests passed. All nine fixture mutations failed and recovered as intended. At 2000 ms the altered expectation was W101@3 and the actual request was W100@3. The replay tests also detected missing, changed and extra outputs. In separate temporary copies of the captured tape I changed the initial exposure to 399 ms, replaced the 2300 ms reply with Unknown and added Rejected at 14100 ms. The first differences were respectively Capture(1,400) versus Capture(1,399), South 120 versus StepDone(Unknown), and Rejected versus silence.

Workspace checks passed with the known historical GA-001 timeout. Local coverage reports showed 35/35 lines and 2/2 instrumented branch outcomes in the recorder. The replay uses in-memory records and injected completions. Portable session storage, real camera timing, physical pulse delivery, predictive PEC integration and closed-loop performance remain outside this approval.
