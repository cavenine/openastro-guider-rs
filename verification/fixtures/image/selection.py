"""IMG-003 ordered map oracle. Exact integer comparisons for the four fixed settings."""
from fractions import Fraction
from itertools import chain
import json
from pathlib import Path
from statistics import median_high, variance
import sys

ROOT = Path(__file__).resolve().parent
SETTINGS = ((0, 100), (50, 50), (70, 30), (100, 0))


def maps(name):
    rows = json.loads((ROOT / f"{name}.json").read_text())
    pixels = list(chain.from_iterable(rows))
    var = variance(map(Fraction, pixels))
    # For integer d, d >= floor(T) iff (d+1)^10 > T^10. For these
    # aggressions the tenth power of s*2^(3-0.06a) is rational.
    thresholds = {
        a: var**5 * Fraction(2)**(30 - 3 * a // 5)
        for a in set(chain.from_iterable(SETTINGS))
    }
    groups = {False: [], True: []}
    for y, row in enumerate(rows):
        for x, pixel in enumerate(row):
            window = (line[max(0, x-15):x+16] for line in rows[max(0, y-15):y+16])
            local = median_high(chain.from_iterable(window))
            distance = abs(pixel - local)
            if 64 * distance**2 > var:
                groups[pixel > local].append((distance, y * len(row) + x))
    for group in groups.values():
        group.sort()
    return {
        f"{cold}/{hot}": [
            index
            for flag, setting in [(False, cold), (True, hot)]
            for distance, index in groups[flag]
            if (distance + 1)**10 > thresholds[setting]
        ]
        for cold, hot in SETTINGS
    }


def main():
    result = {name: maps(name) for name in ("aspen", "field", "palomar")}
    if sys.argv[1:] == ["--print"]:
        print(json.dumps(result))
    elif result != json.loads((ROOT / "selection.json").read_text()):
        raise SystemExit("IMG-003 ordered maps differ from the independent reference")
    else:
        print("IMG-003 confirmed 12 ordered defect maps")


if __name__ == "__main__":
    main()
