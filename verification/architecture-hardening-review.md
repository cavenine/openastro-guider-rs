# Architecture hardening: code quality re-review

January 1, 2027 · Review of the uncommitted working tree against base revision `f0954ce`. This is a maintainability review, not a correctness audit. It is a handoff document: an agent can work from it without the conversation that produced it.

## How to use this document

- Each finding names the files, says what is wrong, gives the intended structure and states what "done" looks like.
- Line numbers refer to the working tree on the review date. They drift as soon as anything is edited; locate code by the names given, not the numbers.
- Findings 1 to 5 are ranked. Finding 1 is the only one that blocks approval. Do them in the order in "Suggested order".
- The section "Reported by delegated reviewers, not independently confirmed" is lower confidence. Confirm each item against the source before acting on it.

## Constraints that apply to any follow-up work

These come from `AGENTS.md` and [architecture-hardening.md](architecture-hardening.md). Read both before editing.

- The owner requires an external review before any commit. Do not stage, commit, push or open a PR. Leave all work in the working tree.
- Preserve current supported behavior. Every change here is a restructuring; no guiding, protocol or calibration behavior should change unless a finding says so explicitly.
- Run `python3 scripts/check.py` from the project root before and after. Inspect any failure before attributing it.
- No live hardware, no network beyond what `--fetch` explicitly allows, sibling checkouts stay read-only.
- A plain `git diff` omits untracked files. Use `git status --short --untracked-files=all` to see the whole change set. This document is itself an untracked file.

## What was checked

- All production sources under `crates/*/src` were read in the working tree and compared with `f0954ce`.
- Two clean-context reviewers read the Rust tests and the Python verification tooling. Their main claims were spot-checked against the source; which ones is stated per finding.
- `python3 scripts/check.py` passed on the working tree (exit 0).
- Not run: `scripts/check.py --oracles`, `scripts/coverage.py`, mutation and fuzz jobs, anything against hardware.

## Verdict

Close, but not at the approval bar. The three blockers from the first review are resolved, and resolved by simplifying the model rather than relocating the complexity. One structural item remains (finding 1). The others are follow-ups.

No file exceeds 1,000 lines. The largest are `crates/guider-session/tests/session.rs` (748) and `crates/guider-calibration/src/run.rs` (549).

## Status of the first review's findings

| # | First-review finding | Status |
|---|---|---|
| 1 | `Session` encoded its state in eight booleans and six options | Fixed. `Mode` enum (idle, single, acquiring, calibrating, guiding, stopping), 11 fields, no function over about 50 lines. Residual in finding 5. |
| 2 | `Output` mixed equipment requests with telemetry events | Fixed. `Step { events, request, cancel }`. `Worker::execute` returns `Result<_, StaleRequest>`. Residual in finding 1. |
| 3 | Shared domain types had no home | Fixed. `guider-types` owns `Vec2`, `Direction`, `Reply`, `Rotation`. `guider-equipment` no longer depends on `guider-calibration`. Residual under Minor. |
| 4 | Three overlapping JSON-RPC dispatchers | Fixed. One envelope, one notification policy and one method table in `crates/guider-protocol/src/rpc.rs`. |
| 5 | Calibration `Run` kept per-phase data flat | Fixed. Phases own their data; the five `unwrap`s are gone. Residual in finding 4. |
| 6 | Fixture assumptions in production paths | Fixed for HTTP image geometry and ASCOM error codes. Residual under Minor. |
| 7 | Test harness duplication, 861-line device test, Debug-string assertion, self-mirroring oracle | Mostly fixed. Residual in finding 2. |
| 8 | Unexercised oracle scripts, local check differed from CI, two pin sources, nine compile lines | Fixed as stated. Residual in finding 3. |

## Findings

### 1. The daemon re-derives what the session delivered (blocks approval)

**Where**

- `crates/guider-daemon/src/bridge.rs`: `PendingCorrection` and its `observed` method (about lines 122-135), the `correction` field on `Driver`, and the event loop plus direction sniff in `Driver::complete` (about lines 282-302).
- `crates/guider-session/src/lib.rs`: `Session::pause` zeroes the deferred Dec duration in `Pending::Guide` (about lines 281-283). `Session::move_done` emits `StepDone(reply)` without dispatching Dec when the mode is no longer guiding (about line 358).

**What is wrong**

