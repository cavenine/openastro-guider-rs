"""Run the two independent SIM-002 trajectories with fresh pinned C++ kernels."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "session"))
from check import compile_reference

with tempfile.TemporaryDirectory() as work:
    exe = compile_reference(Path(work))
    subprocess.run(["cargo", "test", "--release", "--locked", "-p", "guider-simulator",
                    "--test", "feedback", "--", "--ignored", "--nocapture"],
                   env=dict(os.environ, SIM_REFERENCE=str(exe)), cwd=HERE.parents[2],
                   check=True, timeout=120)
