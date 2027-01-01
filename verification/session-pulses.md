# SESSION-001 · Pulse and interruption review

Codex pulse_spec · 2026-12-31 · [Fork c6a483dc](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src) · Rust ca2b08a through 9a4c7b0

**Approve the bounded identity pulse expectations.** The reference fixture reproduced five centroids and one lost frame. The planning oracle cannot verify dispatch or cancellation. Test the following separately using injected events. Keep Predictive PEC outside this replay pending PEC-005.

## Exact pulse oracle

Identity passes through the mount error. Divide absolute pixels by positive effective px/ms and round half up. West corrects positive RA and South corrects positive Dec. The opposite signs require East and North. For automatic Dec with no backlash, clamp each nonzero request first to its axis maximum, then to 25,000 ms. Equality does not limit. Suppress zero durations. Compare commands, flags and ordering exactly.

For the [fixture](fixtures/session/observed.txt), the lock at (16,16) and orthogonal unmirrored axes leave the camera residual unchanged. Rates 0.004 and 0.005 px/ms give 250 and 200 ms/px. Limits are 300 and 250 ms. All ideal quotients are integral and far from half ties.

| Frame ms | Mount residual px | Raw RA, Dec ms | Allowed if both axes succeed |
|---|---|---|---|
| 1000 | 0, 0 | 0, 0 | None |
| 2000 | +0.4, +0.6 | W100, S120 | W100 then S120 |
| 4000 | −0.8, −0.6 | E200, N120 | E200 then N120 |
| 6000 | +2, −2 | W500, N400 | W300 then N250 |
| 8000 | −1.6, +1.8 | E400, S360 | E300 then S250 |
| 9000 | Missing | None | No measured correction |

Independent exact binary probes below use rates 1/128 and 1/64 px/ms. Each axis prints direction, raw ms, planned ms, limited and ceiling flags. I obtained the following results, including 100.5 → 101, 0.25 → 0 and 0.5 → 1. A zero-duration direction is internal only.

```text
W 128 100 1 0  N 64 64 0 0
E 101 101 0 0  S 96 80 1 0
W 0 0 0 0  S 1 1 0 0
W 25600 25000 1 1  S 25600 25000 1 0
```

## Separate replay probes

Run each branch from the same 2000 ms frame with no outstanding pulse. Times are monotonic ms. A completion identifies the active operation. The synthetic event times below are test inputs, not measured driver latency.

