"""Supply the pinned RC51 log privately to the Rust replay."""
from pathlib import Path
import tempfile

from ignored_test import run_ignored
from oracle import pinned

def main():
    with tempfile.TemporaryDirectory() as work:
        log = Path(work) / "rc51.txt"
        log.write_bytes(pinned("fork", "tests/benchmark/fixtures/rc51_guidelog_2026-11-22.txt"))
        for test in ("historical_controllers", "historical_pulses"):
            run_ignored("guider-core", "rc51", test, env={"RC51_LOG": str(log)})


if __name__ == "__main__":
    main()
