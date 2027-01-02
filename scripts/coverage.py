"""Measure Rust workspace line or branch coverage and enforce the reviewed baseline."""
import argparse
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
REPORTS = ROOT / "verification/reports"
CRITICAL = {"guider-algorithms", "guider-calibration", "guider-image", "guider-stars"}
BASELINE_PERCENT = 100  # First measured pilot. Never lower silently.


def check_branches(report):
    errors = []
    for item in report["files"]:
        path = Path(item["filename"]).relative_to(ROOT)
        branches = item["summary"]["branches"]
        if not branches["count"]:
            continue
        print(f"{path}: {branches['covered']}/{branches['count']} branch outcomes")
        if branches["covered"] != branches["count"]:
            errors.append(f"Missed branch in {path}")
    if not report["totals"]["branches"]["count"]:
        raise SystemExit("No instrumented Rust branches")
    if errors:
        raise SystemExit("\n".join(errors))


def check(report):
    total = report["totals"]["lines"]
    count, covered = total["count"], total["covered"]
    if count == 0:
        raise SystemExit("No instrumented Rust lines")
    errors = []
    for item in report["files"]:
        path = Path(item["filename"]).relative_to(ROOT)
        lines = item["summary"]["lines"]
        print(f"{path}: {lines['covered']}/{lines['count']} lines")
        if path.parts[0] == "crates" and path.parts[1] in CRITICAL:
            if lines["covered"] != lines["count"]:
                errors.append(f"{path} requires full line or branch coverage")
    print(f"Workspace: {covered}/{count} lines ({covered / count:.2%})")
    minimum = max(95, BASELINE_PERCENT)
    if covered * 100 < count * minimum:
        errors.append(f"Workspace line or branch coverage below {minimum}%")
    if errors:
        raise SystemExit("\n".join(errors))


def main():
    os.chdir(ROOT)
    os.environ["PATH"] += os.pathsep + os.pathsep.join(
        str(p) for p in (Path.home() / ".cargo/bin", ROOT / "target/tools/bin")
    )
    parser = argparse.ArgumentParser()
    parser.add_argument("--branches", action="store_true", help="Use nightly branch instrumentation")
    branches = parser.parse_args().branches
    REPORTS.mkdir(exist_ok=True, parents=True)
    report = REPORTS / ("branches.json" if branches else "coverage.json")
    command = ["cargo", "+nightly", "llvm-cov", "--branch"] if branches else ["cargo", "llvm-cov"]
    subprocess.run([*command, "--workspace", "--locked", "--json",
                    "--summary-only", "--output-path", report], check=True)
    verify = check_branches if branches else check
    verify(json.loads(report.read_text())["data"][0])


if __name__ == "__main__":
    main()