- Dispatch W100 at 2000. Acknowledgment at 2010 leaves Dec pending. Only successful RA completion at 2300 releases S120 once. Duplicate RA completion at 2310 cannot finish Dec. Dec success at 2500 leaves 100 and 120 ms completed. Delayed success alone has no stale-frame cutoff in `SendDecAfter`. With RA rounding to zero, skip directly to the nonzero Dec.
- Substitute RA rejection, timeout or abandonment. Never dispatch that frame's Dec (#294). Preserve the requested duration and outcome. Credit no success on that axis. A transport timeout leaves physical motion unknown. A Dec failure after successful RA retains RA success and fails the combined move (#181). On recovery recalculate from the new frame.
- Stop at 2200 while waiting for RA, or at 2400 while waiting for Dec. Revoke pending work immediately. A late completion after stop or restart cannot issue a pulse or complete a new request. The latter stop retains the earlier RA completion. Cancellation cannot guarantee the mount stopped moving. Repeat with reversed event order at equal timestamps to expose a stale dispatch.
- For enabled guiding, inject nine consecutive ordinary failed moves then a tenth. Only the tenth triggers the failure stop (#213). Count once per completed move. A successful move resets the streak. Disabled-output refusal leaves it unchanged. Separately the fifth consecutive same-direction clamp on one axis first requests a limit alert (#153).
- For #369, a 100 ms pulse acknowledged after 10 ms leaves 100 ms before the first poll, including 10 ms margin. If still busy, elapsed 2100 ms is within the wait and 2101 ms exceeds it. A blocking call taking 300 ms adds no initial sleep and moves that boundary to 2300 ms. A wall clock step changes none of these decisions. The separate request timeout is 15000 ms for this pulse. Keep adapter timing distinct from the injected session completion.

These follow `mount.cpp`, `scope.cpp`, `scope_alpaca.cpp`, `guide_move_plan.cpp`, `myframe_events.cpp` and `pulse_wait.cpp`. Operation identity and restart isolation are proposed session checks. The C++ helper tests do not exercise asynchronous equipment.

## PEC-005 · Investigate before integration

[ResetAfterGap](https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/contributions/MPI_IS_gaussian_process/src/gaussian_process_guider.cpp#L416-L427) compares current gear time with the previous observation midpoint, strictly greater than 5400 s, before measured or dark prediction. Preserve learned period on reset. With 40 samples at 0, 2, …, 78 s and zero gear shift the last midpoint is 77 s. Rust compares elapsed time with the last call and uses a 10240 s window.

| Next call s | Gap from midpoint s | Rust measured px | Rust dark px | Fork gap reset by inspection |
|---|---|---|---|---|
| 80 | 3 | 0.66533754 | 0.47944082 | No |
| 5477 | 5400 | 344.33803626 | 1374.73932300 | No |
| 5478 | 5401 | 344.40208363 | 1374.99055555 | Yes |

Separate fresh histories per cell. Values rounded for diagnosis only. The first divergent reset decision in these probes is 5478 s. Explicit Rust reset before each resumption returned exactly 0.3 px measured (gain 0.6 × 0.5 px) and 0 dark. Test explicit tracking interruption even at 80 s and compare with fresh state retaining settings. Include a pending dither, signed gear shift and both prediction paths when closing #353. A pulse clamp alone leaves stale history. The 5400 s guard cannot justify a production interruption threshold or forecast horizon. See [open scientific questions](fixtures/predictive-pec/spec-review.md).

## Reproduction

Run in Bash from the project root using the local fork mirror at the pinned revision. The default sibling lacked the object here. The test build supplies the fork's `ROUND` expression from `tests/include/phd.h`. All 121 C++ tests passed in 15 suites. The workspace check passed including the known GA-001 timeout. No production changes or new coverage measurement in this review.

```bash
export GUIDER_CPP="$PWD/target/fork.git"
python3 verification/fixtures/session/check.py
python3 scripts/check.py
out=$(mktemp -d)
cargo build --locked -p guider-algorithms
rustc --edition=2021 -L dependency=target/debug/deps \
 --extern guider_algorithms=target/debug/libguider_algorithms.rlib -o "$out/gap" - <<'RS'
use guider_algorithms::predictive_pec::*;
fn main() {
    for now in [80., 5477., 5478.] {
        for reset in [false,true] {
            for dark in [false,true] {
                let mut g = PredictivePec::new(Settings {
                    learn:false, inference_periods:0.1, ..Settings::default()
                });
                for i in 0..40 { g.correct(2.*i as f64,2.,0.5,20.); }
                if reset { g.reset(); }
                let y = if dark { g.dark(now,2.) } else { g.correct(now,2.,0.5,20.) };
                println!("{now} {reset} {dark} {y:.8}");
            }
        }
    }
}
RS
timeout 10 "$out/gap"
mkdir -p target/cpp4
git --git-dir="$GUIDER_CPP" archive c6a483dc src tests | tar -x -C target/cpp4
cd target/cpp4
out=$(mktemp -d)
g++ -std=c++17 -O2 -ffp-contract=off -Isrc '-DROUND(x)=int(floor((x)+0.5))' \
 src/{guide_move_plan,pulse_wait}.cpp tests/guiding/test_guide_move_plan.cpp \
 tests/equipment/test_pulse_wait.cpp -lgtest_main -lgtest -pthread -o "$out/cases" &&
 timeout 10 "$out/cases" --gtest_brief=1
g++ -std=c++17 -Isrc src/guide_move_plan.cpp -x c++ - -o "$out/plan" <<'CPP'
#include "guide_move_plan.h"
#include <iostream>
using namespace guide_move_plan;
void run(double x,double y,int a,int b) {
    AxisPolicy p;
    p.maxRaMs=a; p.maxDecMs=b;
    LimitTracker r,d;
    auto o=PlanOffset(x,y,1./128,1./64);
    auto axis=[&](Dir dir,int ms) {
        auto z=PlanAxis(dir,ms,ALGO_RESULT,p,r,d);
        std::cout<<"NSEW"[int(dir)]<<" "<<ms<<" "<<z.ms<<" "<<z.limited<<" "<<z.capped<<"  ";
    };
    axis(o.raDir,o.raMs); axis(o.decDir,o.decMs);
    std::cout<<"\n";
}
int main(){
    run(1,-1,100,64);
    run(-201./256,1.5,101,80);
    run(1./512,1./128,100,64);
    run(200,400,30000,25000);
}
CPP
timeout 10 "$out/plan"
```
