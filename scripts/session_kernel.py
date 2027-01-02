"""Pinned session kernel shared by session, simulation and shadow checks."""
import math

from oracle import REF, compile_cpp, pinned


def compile_reference(build):
    sources = []
    for name in ("star_find_core", "calibration_transform", "guide_move_plan"):
        for ext in ("h", "cpp"):
            path = build / f"{name}.{ext}"
            path.write_bytes(pinned("fork", "src/" + path.name))
        sources.append(build / f"{name}.cpp")
    (build / "guide_algorithm_identity.cpp").write_bytes(pinned("fork", "src/guide_algorithm_identity.cpp"))
    return compile_cpp(build / "session", REF / "session.cpp", *sources, includes=[build, REF])


def compare(expected, actual):
    names = "time_ms x y ra_px dec_px ra_request dec_request ra_limited dec_limited".split()
    for i, (saved, captured) in enumerate(zip(expected.splitlines(), actual.splitlines(), strict=True), 1):
        for name, left, right in zip(names, saved.split(), captured.split(), strict=True):
            if name in ("x", "y", "ra_px", "dec_px"):
                match = math.isclose(float(left), float(right), rel_tol=0, abs_tol=1e-12)
            else:
                match = int(left) == int(right)
            if not match:
                raise SystemExit(f"SESSION-001 row {i} {name} expected {left}, got {right}")
