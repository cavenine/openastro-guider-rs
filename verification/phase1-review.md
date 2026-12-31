# Phase 1 independent implementation review

Codex phase1_review · 2026-12-31 · **Approve both pilot calculations, the corrected test runner and measured local coverage. Phase 1 remains open pending CI.**

I reviewed the isolated Rust implementations against the approved cases and the [pinned C++ source](reference/source.json) at `407a47ba30c7355bc850844abafdf7c4e12e79d1`. The workspace inputs and acceptance values are unchanged.

## HYS-001 · Preserve

I evaluated the [ordered offsets](fixtures/hysteresis/case.json) in Python binary64. Start or reset at zero. For |x| below 0.2 px store zero, otherwise store 0.7 × (0.9 × x + 0.1 × previous). All ten results matched the [reviewed values](fixtures/hysteresis/review.md) exactly. The [Rust controller](../crates/guider-algorithms/src/lib.rs) follows that order. Suppression clears history, both signed thresholds pass at equality, and output 4 checks reset. Exact numeric equality is appropriate for these operations.

`cargo test --locked -p guider-algorithms --test hysteresis` passed 4/4. The [comparator](../crates/guider-algorithms/tests/hysteresis.rs) rejected missing and excess corrections and reported the first of two changes at step 7, expected 0.13482000000000002 px and actual 0.13482 px. Generated histories exercised suppression. This covers valid settings and a single axis. Session reset delivery remains untested.

## GA-001 · Correct

The [window loop](../crates/guider-core/src/assistant.rs) checks increasing timestamps before unsigned subtraction. An interior window spans at least 120 s, so at least its start qualifies for the endpoint minus 60 s search. Every restart advances by at least one index. A final window terminates its segment. With seconds 61–120 removed, the 61 s jump splits the series. The initial 60 s span is too short. The remaining windows cover times 121–241 and 181–300 s, inclusive indices 61–181 and 121–240. Full observations start at 0, 60, 120 and 180 s with 120 s spans.

I reran the [independent calculation](fixtures/assistant-gap/review.md#independent-calculation) with those windows. Sample sigma was smaller than the legacy fit statistic in every window. For unit amplitude the minimum was 0.7071953833057562 px full and 0.7119767418316091 px interrupted. Both rounded recommendations exceed 1.25 arcsec at 3.87 arcsec/px and fall back to Dec 0.20 and RA 0.13 px. At amplitude 0.2132 px, multiplying the estimates by 1.65 gives approximately 0.248777 and 0.250459 px. Rounding up gives seeing-based Dec/RA of 0.25/0.1625 and 0.30/0.195 px. The 1e−12 px absolute tolerance is small compared with the nearest boundary. Windows and flags match exactly.

`cargo test --locked -p guider-core --test assistant` passed 5/5 under the normal environment. The [runner](../crates/guider-core/tests/assistant.rs) separately rejected a wrong Dec, exit 17 and a sleeping child killed after one second. These cases leave other cadences, the legacy fit statistic, physical accuracy and daemon liveness unresolved.

### GA-001 runner regression

**Fixed and rechecked.** Initially, setting `GA_001_CHILD=0` caused the parent test to print row zero and skip comparison. The revised parent always checks four rows. Only the separate worker reads the variable. It is ignored during normal test enumeration and explicitly launched by the parent.

In a temporary copy, change only the fourth Dec expectation from 0.30 to 0.25 px. With `GA_001_CHILD=0 cargo test --locked -p guider-core --test assistant`, `reviewed_signals` failed with expected 0.25 and actual 0.30000000000000004. Restoring the fixture and recompiling passed five tests with one worker ignored. Renaming an older backup into place initially left a stale compiled fixture. Rewrite the contents or touch the restored file to force Cargo to rebuild the embedded JSON.

## Coverage and phase decision

I ran the [coverage commands](../docs/coverage.md) in a temporary copy with fresh build directories and an empty fuzz corpus.

| Check | Local result |
|---|---|
| Stable lines | Hysteresis 19/19, assistant 80/80, daemon 4/4, total 103/103 |
| Nightly branch outcomes | Hysteresis 2/2, assistant 18/18 |
| Hysteresis mutations | 17/17 caught, including removal of reset |
| Assistant fuzz smoke | 10,000 runs with seed 4101, no failure |

In memory I reduced Hysteresis covered counts by one in both the file and workspace summaries. The [gates](../scripts/coverage.py) rejected 102/103 lines and 1/2 Hysteresis branch outcomes. Both rejected empty totals. Only reported executable lines and instrumented branches count. An absent file can escape a percentage gate, so review the measured file list when scope changes. These counts exclude Python, C++, unimplemented crates and application behavior such as equipment recovery.

`python3 scripts/check.py` passed formatting, Clippy, workspace tests and the historical pilots. GCC 15.2.0 reproduced all ten corrections, the 0.2 px control and the one-second gap timeout. I changed historical results in memory and verified that the revised [historical comparator](../scripts/baseline.py) identified the first Hysteresis difference at step 7 and separately named each changed assistant field. `cargo tree --workspace --edges normal --locked` showed no runtime dependencies.

The [workflow](../.github/workflows/verification.yml) invokes the local checks. Its expected-error assertions pass when the comparators reject bad data. The [phase exit](../docs/design.md#9-implementation-sequence) still needs a hosted run, a deliberate failing comparison and successful recovery. No hosted execution or hardware operation was attempted.
