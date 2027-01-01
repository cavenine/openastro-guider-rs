"""Run workspace checks and historical pilots from any working directory."""
import os
from pathlib import Path
import shutil
import subprocess
import sys

os.chdir(Path(__file__).resolve().parents[1])
if not shutil.which("cargo"):
    os.environ["PATH"] += os.pathsep + str(Path.home() / ".cargo/bin")
for tool in ("cargo", os.environ.get("CXX", "c++")):
    if not shutil.which(tool):
        sys.exit(f"Missing {tool}. See README.md for prerequisites.")
for args in (
    ["cargo", "fmt", "--all", "--", "--check"],
    ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
    ["cargo", "test", "--workspace", "--locked"],
    [sys.executable, "scripts/baseline.py"],
    [sys.executable, "verification/fixtures/shadow/capture.py", "--boundary"],
):
    print("+", *args, flush=True)
    result = subprocess.run(args)
    if result.returncode:
        sys.exit(result.returncode)
print("Workspace and reference checks passed. Guide algorithms, Guiding Assistant, image, star, calibration, session, simulated Alpaca, closed-loop and passive observer tests passed locally.")
