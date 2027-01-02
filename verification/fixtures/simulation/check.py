"""Run the two independent SIM-002 trajectories with fresh pinned C++ kernels."""
from pathlib import Path
import tempfile

from ignored_test import run_ignored
from session_kernel import compile_reference


def main():
    with tempfile.TemporaryDirectory() as work:
        exe = compile_reference(Path(work))
        run_ignored("guider-simulator", "feedback", "compare", release=True,
                    env={"SIM_REFERENCE": str(exe)})


if __name__ == "__main__":
    main()
