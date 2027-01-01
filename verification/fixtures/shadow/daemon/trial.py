"""Full headless daemon and the pinned loopback Alpaca fake. No real gear."""

import os
import json
import signal
from pathlib import Path
import socket
import subprocess as sp
import sys
import tempfile
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
base = Path(sys.argv[1]).resolve()
sys.path.insert(0, str(base / "source/scripts"))
import e2e_guide_scenarios as e


def ports():
    with socket.socket() as a, socket.socket() as b, socket.socket() as c:
        a.bind(("127.0.0.1", 0))
        p = a.getsockname()[1]
        b.bind(("127.0.0.1", p + 3680))
        c.bind(("127.0.0.1", 0))
        return p, c.getsockname()[1]


work = Path(tempfile.mkdtemp(prefix="trial-", dir=base))
print(work, flush=True)
sp.run(["cc", "-shared", "-fPIC", HERE / "local.c", "-ldl", "-o", work / "local.so"], check=True)
live = "--live" in sys.argv
if live:
    sp.run(["c++", "-std=c++17", "-O2", HERE / "reader.cpp", "-o", work / "reader"], check=True)
reader = None


def subscribe(name, count):
    with (work / "channel").open("rb") as channel, (work / name).open("xb") as sink:
        return sp.Popen([work / "reader", str(count)], stdin=channel, stdout=sink, close_fds=True)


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
        assert (work / "partial").stat().st_size >= 640 * 480 * 2
        reader.send_signal(signal.SIGSTOP)
        assert os.WIFSTOPPED(os.waitpid(reader.pid, os.WUNTRACED)[1])
        size = (work / "partial").stat().st_size
    mark = cli.mark()
    fake.request("PUT", "/fake/shift", {"dx": 1.3, "dy": -0.6})
    if live:
        cli.wait_events(mark, "GuideStep", count=2, timeout=30, abort_on=e.GUIDE_FAILURES)
        assert (work / "partial").stat().st_size == size
        reader.kill()
        reader.wait(timeout=5)
        cli.wait_events(mark, "GuideStep", count=3, timeout=30, abort_on=e.GUIDE_FAILURES)
        reader = subscribe("live", initial + 6)
        print("Reader stopped at", initial, "restarted after", initial + 3, flush=True)
    cli.wait_events(mark, "GuideStep", count=6, timeout=30, abort_on=e.GUIDE_FAILURES)
    if live:
        assert reader.wait(timeout=5) == 0
    e.teardown_profile(cli, *profile)

    (work / "pulses.json").write_text(json.dumps(fake.request("GET", "/fake/pulses")))
    e.shutdown(cli, daemon)
finally:
    if reader and reader.poll() is None:
        reader.kill()
        reader.wait()
    if cli:
        cli.close()
    if daemon:
        daemon.kill()
    fake.stop()
print("Trial complete", work)
