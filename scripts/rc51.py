"""Supply the pinned RC51 log privately to the Rust replay."""
from pathlib import Path
import tempfile

from ignored_test import run_ignored
from oracle import pinned

if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as work:
        log = Path(work) / "rc51.txt"
        log.write_bytes(pinned("fork", "tests/benchmark/fixtures/rc51_guidelog_2026-11-22.txt"))
        run_ignored("guider-core", "rc51", "historical_sessions", env={"RC51_LOG": str(log)})
