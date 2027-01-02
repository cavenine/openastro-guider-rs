"""Instrument only a fresh export of the pinned fork under ignored target/."""

import shutil
import tempfile
from pathlib import Path

from oracle import ROOT, require_assertions
from reference_build import build_fork, fork_sources

HERE = Path(__file__).resolve().parent
EDITS = (
    (
        "myframe_events.cpp",
        [
            (
                "pGuider->UpdateGuideState(pNewFrame, !m_continueCapturing);",
                """if (pGuider->IsGuiding())
            shadow_probe::sample(pNewFrame->FrameNum, pNewFrame->ImageId, pNewFrame->Size.x, pNewFrame->Size.y, pNewFrame->ImageData);
        pGuider->UpdateGuideState(pNewFrame, !m_continueCapturing);""",
            )
        ],
    ),
    (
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
    ),
    (
        "scope.cpp",
        [
            (
                "duration = plan.ms;",
                """duration = plan.ms;
        shadow_probe::dispatch(direction == WEST || direction == SOUTH ? duration : -duration);""",
            )
        ],
    ),
)


def edit(src, file, changes):
    path = src / "src" / file
    s = path.read_text()
    for old, new in changes:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    path.write_text('#include "probe.h"\n' + s)


def main():
    require_assertions()
    (ROOT / "target").mkdir(exist_ok=True)
    base = Path(tempfile.mkdtemp(prefix="shadow-", dir=ROOT / "target"))
    src = fork_sources(base)
    shutil.copy(HERE / "probe.h", src / "src")
    for file, changes in EDITS:
        edit(src, file, changes)
    build_fork(src)
    print(base)


if __name__ == "__main__":
    main()
