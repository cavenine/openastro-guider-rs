"""Run LOG-001 with a local checkout of OpenAstro Guide Insight."""
import io
import os
from pathlib import Path
import shlex
import subprocess
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SESSION = HERE.parent / "session"
PIN = "0e8bfb29b43771f9db203ef959a53766d301fd7d"


def build_reader(work):
    repo = os.getenv("GUIDER_INSIGHT", ROOT.parent / "openastro-guide-insight")
    sources = ["logparser.h", "logparser.cpp"]
    archive = subprocess.check_output(["git", "-C", repo, "archive", PIN, *sources], timeout=10)
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        for name in sources:
            (work / name).write_bytes(tar.extractfile(name).read())

    def wx(*args):
        return shlex.split(subprocess.check_output(["wx-config", *args], text=True, timeout=10))

    reader = work / "read"
    subprocess.run([os.getenv("CXX", "c++"), "-std=c++17", *wx("--cxxflags"), "-I", work,
                    HERE / "read.cpp", work / "logparser.cpp", *wx("--libs", "base"),
                    "-o", reader], check=True, timeout=60)
    return reader


def expected():
    rows = (SESSION / "observed.txt").read_text().splitlines()
    for frame, line in enumerate(rows[1:], 2):
        ms, x, y, ra, dec, _, _, west, south = map(float, line.split())
        yield (frame, ms / 1000, 1, 1, 1, x - 16, y - 16, ra, dec, ra, dec,
               -west, -south, 2500, 35.36, 0, "")
    yield (6, 9, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, "Star lost")


def compare(output):
    fields = "frame seconds mount guiding included dx dy ra dec raGuide decGuide raMs decMs mass snr error info".split()
    actual = output.splitlines()
    if len(actual) != 5:
        raise ValueError(f"LOG-001 expected 5 entries, got {len(actual)}")
    for row, line in zip(expected(), actual, strict=True):
        for i, (field, wanted, value) in enumerate(zip(fields, row, shlex.split(line), strict=True)):
            tolerance = 1e-7 if 5 <= i <= 10 else 0
            if field == "snr":
                tolerance = 2e-6
            matches = value == wanted if field == "info" else abs(float(value) - wanted) <= tolerance
            if not matches:
                raise ValueError(f"LOG-001 frame {row[0]} {field} expected {wanted}, got {value}")


if __name__ == "__main__":
    target = ROOT / "target"
    (target / "insight").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target / "insight") as directory:
        work = Path(directory)
        reader = build_reader(work)
        log = work / "guide.txt"
        subprocess.run([target / "debug/guider-daemon", "--replay", "--port", "0", "--guide-log", log],
                       input=(SESSION / "frames.txt").read_bytes(), stdout=subprocess.DEVNULL,
                       check=True, timeout=10)
        output = subprocess.check_output([reader], input=log.read_text(), text=True, timeout=5)
        compare(output)
        print("LOG-001 Insight parsed four corrections and one excluded lost frame")
