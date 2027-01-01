"""Run the Rust integration case against three isolated AlpacaBridge test processes."""

import json
import os
import shutil
import subprocess
import tempfile
import time
from contextlib import ExitStack, contextmanager
from http.client import HTTPConnection
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
TARGET = ROOT / "target"
SERVER = TARGET / "bridge-probe" / "fake_conformu_server"


@contextmanager
def simulated_device(kind, server=SERVER, env=None):
    with tempfile.TemporaryDirectory(dir=TARGET) as work:
        log = Path(work) / "server.log"
        # Bridge requires a positive port. The linked wrapper binds port zero instead.
        with log.open("wb") as output:
            proc = subprocess.Popen(
                [server, "1", "remotealpaca", kind, "fake_http_client.h"],
                cwd=work, env=env, stdout=output, stderr=subprocess.STDOUT,
            )
        try:
            deadline = time.monotonic() + 10
            while proc.poll() is None and time.monotonic() < deadline:
                for line in log.read_text().splitlines():
                    if line.startswith("LOOPBACK_PORT="):
                        port = int(line.split("=")[1])
                        register(kind, port)
                        yield str(port)
                        if proc.poll() is not None:
                            raise RuntimeError(f"{kind} server stopped early")
                        return
                time.sleep(0.05)
            raise RuntimeError(f"{kind} did not listen\n{log.read_text()}")
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
                raise


def register(kind, port):
    client = HTTPConnection("127.0.0.1", port, timeout=5)
    try:
        body = {"vendor": "remotealpaca-fake", "deviceType": kind, "deviceNumber": 0}
        client.request("POST", "/management/v1/configuredevice", json.dumps(body),
                       {"Content-Type": "application/json"})
        response = client.getresponse()
        data = json.load(response)
        if response.status != 200 or data.get("ErrorNumber") != 0:
            raise RuntimeError(f"{kind} registration failed: {data}")
    finally:
        client.close()


def check_loopback(server):
    symbols = subprocess.check_output(["nm", server], text=True).splitlines()
    for symbol in ("__wrap_bind", "__wrap_listen"):
        if not any(line.endswith(" T " + symbol) for line in symbols):
            raise RuntimeError("Refusing to launch an unrestricted server")


def main():
    check_loopback(SERVER)
    with ExitStack() as stack:
        env = os.environ.copy()
        if not shutil.which("cargo"):
            env["PATH"] += os.pathsep + str(Path.home() / ".cargo/bin")
        env["CARGO_NET_OFFLINE"] = "true"
        for kind in ("camera", "telescope", "rotator"):
            env["BRIDGE_" + kind.upper()] = stack.enter_context(simulated_device(kind))
        result = subprocess.run(
            ["cargo", "test", "--locked", "-p", "guider-alpaca", "--test", "bridge",
             "--", "--ignored", "--nocapture", "--exact", "bridge"],
            cwd=ROOT, env=env, timeout=120, stdout=subprocess.PIPE, text=True,
        )
        print(result.stdout, end="")
        result.check_returncode()
        if "test result: ok. 1 passed;" not in result.stdout:
            raise RuntimeError("Expected one passing Bridge integration test")


if __name__ == "__main__":
    main()
