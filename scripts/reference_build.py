"""Build full, pinned fork exports and static Rust trial binaries."""

import os
import subprocess
import sys
import tempfile

from oracle import PINS, ROOT, checkout


def fork_sources(base):
    source = base / "source"
    source.mkdir()
    with tempfile.TemporaryFile() as archive:
        subprocess.run(
            [
                "git",
                "--no-replace-objects",
                "-C",
                checkout("fork").path,
                "archive",
                PINS["fork"]["revision"],
            ],
            stdout=archive,
            check=True,
            timeout=90,
            env={**os.environ, "GIT_NO_LAZY_FETCH": "1"},
        )
        archive.seek(0)
        subprocess.run(["tar", "xf", "-", "-C", source], stdin=archive, check=True, timeout=90)
    return source


def build_fork(source):
    build = source.parent / "build"
    subprocess.run(
        [
            "cmake",
            "-G",
            "Ninja",
            "-S",
            source,
            "-B",
            build,
            "-DPHD_BUILD_TESTS=OFF",
            "-DCMAKE_BUILD_TYPE=Release",
            "-DUSE_SYSTEM_GTEST=ON",
            "-DFETCHCONTENT_FULLY_DISCONNECTED=ON",
        ],
        check=True,
        timeout=120,
    )
    subprocess.run(
        ["cmake", "--build", build, "--target", "phd2", "-j", "8"], check=True, timeout=900
    )
    return build / "phd2.bin"


def musl(package, cpu="x86_64", *, example=None):
    target = f"{cpu}-unknown-linux-musl"
    command = [
        "cargo",
        "build",
        "--locked",
        "--release",
        "-p",
        package,
        "--target",
        target,
        "--config",
        f'target.{target}.linker="rust-lld"',
    ]
    if example:
        command.extend(["--example", example])
    subprocess.run(command, cwd=ROOT, check=True, timeout=300, stdout=sys.stderr)
    return ROOT / "target" / target / "release" / (f"examples/{example}" if example else package)
