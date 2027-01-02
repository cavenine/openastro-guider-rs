"""Rebuild the optional Phase 2 oracle from local, pinned Git objects."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from oracle import REF, ROOT, compile_cpp, pinned

GP = "contributions/MPI_IS_gaussian_process/"


def source(path):
    return pinned("historical", path).decode().replace("\r\n", "\n")


def capture(tmp):
    for base in ["guiding_stats", "guide_algorithm_lowpass_math", "zfilterfactory"]:
        for suffix in [".cpp", ".h"]:
            name = base + suffix
            (tmp / name).write_text(source("src/" + name))
    (tmp / "phd.h").write_text((REF / "phd.h").read_text() +
                               '\n#include <stdexcept>\n#define ERROR_INFO std::runtime_error\n')
    (tmp / "circbuf.h").write_text(source("src/circbuf.h"))
    for base in ["src/gaussian_process_guider", "src/gaussian_process",
                 "src/covariance_functions", "tools/math_tools"]:
        for suffix in [".cpp", ".h"]:
            body = source(GP + base + suffix)
            if base + suffix == "src/gaussian_process_guider.h":
                body = body.replace("typedef std::chrono::steady_clock clock;",
                                    "typedef ManualClock clock;")
                body = """#include <chrono>
struct ManualClock : std::chrono::steady_clock {
    inline static time_point current{};
    static time_point now() { return current; }
};
""" + body
            (tmp / (Path(base).name + suffix)).write_text(body)
    # Isolate the two wx wrappers. Omit only the trailing debug output.
    for name, cls in [("identity", "Identity"), ("zfilter", "ZFilter")]:
        body = source(f"src/guide_algorithm_{name}.cpp")
        start = body.index(f"double GuideAlgorithm{cls}::result(")
        end = body.index("return dReturn;", start)
        if name == "zfilter":
            end = body.index("/*    wxString", start, end)
        (tmp / (name + ".inc")).write_text(body[start:end] + "return dReturn; }\n")
    # Keep the compiler used for the byte-exact Eigen traces independent of CXX.
    compile_cpp(tmp / "replay", REF / "phase2.cpp", *sorted(tmp.glob("*.cpp")),
                includes=["/usr/include/eigen3", tmp], compiler="clang++", timeout=180)
    for case in ["filters", "predictive-pec", "rollover"]:
        trace = subprocess.check_output(["./replay", case], cwd=tmp, timeout=30)
        path = ROOT / "verification/reports" / (case + ".csv")
        path.parent.mkdir(exist_ok=True)
        path.write_bytes(trace)
        expected = ROOT / "verification/fixtures" / case / "observed.csv"
        if not expected.exists() or expected.read_bytes() != trace:
            print(f"Review differences in {path} against {expected}")
            yield case


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        raise SystemExit(int(bool(list(capture(Path(directory))))))
