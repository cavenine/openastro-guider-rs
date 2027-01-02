"""HTTP-001 loopback replay with independent CFITSIO and libjpeg readers."""
from array import array
from contextlib import closing
from http.client import HTTPConnection
import json
from pathlib import Path
import re
import select
import shlex
from oracle import ROOT, compile_c
from trial_ports import HTTP_OFFSET
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
LIVE = "/api/frame.jpg"


def expect(label, expected, actual):
    if expected != actual:
        raise AssertionError(f"HTTP-001 {label} expected {expected!r}, got {actual!r}")


def get(port, path, status, etag=None):
    headers = {"If-None-Match": etag} if etag else {}
    with closing(HTTPConnection("127.0.0.1", port, timeout=3)) as client:
        client.request("GET", path, headers=headers)
        response = client.getresponse()
        body = response.read()
        expect(path, status, response.status)
        if status == 200:
            mime = "image/jpeg" if path == LIVE else "application/fits"
            expect(path, mime, response.headers["Content-Type"])
            expect(path, "no-store", response.headers["Cache-Control"])
            expect(path, str(len(body)), response.headers["Content-Length"])
        if status == 304:
            expect(path, etag, response.headers["ETag"])
            expect(path, b"", body)
        return response.headers["ETag"], body


def frames():
    rows = (HERE.parent / "session/frames.txt").read_text().splitlines()
    expect("session frame count", 6, len(rows))
    yield from rows
    pixels = [0] * (33 * 33)
    pixels[:5] = [1, 255, 256, 32767, 32768]
    for y in range(16, 24):
        pixels[y*33+8:y*33+16] = [65535] * 8
    for time_ms in (10000, 11000):
        yield " ".join(map(str, [time_ms, *pixels]))


def check_pixels(number, pixels, fits, jpeg):
    for i, (expected, actual) in enumerate(zip(pixels, fits, strict=True)):
        expect(f"frame {number} FITS ({i%33},{i//33})", expected, actual)
    expect(f"frame {number} JPEG pixel count", len(pixels), len(jpeg))
    if number <= 6:
        if max(pixels):
            expect(f"frame {number} JPEG peak index", pixels.index(max(pixels)), jpeg.index(max(jpeg)))
        else:
            expect(f"frame {number} JPEG blank maximum", 0, max(jpeg))
    else:
        # The white square occupies one aligned JPEG block. Check its position
        # using a midpoint threshold, without assuming exact lossy samples.
        for i, value in enumerate(jpeg):
            x, y = i % 33, i // 33
            if y >= 8:
                expect(f"frame {number} JPEG ({x},{y}) bright", 8 <= x < 16 and 16 <= y < 24,
                       value >= 128)


def output(process):
    if not select.select([process.stdout], [], [], 5)[0]:
        raise TimeoutError("Waiting for replay output")
    return process.stdout.readline().strip()


def probe(process, decoder):
    def decode(kind, body):
        return subprocess.check_output([decoder, kind], input=body, timeout=5)

    address = output(process)
    match = re.fullmatch(r"Listening on 127\.0\.0\.1:(\d+)", address)
    if not match:
        raise ValueError(address)
    port = int(match[1]) + HTTP_OFFSET
    get(port, LIVE, 404)
    previous = None
    for number, row in enumerate(frames(), 1):
        time_ms, *pixels = map(int, row.split())
        process.stdin.write(row + "\n")
        process.stdin.flush()
        expect(f"frame {number} time", time_ms, json.loads(output(process))["elapsed_ms"])
        tag, image = get(port, LIVE, 200, previous)
        expect(f"frame {number} ETag", f'"f{number}"', tag)
        get(port, LIVE, 304, tag)
        previous = tag
        get(port, f"/api/capture/replay-{number-1}.fits", 404)
        _, capture = get(port, f"/api/capture/replay-{number}.fits", 200)
        expect("FITS block remainder", 0, len(capture) % 2880)
        check_pixels(number, pixels, array("H", decode("fits", capture)), decode("jpeg", image))
    process.stdin.close()
    expect("daemon exit", 0, process.wait(timeout=5))
    print(f"HTTP-001 passed {number} frames, {number * 1089} FITS pixels, JPEG orientation and ETags")


def main():
    binary = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "target/debug/guider-daemon"
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as directory:
        decoder = Path(directory) / "decode"
        flags = subprocess.check_output(["pkg-config", "--cflags", "--libs", "cfitsio", "libjpeg"],
                                        text=True, timeout=5)
        compile_c(decoder, HERE / "decode.c", libs=shlex.split(flags))
        with subprocess.Popen([binary, "--replay", "--port", "0"], cwd=directory,
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as daemon:
            try:
                probe(daemon, decoder)
            finally:
                if daemon.poll() is None:
                    daemon.kill()


if __name__ == "__main__":
    main()
