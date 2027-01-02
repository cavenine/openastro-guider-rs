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
        cwd=ROOT,
        env={**os.environ, **(env or {})},
        text=True,
        stdout=subprocess.PIPE,
        timeout=timeout,
    )
    print(result.stdout, end="", flush=True)
    require_one_pass(result, f"{package}/{suite}/{name}")


def require_one_pass(result, case):
    result.check_returncode()
    counts = re.findall(r"^test result: ok\. (\d+) passed;", result.stdout, re.MULTILINE)
    if counts != ["1"]:
        raise SystemExit(f"Expected exactly one passing test for {case}")


def main():
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package")
    parser.add_argument("suite")
    parser.add_argument("name")
    parser.add_argument("--release", action="store_true")
    args = parser.parse_args()
    run_ignored(args.package, args.suite, args.name, release=args.release)


if __name__ == "__main__":
    main()