- The session emits `Event::Correction(delta, plan)` when it plans a correction and `Event::StepDone(reply)` when the pulses finish. RA always runs first; Dec is deferred in `Pending::Guide(dec)`.
- If Stop or a pause arrives during the RA pulse, the session drops the Dec pulse and does not say so. The plan it already emitted still shows a Dec duration.
- The driver compensates. It withholds the `Correction` event, inspects its own next request for a North or South pulse to set `dec_dispatched`, and on `StepDone(Observed)` rewrites the plan to zero Dec if Dec was never dispatched.
- This is a bug found by an independent review (a Dec pulse reported that was never sent) and fixed one layer above where the knowledge lives. The session knows exactly which axes it dispatched.
- As a result `Event::Correction` has two meanings: "planned" when replay (`crates/guider-daemon/src/replay.rs`) and shadow (`crates/guider-shadow/src/main.rs`) consume it, and "delivered" after the driver rewrites it.

**Intended structure**

- The session keeps the plan with the pending move (for example `Pending::Guide { delta, plan, .. }`) and reports the delivered plan itself when the correction completes. Whether that is a richer `StepDone` or a separate delivered-correction event is a design choice; the requirement is that no consumer has to reconstruct it.
- Keep a plan-time event if replay, the guide log (`crates/guider-protocol/src/log.rs`) and shadow still need the requested values at plan time. Shadow compares `plan.requested`.
- The scenarios in `crates/guider-daemon/tests/driver.rs` (Stop before and after Dec dispatch, both signs, omitted Dec duration and limit flag) move to `crates/guider-session/tests/session.rs`, since they then test session behavior.

**Done when**

- `PendingCorrection`, `Driver::correction` and the North/South sniff in `Driver::complete` are deleted.
- `Driver::complete` publishes session events without rewriting any of them.
- The GuideStep telemetry for the Stop-during-RA and pause-during-RA cases is unchanged, shown by the moved tests.

**Smaller instance of the same shape**

