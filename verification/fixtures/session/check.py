"""Compare SESSION-001 against the isolated pinned fork without rewriting fixtures."""
from pathlib import Path
import subprocess
import tempfile

from session_kernel import compare, compile_reference

HERE = Path(__file__).resolve().parent


def capture(build):
    exe = compile_reference(build)
    return subprocess.check_output([exe], input=(HERE / "frames.txt").read_text(),
                                   text=True, timeout=5)


def main():
    with tempfile.TemporaryDirectory() as directory:
        actual = capture(Path(directory))
    compare((HERE / "observed.txt").read_text(), actual)
    print("SESSION-001 reproduced five centroids and one lost frame")


if __name__ == "__main__":
    main()
