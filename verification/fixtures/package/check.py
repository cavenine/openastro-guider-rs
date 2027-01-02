"""Extract both trial packages and exercise a reversible switch on one port."""
import json
import shutil
import socket
import subprocess as sp
import tempfile
import time
from pathlib import Path

from oracle import ROOT, compile_c, require_assertions
from reference_build import build_fork, fork_sources
from trial_ports import RPC_BASE, port_pair

HERE = Path(__file__).resolve().parent
TARGET = ROOT / "target"


def probe(port, process=None):
    for _ in range(150):
        if process and process.poll() is not None:
            raise RuntimeError("reference exited early")
        try:
            client = socket.create_connection(("127.0.0.1", port), timeout=3)
            break
        except ConnectionRefusedError:
            time.sleep(.05)
    else:
        raise TimeoutError(port)
    with client, client.makefile("rb") as stream:
        version = json.loads(stream.readline())
        assert version["Event"] == "Version", version
        for method, expected in [("get_app_state", "Stopped"), ("get_connected", False)]:
            client.sendall(json.dumps(dict(id=1, method=method)).encode() + b"\r\n")
            while "id" not in (reply := json.loads(stream.readline())):
                pass
            assert reply["result"] == expected, reply
        return version["PHDVersion"], version.get("PHDSubver")


def legacy(binary, home, port):
    env = dict(HOME=str(home), XDG_CONFIG_HOME=str(home), XDG_DATA_HOME=str(home),
               TMPDIR=str(home), LD_PRELOAD=str(home / "local.so"), PATH="/usr/bin:/bin")
    with sp.Popen([binary, "-i", str(port - RPC_BASE)], cwd=home, env=env,
                  stdout=sp.DEVNULL) as child:
        try:
            return probe(port, child)
        finally:
            child.terminate()
            try:
                child.wait(timeout=5)
            except sp.TimeoutExpired:
                child.kill()


def trial(home, port, arch, prefix):
    root = home / arch
    deb = TARGET / f"packages/openastro-guider-rs_{arch}.deb"
    assert sp.check_output(["dpkg-deb", "-f", deb, "Architecture"], text=True).strip() == arch
    sp.check_call(["dpkg-deb", "-x", deb, root])
    unit = "openastro-guider-rs.service"
    definition = (root / "usr/lib/systemd/system" / unit).read_text()
    command = next(s.split("=", 1)[1] for s in definition.splitlines() if s.startswith("ExecStart="))
    binary = root / command.lstrip("/")
    staged = root / unit
    staged.write_text(definition.replace(command, str(binary)))
    sp.check_call(["systemd-analyze", "verify", staged])
    name = f"guider-trial-{home.parent.name}-{arch}"
    args = [*prefix, binary]
    sp.check_call(["systemd-run", "--user", "--collect", "--unit", name,
                   "-p", "KillSignal=SIGINT", "-p", "NoNewPrivileges=yes",
                   *args, "--port", str(port)])
    try:
        expected = sp.check_output(["dpkg-deb", "-f", deb, "Version"], text=True).split("~")[0]
        actual = probe(port)
        assert actual == (expected, "rs"), actual
        print(arch, actual)
    finally:
        sp.check_call(["systemctl", "--user", "stop", name])
    output = sp.check_output([*args, "--replay", "--port", "0"], timeout=15,
                             input=(HERE.parent / "session/frames.txt").read_bytes())
    rows = [json.loads(line) for line in output.splitlines()[1:]]
    expected = (HERE.parent / "session/observed.txt").read_text().splitlines()
    assert len(rows) == 6 and rows[-1]["star_lost"] is True
    for row, line in zip(rows[:-1], expected, strict=True):
        ms, *_, ra, dec = line.split()
        assert row["elapsed_ms"] == int(ms) and row["star_lost"] is False
        assert row["pulse_ms"] == [int(ra), int(dec)], row
    return rows


def main():
    require_assertions()
    qemu = shutil.which("qemu-aarch64") or TARGET / "phase8-tools/qemu/usr/bin/qemu-aarch64"
    with tempfile.TemporaryDirectory(dir=TARGET) as temp:
        base = Path(temp)
        binary = build_fork(fork_sources(base))
        home = base / "home"
        home.mkdir()
        with port_pair() as port:
            compile_c(home / "local.so", HERE / "local.c", flags=["-shared", "-fPIC"], libs=["-ldl"])
        before = legacy(binary, home, port)
        assert before[0] == "3.2.0" and before[1] != "rs", before
        print("reference", before)
        native = trial(home, port, "amd64", [])
        emulated = trial(home, port, "arm64", [qemu])
        assert native == emulated
        assert legacy(binary, home, port) == before
        print("Matching replay and successful C++ rollback")


if __name__ == "__main__":
    main()