- `Rig::execute` (`bridge.rs` about lines 71-94) replaces the worker's result after the fact: on any failed capture it re-checks the sensor size, disconnects both devices and rewrites the input to a fatal fault.
- Direction: enforce the expected geometry where the reconnect happens (the camera's `connect`), so the worker's own reconnect fails with `Error::Geometry` and the worker reports the fatal fault. The driver still has to disconnect the mount when recovery fails. Confirm the existing reconnect tests in `crates/guider-daemon/tests/bridge.rs` still pass; this one is lower confidence than the main item.

### 2. Test layering

All three items below were spot-checked against the source.

**2a. `Driver` is public only for tests, and its tests are split**

- `pub struct Driver` and `new`, `step`, `take_request`, `complete` in `crates/guider-daemon/src/bridge.rs` have one external user: `crates/guider-daemon/tests/driver.rs`. `bridge::start` does not expose `Driver`.
- The in-source test module at the bottom of `bridge.rs` repeats the `driver()` constructor and the hand-built star frame, and drives `wait` → `step` → `publish` by hand instead of calling `complete`.
- Intended: one test module for `Driver` with one `driver()` and one star-frame helper, `Driver` private, shutdown tests going through `complete`. Finding 1 removes most of `driver.rs` anyway.

**2b. Worker policy is tested twice**

- `guider_session::equipment::Worker` (stale IDs, three-error budget, reconnect pending → verified) is covered with in-memory fakes in `crates/guider-session/tests/worker.rs`.
- `crates/guider-alpaca/tests/device/worker.rs` re-tests the same policy over HTTP (`reconnect_requires_pixels`, `retry_budget_restarts_after_first_verified_frame`, about lines 117-263).
- Intended: keep only transport concerns in the Alpaca file (ASCOM error code to fault mapping, crop properties sent to the device, call logs after cancellation). Move the policy cases to the session file.
- Same file: the six-argument `run(...)` helper is called about 25 times and the bring-up sequence is pasted in five tests. One bench struct holding session, worker, clock, camera, mount and the last step replaces both.

**2c. The daemon harness has gaps**

- `crates/guider-daemon/tests/harness/mod.rs` kills the child on drop, but `launch`, `decision`, `finish` and `shutdown` block without a deadline.
- Three expected-failure launches bypass the harness with a bare `.output()` or `.status()`: `tests/startup.rs` about line 21, `tests/bridge.rs` about lines 97-105, `tests/replay.rs` about line 145. If a regression lets the daemon start, those calls hang forever.
- Intended: a `harness::fails(cmd)` helper and a bounded wait. `crates/guider-core/tests/assistant.rs` (about lines 66-82) already has a bounded-kill loop to copy.

### 3. Verification tooling

Spot-checked: the `check.py` structure, the `oracle.py` resolver, the `sys.path` inserts and `compare.py`.

- **`scripts/check.py` is half table, half branches.** Routine steps are inline yields in `commands()` and are restated as prose for `--list`. Prerequisites key on names: `"package"` and `{"http", "insight"}` (about lines 57-62). The `needs` field is display text only. Intended: a routine tuple plus `Oracle(cmd, needs, setup=(), manual=False)`, so `commands()` and `--list` both read the same data.
- **Three places resolve the reference checkout.** `scripts/oracle.py` `pinned()` (about lines 46-49, with an `if key == "historical"` special case that bypasses the manifest's `env` field), `verification/fixtures/shadow/daemon/build.py` about line 19, and `crates/guider-core/tests/rc51.rs` about line 16. Intended: one `oracle.checkout(key)` with the environment names in `verification/reference/source.json`. `pinned()` currently does four jobs and would split naturally.
- **One ignored-test wrapper can pass vacuously.** `verification/fixtures/shadow/daemon/compare.py` (about lines 20-38) runs `cargo test ... fresh_daemon -- --ignored --exact` with only `check=True`. A renamed test matches nothing and exits 0. Other wrappers assert "1 passed". Intended: one helper that runs an ignored test and asserts exactly one pass.
- **Import plumbing.** Six `sys.path.insert` calls under `verification/fixtures`. `shadow/capture.py` and `simulation/check.py` insert the `session` fixture directory and import its `check` module, so a bare `check` means different files depending on path order. Intended: move the shared session reference helpers into `scripts/`, and have `check.py` set `PYTHONPATH` for its children.
- **Scripts with no caller.** Reported by the tooling reviewer: `verification/fixtures/shadow/daemon/test_ack.py` (a unit test nothing runs), `shadow/daemon/{build,trial,compare}.py`, `verification/fixtures/bridge/{run,alpha}.py`, `scripts/fork_review.py`, `scripts/image_samples.py`, `verification/fixtures/ara/run.sh`. Register them (as manual where appropriate) or document why they are outside the runner.

### 4. Calibration `Run` restores its phase by hand

**Where:** `crates/guider-calibration/src/run.rs`.

- `advance` takes the phase out of `self.phase`, and every handler must write `self.phase = Some(...)` before returning a pulse or a wait. There are 12 such sites. The invariant is stated only in a comment ("Only a pulse or a wait installs another active phase").
- A handler that returns `Pulse` without installing a phase leaves the run stopped on the next frame, and nothing in the types prevents it.
- Intended: handlers return the next phase together with the action (for example an outcome enum with "continue with this phase and this pulse or wait" and "finished with this action"). `advance` becomes the only writer of `self.phase` and `self.pending`.
- Separate, lower priority: `dec_enabled` is passed on every `advance` call, yet the session rejects recalibration with Dec off and cannot change mode mid-run. `Phase::Publish`, `Action::RaOnly`, `Failure::ModeChanged`, `Run::clear`, `Phase::Cleared` and `Failure::Cleared` are reachable only from tests. The hardening record accepts this pending a separate RA-only design. If that stands, move `dec_enabled` into `Settings` so `ModeChanged` can go.

**Done when:** no handler assigns `self.phase`, and the calibration tests pass unchanged.

### 5. Session modes are explicit but still probed

**Where:** `crates/guider-session/src/lib.rs` and `crates/guider-session/src/guiding.rs`.

- `Mode` exists, but shared functions test it repeatedly: `measure` (about lines 397-447) probes the mode four times, and the file mentions `Mode::` 33 times.
- `Guiding::command` takes six parameters because `lock` and `average` live on `Session` while the guiding state lives in `Guiding`.
- `Session::stop` has an arm `Mode::Acquiring | Mode::Calibrating(_)` that immediately re-tests for `Calibrating`; split the arm.
- This is not a blocker. The functions are short and readable. The next step, when multi-star tracking or RA-only calibration is wired in, is one frame handler per mode rather than more probes in `measure`.

## Minor

- **Re-export chain.** Shared types reach consumers as `guider_types` → `guider_calibration` → `guider_core::guidance` → `guider_session`. `guider-session` gets `Direction` and `Reply` from `guider_calibration::run` and has no direct dependency on `guider-types`. Depend on `guider-types` directly where the types are used.
- **Sticky cancel flag.** `Driver` sets one shared `AtomicBool` on cancel and clears it by hand in three places (`bridge.rs` about lines 184, 198, 359). `Step.cancel` carries an ID that is only tested with `is_some()`. A per-request cancel token needs no resets.
- **RPC entry points.** `Snapshot::respond`, `Snapshot::dispatch(line, Option<&mut Setup>)` and `Snapshot::bridge_call` all construct the private `rpc::Target`. `Control` in `crates/guider-daemon/src/main.rs` mirrors `Target` and round-trips through the `Option`.
- **Reference frame size.** 33×33 is a bare literal in `guider-daemon` (`bridge.rs`, `replay.rs`), `guider-shadow` and `guider-simulator`. `Config::reference()` defines the seed but not the size.
- **Session tests.** `crates/guider-session/tests/session.rs` is 748 lines with 56 `..Step::default()` literals, and `guiding()` takes no config, so bring-up is re-typed in several tests. Add `guiding_with(cfg)` and small `Step` constructors, then split by concept.
- **`select!` bodies** in `crates/guider-daemon/src/main.rs` are unformatted because rustfmt skips macro bodies. Move the arm bodies into functions.

## Reported by delegated reviewers, not independently confirmed

Confirm each against the source before acting.

- `crates/guider-alpaca/tests/support/mod.rs` (about lines 46-47, 82-83, 88, 183): the fake asserts inside its server thread while holding a mutex, and `Drop` unwraps the join. A fake-side failure could poison the lock and panic during unwind. Not run; inferred from the code.
- Debug strings as oracles: `crates/guider-algorithms/tests/resist_switch.rs:42`, `crates/guider-stars/tests/stars.rs:40`, `crates/guider-stars/tests/desi.rs:35` compare `format!("{:?}", status)` with fixture text. Pre-existing.
- `crates/guider-image/tests/corpus.rs:189-199` recomputes a set from values already asserted equal to the fixture and exercises no production code.
- `crates/guider-daemon/tests/replay.rs:7-62` (`replay(client: bool)` with a per-index `match`) and `tests/http.rs:34-86` (`data_port`) each mix several unrelated concerns in one test. `http.rs:36` re-derives `port + 3680`, a literal also in `src/main.rs`.
- Kitchen-sink tests carrying state between assertions: `crates/guider-alpaca/tests/device/rotator.rs:6-72`, `device/camera.rs:36-109`, `crates/guider-core/tests/rc51.rs` (ignored, mostly pre-existing).
- `scripts/phase2_reference.py:46` passes `compiler="clang++"` with no justification in code, and `CXX` silently overrides it. `scripts/baseline.py:93` re-derives the compiler for its report.
- C helper builds are not centralized: `verification/fixtures/http/check.py:114`, `shadow/check.py:77`, `shadow/daemon/trial.py:37,63`, `package/check.py:103`. `isolate.c` is built with two different flag sets.
- `scripts/image_samples.py:29-44` has its own download and hash check that bypasses the `GUIDER_FETCH` consent gate.
- `scripts/check_negative.py` defines half its mutators at module level and half inside `__main__`.
- `scripts/test_verification.py`: `test_compiler_flags` mocks `run` and restates the implementation; the digest-mismatch, download-fallthrough and missing-checkout paths in `oracle.py` are untested, as is `main()` propagating a failing step.

## Checked and found clean

- `guider-types`, `guider-equipment`, `guider-alpaca` error classification, `AxisController` and the boxed `Controllers`, `guider-recording`, `guider-stars::field` after the `Point` removal.
- HTTP image store carries the real frame geometry; FITS and JPEG are sized from the frame.
- Replay stdout is JSON per frame, not Rust debug text.
- All C++ reference compiles go through `oracle.compile_cpp` with uniform pinned flags appended last.
- No fork, PHD2 or Insight revision literal remains in scripts, fixture scripts or crates; all read `verification/reference/source.json`.
- CI runs `check.py --fetch`; the step list matches the local default.
- Module declarations are at the top of each file; glob `use super::*` imports in production modules are gone.

## Suggested order

1. Finding 1. It changes the `Event` contract, and the driver tests in 2a should move with it.
2. Finding 2 (2a falls out of 1; then 2c, then 2b).
3. Finding 3, starting with the vacuous `compare.py` wrapper because it can hide a real failure.
4. Finding 4.
5. Finding 5 and the minor items when the next feature touches those files.

After each step run `python3 scripts/check.py`, and report the working tree state and residual risks without committing.
