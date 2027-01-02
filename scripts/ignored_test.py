"""Run one opt-in Rust case, rejecting successful empty Cargo invocations."""
import os
import re
import subprocess

from oracle import ROOT


def run_ignored(package, suite, name, *, env=None, release=False, timeout=180):
    cmd = ["cargo", "test", "--locked", "-p", package, "--test", suite]
    if release:
        cmd.append("--release")
    result = subprocess.run(
        [*cmd, "--", "--ignored", "--exact", name, "--nocapture"],
        cwd=ROOT, env={**os.environ, **(env or {})}, text=True, stdout=subprocess.PIPE,
        timeout=timeout,
    )
    print(result.stdout, end="", flush=True)
    result.check_returncode()
    counts = re.findall(r"^test result: ok\. (\d+) passed;", result.stdout, re.MULTILINE)
    if counts != ["1"]:
        raise SystemExit(f"Expected exactly one passing test for {package}/{suite}/{name}")
