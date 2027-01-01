"""Launch a command with a static star camera and a pulse-recording telescope."""

import json
import os
import subprocess
import sys
import tempfile
import time
from contextlib import ExitStack
from http.client import HTTPConnection
from pathlib import Path

from run import ROOT, TARGET, check_loopback, simulated_device

SERVER = TARGET / "bridge-probe" / "alpha_server"


def check_scene(env, ledger):
    def request(kind, member, body=None):
        client = HTTPConnection("127.0.0.1", int(env["BRIDGE_" + kind.upper()]), timeout=5)
        try:
            client.request("GET" if body is None else "PUT", f"/api/v1/{kind}/0/{member}",
                           body, {"Content-Type": "application/x-www-form-urlencoded"})
            response = client.getresponse()
            data = json.load(response)
            if response.status != 200 or data["ErrorNumber"] != 0:
                raise RuntimeError(f"{kind} {member} failed: {data}")
            return data.get("Value")
        finally:
            client.close()

    for kind in ("camera", "telescope"):
        request(kind, "connected", "Connected=true")
    expected = [[0] * 33 for _ in range(33)]
    expected[16][16] = 2500
    pulses = [{"direction": 2, "duration_ms": 120}, {"direction": 3, "duration_ms": 121}]
    for index, pulse in enumerate(pulses, 1):
        request("camera", "startexposure", "Duration=0.2&Light=true")
        deadline = time.monotonic() + 10
        while not request("camera", "imageready"):
            if time.monotonic() >= deadline:
                raise TimeoutError(f"Exposure {index} did not finish")
            time.sleep(0.1)
        image = request("camera", "imagearray")
        if image != expected:
            raise RuntimeError(f"Exposure {index} expected 33x33 with one 2500 ADU center, got {image}")
        request("telescope", "pulseguide", "Direction={direction}&Duration={duration_ms}".format(**pulse))
    for kind in ("camera", "telescope"):
        request(kind, "connected", "Connected=false")
    actual = [json.loads(row) for row in ledger.read_text().splitlines()]
    if actual != pulses:
        raise RuntimeError(f"Expected {pulses}, got {actual}")
    print("Two exact 33x33 frames and two accepted pulses verified")


def main(command):
    if not command:
        raise SystemExit("usage: alpha.py --check | COMMAND [ARG ...]")
    check_loopback(SERVER)
    with tempfile.TemporaryDirectory(dir=TARGET) as work:
        ledger = Path(work) / "pulses.jsonl"
        ledger.touch()
        env = dict(os.environ, BRIDGE_LEDGER=str(ledger))
        with ExitStack() as stack:
            for kind in ("camera", "telescope"):
                env["BRIDGE_" + kind.upper()] = stack.enter_context(
                    simulated_device(kind, SERVER, env)
                )
            if command == ["--check"]:
                check_scene(env, ledger)
                status = 0
            else:
                status = subprocess.run(command, cwd=ROOT, env=env, timeout=120).returncode
        print("Bridge pulse ledger", flush=True)
        print(ledger.read_text(), end="", flush=True)
        return status


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
