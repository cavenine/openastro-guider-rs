"""Replay isolated pinned C++ pixel kernels without camera or GUI libraries."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / "verification/reference"
CASES = ROOT / "verification/fixtures/image"
PIN = json.loads((REF / "source.json").read_text())["revision"]


def kernels():
    def read(ext):
        return subprocess.check_output(
            ["git", "-C", os.getenv("GUIDER_CPP", ROOT.parent / "openastro-guider"),
             "show", f"{PIN}:src/image_math.{ext}"], timeout=15, text=True)

    cpp = read("cpp")
    header = read("h")
    sections = [
        (cpp, "bool QuickLRecon(", "bool Median3(usImage"),
        (cpp, "inline static void swap(", "bool SquarePixels("),
        (cpp, "static unsigned short median_value_in_roi(", "struct ImageStatsWork"),
        (cpp, "struct BadPx\n", "struct DefectMapBuilderImpl"),
        (cpp, "bool RemoveDefects(", "wxString DefectMap::DefectMapFileName"),
        (header, "template<typename T>\nstatic void BinPixels", "inline static void BinPixels8"),
    ]
    return "\n".join(s[s.index(a):s.index(b, s.index(a))] for s, a, b in sections)


def run(binary, case):
    rows = json.loads((CASES / case["sample"]).read_text()) if "sample" in case else case["light"]
    w, h = len(rows[0]), len(rows)
    dark, defects = case.get("dark", []), case.get("defects", [])
    if not (2 <= w <= 128 and 2 <= h <= 128 and len(dark) in (0, h)
            and all(len(r) == w for r in rows + dark) and not (dark and defects)):
        raise ValueError("invalid reference geometry")
    header = [w, h, int(bool(dark)), len(defects)]
    pixels = [x for r in rows + dark + defects for x in r]
    out = subprocess.check_output([binary], input=" ".join(map(str, header + pixels)),
                                  timeout=5, text=True)
    return {key: list(map(int, values)) for key, *values in map(str.split, out.splitlines())}


if __name__ == "__main__":
    cases = json.loads((CASES / "cases.json").read_text())
    with tempfile.TemporaryDirectory() as folder:
        tmp = Path(folder)
        (tmp / "kernels.inc").write_text(kernels())
        binary = tmp / "image"
        subprocess.run([os.getenv("CXX", "c++"), "-std=c++17", "-O2", "-I", tmp,
                        REF / "image.cpp", "-o", binary], timeout=60, check=True)
        results = {name: run(binary, case) for name, case in cases.items()}
    out = ROOT / "verification/reports/image.json"
    out.parent.mkdir(exist_ok=True)
    out.write_text(json.dumps(results, sort_keys=True) + "\n")
    expected = CASES / "observed.json"
    if not expected.exists() or json.loads(expected.read_text()) != results:
        raise SystemExit(f"Review {out} against {expected}")
    print(f"Matched {len(cases)} historical images")
