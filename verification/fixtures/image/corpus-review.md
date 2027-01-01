# IMG-001 independent corpus review

**Pass for the isolated historical outputs, 2026-12-31.** All 48 arrays and 8,835 entries across ten cases matched exactly, including all 2,722 entries for Palomar and 1,998 for Aspen. The reviewed [observations](observed.json) have SHA-256 `a86167fcd6efadfc3f00be0839d349f5e855d95af55a7453c3ff22ddf53ded3e`. Incrementing the final Aspen bin4 value in memory failed at index 35 with 1025 observed and 1024 expected.

I used the [pixel definitions](spec-review.md) and inspected the local adapter alongside source from openastro-guider `407a47ba30c7355bc850844abafdf7c4e12e79d1`. The independent calculation below enumerates clipped neighborhoods, using Python order statistics and integer sums. It starts from the checked-in row-major 16-bit ADU arrays, applies repairs in input order and requires exact integer results. Half-integer medians are exactly representable. No time or seed enters the calculation. I also regenerated all 1,221 synthetic field values from the [profile equations](README.md) with a common denominator of a²b² and found zero differences.

The historical `BadPx` comparison (src/image_math.cpp 946–956) keeps the first row-major index per distinct positive difference, ordered by difference. It kept 1 of 2 positions in tied, 198 of 568 in field, 174 of 236 in Palomar and 26 of 256 in Aspen. This confirms the loss of tied coordinates. The corrected detector must preserve qualifying ties. These counts precede thresholding and do not identify physical defects.

The verdict covers the stored crops. I inspected the sample extraction script without downloading the originals. The replay omits raw saturation flags, partial tiles, narrow radius-15 inputs, full hot/cold selection and camera sequencing. Those require separate evidence. This review makes no claim about Rust behavior.

## Reproduce from the repository root

```sh
python3 - <<'PY'
import json
from pathlib import Path
from statistics import median, median_high

def read(name):
    return json.loads((Path("verification/fixtures/image") / name).read_text())

def predict(case):
    rows = read(case["sample"]) if "sample" in case else case["light"]
    w, h = len(rows[0]), len(rows)
    assert all(len(row) == w for row in rows)
    coords = [(x, y) for y in range(h) for x in range(w)]
    frame = dict(zip(coords, sum(rows, [])))
    def window(x, y, start, stop, omit=False):
        return [frame[i, j] for j in range(max(0, y+start), min(h, y+stop))
                for i in range(max(0, x+start), min(w, x+stop))
                if not omit or (i, j) != (x, y)]
    def avg(a):
        return sum(a) // len(a)
    out = {"mean": [avg(window(x,y,0,2)) for x,y in coords],
           "median": [int(median(window(x,y,-1,2))) for x,y in coords]}
    for b in (2, 3, 4):
        if w % b == h % b == 0:
            out[f"bin{b}"] = [avg(window(x,y,0,b)) for x,y in coords
                              if x % b == y % b == 0]
    if w >= 16:
        base = [median_high(window(x,y,-15,16)) for x,y in coords]
        out["baseline"] = base
        delta = [v-u for v,u in zip(frame.values(), base)]
        out["positive_set"] = [delta.index(d) for d in sorted(set(delta)) if d > 0]
        print("positive pixels / retained", sum(d > 0 for d in delta), len(out["positive_set"]))
    if "dark" in case:
        dark = sum(case["dark"], [])
        p = max(0, median_high(dark) - median_high(frame.values()))
        out["pedestal"] = [p]
        out["corrected"] = [min(65535,max(0,v+p-d)) for v,d in zip(frame.values(),dark)]
    if "defects" in case:
        for x,y in case["defects"]:
            frame[x,y] = int(median(window(x,y,-1,2,True)))
        out["repaired"] = list(frame.values())
    return out

expected = {k: predict(v) for k,v in read("cases.json").items()}
observed = read("observed.json")
assert len(expected) == 10 and observed.keys() == expected.keys()
arrays = values = 0
for name, outputs in expected.items():
    actual = observed[name]
    assert actual.keys() == outputs.keys(), name
    for key, result in outputs.items():
        assert len(actual[key]) == len(result), (name,key)
        for i,v in enumerate(result):
            assert actual[key][i] == v, (name,key,i,actual[key][i],v)
    count = sum(map(len,outputs.values()))
    print(name,len(outputs),count)
    arrays += len(outputs)
    values += count
print(arrays,values)
PY
```
