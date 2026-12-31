# Independent audit map review

Codex phase0_review · 2026-12-31 · **Accept [the map](audit.md) for triage.** All 46 source reports occur exactly once in 37 rows (11 Correct, 26 Investigate). This leaves the investigations open. Row count does not establish how many independent defects exist.

## Evidence and reproduction

I read the archived findings, proof summaries, reviewer qualifications and gaps. I matched the area and one-based finding position to the table and joined the verification verdicts by title. In the JSON, `audits` is an array. Select by the object's `key` field. Run from the project root with the external archive in Downloads.

```sh
python3 - <<'PY'
from collections import Counter
from pathlib import Path
import hashlib, json, re, zipfile
name = 'guider-audit-2026-12-31'
p = Path.home()/'Downloads'/(name+'.zip')
assert hashlib.sha256(p.read_bytes()).hexdigest() == 'dfd20eb05f2f8502e41cc09b79d5038493f36ac977edcd96114c820d0cd9bfb6'
with zipfile.ZipFile(p) as z:
    data = json.loads(z.read(name+'/audit-full.json'))['result']
    table = z.read(name+'/checked-table.txt').decode()
    ranked = z.read(name+'/findings-ranked.txt').decode()
audits = data['audits']
findings = {f"{a['key']}-{i}": f for a in audits for i,f in enumerate(a['findings'],1)}
rows = [r.split('|') for r in Path('verification/audit.md').read_text().splitlines() if r.startswith('| ')][1:]
ids = [i for r in rows for i in r[1].strip().split(', ')]
assert Counter(ids) == Counter(findings.keys()) and len(ids) == 46
reviews = [v for c in data['checks'] for v in c['verification']['verdicts']]
titles = Counter(f['title'] for f in findings.values())
assert titles == Counter(v['title'] for v in reviews) and len(titles)==46
assert titles == Counter(r.split(' | ')[1] for r in ranked.splitlines() if r.startswith('['))
print(Counter(r[3].strip() for r in rows), Counter(v['verdict'] for v in reviews))
print(Counter(f['severity'] for f in findings.values()), Counter(v['severity'] for v in reviews))
print(Counter(c['verdict'] for a in audits for c in a['checked']))
print(Counter(re.findall(r'^\[(\w+)\]',table,re.M)))
PY
```

The review count is 44 confirmed and two partial. High/medium/low severities changed from 8/20/18 in the reports to 8/12/26 in the reviews. The 115 entries in checked-table.txt exclude all 22 star checks. The JSON contains 137 checks (53 right, 51 within limits, 32 wrong, one undecided). Both counts describe checks, distinct from findings. The ranked file includes all nine star findings.

## Grouping and responsibility

| Reports | Evidence and review decision |
|---|---|
| stats-2, real-2 | Same polar conversion. A 3D projection and the independent algebra challenge the cosine divisor. Verify against hour angle and known drift. Keep RA rate compensation separate. |
| stats-4, real-7 | Same high-pass response to injected jitter across cadences. Distinguish displayed RMS from minimum-move scatter (stats-6) and exposure advice (stats-5). |
| calib-2, real-1 | Shared CameraToMount transform. Partial verdict on calib-2 disputes a sign-only remedy. Test pure RA, pure Dec and mixed offsets with orthogonal sky axes and distorted measured axes. |
| calib-3, real-3, ara-5 | Shared calibration legs. Drift during measured moves affects rate and angle before transformation. The reviewer revised the North duration to 38.4 s. The guider owns this even for the ARA report. |
| control-2, stats-3, real-4, control-7 | Known-play trials and a reversal trace implicate the same backlash tool. Split estimator bias, ineffective correction check, early stopping and a dimensionally inconsistent warning into separate assertions. Check uncertainty calibration separately. |
| ara-1, real-6 | Same ARA residual estimator. Reversal losses undermine pulse-based motion inference. Steady-state loss remains uncertain. Keep the comparison lookup (ara-3) and independent alignment fit quality (real-5) separate. The newest fit can itself be unreliable. |

The ARA client also owns tuning (ara-2), saturated log rows (ara-4) and RMS labels/populations (ara-6). Code 1 replay loss is distinct from detecting raw saturation before preprocessing (star-7). The focal length discrepancy (real-8) belongs to profile configuration. Confirm by plate scale before changing it.

The Alpaca adapter owns restoring a full region after loss (star-2, reproduced in the archive with a simulated camera) and JSON orientation (star-9, compare asymmetric images to ImageBytes). These are guider-side responsibilities. The rotator adapter must distinguish physical and logical angles for calibration (calib-1). Image parity under physical motion (calib-6) remains separate. Calibration must consume failure completions (calib-4). Test measured legs independently of backlash clearing.

The remaining Correct entries have narrow invariants supported by blank frames, equal-valued defects, uneven bin dimensions (star-5/6/8), clock steps (control-4 and stats-7) and the [GA-001 cycle](fixtures/assistant-gap/review.md) (stats-1). Verify elapsed time at the session boundary. Keep multi-star error and centroid/noise models (star-1/3/4) open given simplified control and missing raw frames. Calibration limits and unit conventions (calib-5/7) need separate tests. Predictive PEC buffer rollover and phase (control-1/5) require long runs. The other partial verdict, control-6, varies with exposure and overhead. A fixed 30% adjustment lacks support. Distinguish actual dither accumulation (control-3) from reported direction (control-8) and history totals (stats-8) from raw events.

## Limits and next action

The archive's gaps-and-notes.txt records untested hardware behavior, incomplete controller coverage and no daemon freeze reproduction. I executed no archive code and independently reran only the two local historical pilots. The workspace check passed with zero Rust tests. Keep experiment revisions unverified until individually pinned. Prioritize a bounded daemon liveness test and a stateful Alpaca region restoration scenario. Require an independent reproduction before promoting any other report to an acceptance case.
