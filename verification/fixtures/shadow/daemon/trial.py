"""Full headless daemon and the pinned loopback Alpaca fake. No real gear."""

if not __debug__:
    raise SystemExit("Verification requires Python assertions")

import os
import json
import signal
from ack import expect_matches
from pathlib import Path
import socket
import subprocess as sp
import sys
import tempfile
from types import SimpleNamespace

from importlib.util import module_from_spec, spec_from_file_location
from oracle import compile_cpp, compile_c

HERE = Path(__file__).resolve().parent

base = Path(sys.argv[1]).resolve()
spec = spec_from_file_location("e2e_guide_scenarios", base / "source/scripts/e2e_guide_scenarios.py")
e = module_from_spec(spec)
spec.loader.exec_module(e)


def ports():
    with socket.socket() as a, socket.socket() as b, socket.socket() as c:
        a.bind(("127.0.0.1", 0))
        p = a.getsockname()[1]
        b.bind(("127.0.0.1", p + 3680))
        c.bind(("127.0.0.1", 0))
        return p, c.getsockname()[1]


work = Path(tempfile.mkdtemp(prefix="trial-", dir=base))
print(work, flush=True)
compile_c(work / "local.so", HERE / "local.c", flags=["-shared", "-fPIC"], libs=["-ldl"])
observe = "--observer" in sys.argv
live = "--live" in sys.argv or observe
if observe:
    root = HERE.parents[3]
    target = "x86_64-unknown-linux-musl"
    sp.run(
        [
            "cargo",
            "build",
            "--locked",
            "--release",
            "-p",
            "guider-shadow",
            "--example",
            "daemon_probe",
            "--target",
            target,
            "--config",
            f'target.{target}.linker="rust-lld"',
        ],
        cwd=root,
        check=True,
        timeout=180,
    )
    observer_exe = root / "target" / target / "release/examples/daemon_probe"
    compile_c(work / "isolate", HERE.parent / "isolate.c", libs=["-lseccomp"])
if live:
    compile_cpp(work / "reader", HERE / "reader.cpp")
reader = observer = None


def subscribe(name, count):
    global observer
    with (work / "channel").open("rb") as channel:
        if not observe:
            with (work / name).open("xb") as sink:
                return sp.Popen([work / "reader", str(count)], stdin=channel, stdout=sink)
        process = sp.Popen(
            [work / "reader", str(count), work / name], stdin=channel, stdout=sp.PIPE
        )
        observer = sp.Popen(
            [work / "isolate", observer_exe, str(count)],
            stdin=process.stdout,
            stdout=sp.PIPE,
            stderr=sp.PIPE,
            bufsize=0,
        )
        process.stdout.close()
        return process


def acknowledgements(count):
    expect_matches(observer.stdout, count)
    print("Confined Rust process verified through frame", count, flush=True)


port, fake_port = ports()
args = SimpleNamespace(
    phd2=base / "build/phd2.bin", instance=port - 4399, guide_steps=5, calibration_timeout=120
)
os.environ.clear()
os.environ.update(
    HOME=str(work),
    PATH="/usr/bin:/bin",
    XDG_CONFIG_HOME=str(work),
    XDG_DATA_HOME=str(work),
    TMPDIR=str(work),
    NO_PROXY="*",
)
os.chdir(work)
fake = e.Fake(fake_port, work)
cli = daemon = None
try:
    daemon = e.Daemon(
        args,
        work,
        wrap=[
            "env",
            f"LD_PRELOAD={work}/local.so",
            f"TRIAL_FAKE_PORT={fake_port}",
            f"SHADOW_TRIAL={work}/trace",
            f"SHADOW_CHANNEL={work}/channel",
        ],
    )
    cli = e.Client(port, daemon, work / "events.jsonl", connect_timeout=15)
    profile = e.setup_profile(cli, fake)
    if live:
        reader = subscribe("partial", 24)
    print(e.scenario_calibrate_and_guide(cli, args), flush=True)
    if live:
        initial = len([ev for ev in cli.events_since(0) if ev["Event"] == "GuideStep"])
        if observe:
            acknowledgements(initial)
        assert (work / "partial").stat().st_size >= 640 * 480 * 2
        victim = observer if observe else reader
        victim.send_signal(signal.SIGSTOP)
        _, status = os.waitpid(victim.pid, os.WUNTRACED)
        assert os.WIFSTOPPED(status)
        size = (work / "partial").stat().st_size
    mark = cli.mark()
    fake.request("PUT", "/fake/shift", {"dx": 1.3, "dy": -0.6})
    if live:
        cli.wait_events(mark, "GuideStep", count=2, timeout=30, abort_on=e.GUIDE_FAILURES)
        assert (work / "partial").stat().st_size == size
        victim.kill()
        victim.wait(timeout=5)
        reader.wait(timeout=5)
        cli.wait_events(mark, "GuideStep", count=3, timeout=30, abort_on=e.GUIDE_FAILURES)
        reader = subscribe("live", initial + 6)
        print(
            "Observer stopped at" if observe else "Reader stopped at",
            initial,
            "restarted after",
            initial + 3,
            flush=True,
        )
    cli.wait_events(mark, "GuideStep", count=6, timeout=30, abort_on=e.GUIDE_FAILURES)
    if live:
        if observe:
            acknowledgements(initial + 6)
            result = observer.wait(timeout=5)
            assert result == 0
        result = reader.wait(timeout=5)
        assert result == 0
    e.teardown_profile(cli, *profile)

    (work / "pulses.json").write_text(json.dumps(fake.request("GET", "/fake/pulses")))
    e.shutdown(cli, daemon)
finally:
    if observer and observer.poll() is None:
        observer.kill()
        observer.wait()
    if reader and reader.poll() is None:
        reader.kill()
        reader.wait()
    if cli:
        cli.close()
    if daemon:
        daemon.kill()
    fake.stop()
print("Trial complete", work)
