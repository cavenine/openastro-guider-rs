"""Compare the fork's public issue and PR state with the reviewed inventory."""
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
REPO = "open-astro/openastro-guider"
SNAPSHOT = ROOT / "verification/fork.json"


def github(*args):
    return subprocess.check_output(["gh", "api", *args], text=True, timeout=90)


def inventory(pages, head):
    result = {"main": head}
    for page in pages:
        for item in page:
            key = str(item["number"])
            if key in result:
                raise ValueError("pagination changed during review, repeat the scan")
            pr = item.get("pull_request")
            state = "merged" if pr and pr["merged_at"] else item["state"]
            result[key] = [("pr" if pr else "issue"), state, item["updated_at"]]
    return result


def main():
    saved = json.loads(SNAPSHOT.read_text())
    pages = json.loads(github("--paginate", "--slurp",
                             f"repos/{REPO}/issues?state=all&per_page=100"))
    head = github(f"repos/{REPO}/commits/main", "--jq", ".sha").strip()
    current = inventory(pages, head)
    changed = False
    for key in saved.keys() | current.keys():
        if current.get(key) != saved.get(key):
            changed = True
            print(key, saved.get(key), "->", current.get(key))
    print(f"Scanned {len(current)-1} issues and pull requests at {head}")
    if changed:
        raise SystemExit("Triage changes before refreshing verification/fork.json")


if __name__ == "__main__":
    main()
