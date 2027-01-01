"""Bound the entire response, including a stalled partial write."""

import os
import select
import time


def expect_matches(stream, count, timeout=5):
    for i in range(1, count + 1):
        expected = f"matched {i}\n".encode()
        pending = bytearray()
        deadline = time.monotonic() + timeout
        while len(pending) < len(expected):
            remaining = deadline - time.monotonic()
            if remaining <= 0 or not select.select([stream], [], [], remaining)[0]:
                raise TimeoutError(f"observer stalled on {i}")
            chunk = os.read(stream.fileno(), len(expected) - len(pending))
            pending.extend(chunk)
            if not chunk or not expected.startswith(pending):
                raise RuntimeError(f"expected {expected!r}, received {pending!r}")
