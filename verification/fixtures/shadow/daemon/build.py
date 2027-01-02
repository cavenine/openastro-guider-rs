"""Instrument only a fresh export of the pinned fork under ignored target/."""

if not __debug__:
    raise SystemExit("Verification requires Python assertions")

from pathlib import Path
import shutil
import subprocess as sp
import tempfile

from oracle import PINS, checkout

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]

PIN = PINS["fork"]["revision"]
repo, _ = checkout("fork")
(ROOT / "target").mkdir(exist_ok=True)
base = Path(tempfile.mkdtemp(prefix="shadow-", dir=ROOT / "target"))
src = base / "source"
src.mkdir()
archive = base / "source.tar"
sp.run(["git", "--no-lazy-fetch", "--no-replace-objects", "-C", repo, "archive", "-o", archive, PIN], check=True)
sp.run(["tar", "xf", archive, "-C", src], check=True)
archive.unlink()
shutil.copy(HERE / "probe.h", src / "src")


def edit(file, changes):
    path = src / "src" / file
    s = path.read_text()
    for old, new in changes:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    path.write_text('#include "probe.h"\n' + s)


edit(
    "myframe_events.cpp",
    [
        (
            "pGuider->UpdateGuideState(pNewFrame, !m_continueCapturing);",
            """if (pGuider->IsGuiding())
            shadow_probe::sample(pNewFrame->FrameNum, pNewFrame->ImageId, pNewFrame->Size.x, pNewFrame->Size.y, pNewFrame->ImageData);
        pGuider->UpdateGuideState(pNewFrame, !m_continueCapturing);""",
        )
    ],
)
edit(
    "mount.cpp",
    [
        (
            "int requestedXAmount = plan.raMs;",
            """if (moveOptions & MOVEOPT_ALGO_RESULT)
            shadow_probe::begin(pFrame->m_frameCounter, xDistance, yDistance, m_cal.xAngle, m_cal.yAngle,
                                m_xRate, m_cal.yRate, xDirection == WEST ? plan.raMs : -plan.raMs,
                                yDirection == SOUTH ? plan.decMs : -plan.decMs);
        if (auto *m = shadow_probe::current) {
            const Star& star = pFrame->pGuider->PrimaryStar();
            m->sx = star.X;
            m->sy = star.Y;
            m->dx = ofs->cameraOfs.X;
            m->dy = ofs->cameraOfs.Y;
            m->mx = ofs->mountOfs.X;
            m->my = ofs->mountOfs.Y;
        }
        int requestedXAmount = plan.raMs;""",
        ),
        (
            "long raMoveMs = (long) moveWatch.ElapsedMs();",
            """shadow_probe::finish(xResult);
        long raMoveMs = (long) moveWatch.ElapsedMs();""",
        ),
        (
            "yResult = MoveAxis(yDirection, requestedYAmount, moveOptions, &yMoveResult);",
            """yResult = MoveAxis(yDirection, requestedYAmount, moveOptions, &yMoveResult);
            shadow_probe::finish(yResult);""",
        ),
        (
            "long moveMs = (long) moveWatch.ElapsedMs();",
            """shadow_probe::current = nullptr;
        long moveMs = (long) moveWatch.ElapsedMs();""",
        ),
    ],
)
edit(
    "scope.cpp",
    [
        (
            "duration = plan.ms;",
            """duration = plan.ms;
        shadow_probe::dispatch(direction == WEST || direction == SOUTH ? duration : -duration);""",
        )
    ],
)
build = base / "build"
sp.run(
    [
        "cmake",
        "-G",
        "Ninja",
        "-S",
        src,
        "-B",
        build,
        "-DPHD_BUILD_TESTS=OFF",
        "-DCMAKE_BUILD_TYPE=Release",
    ],
    check=True,
)
sp.run(["cmake", "--build", build, "--target", "phd2", "-j", "8"], check=True)
print(base)
