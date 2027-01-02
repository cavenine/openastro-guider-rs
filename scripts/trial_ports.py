"""PHD2 maps instance 1 to RPC 4400 and preview HTTP 8080."""

import socket
from contextlib import contextmanager

RPC_BASE = 4399
HTTP_OFFSET = 3680


@contextmanager
def port_pair():
    """Reserve both loopback ports together while selecting any additional ports."""
    with socket.socket() as rpc, socket.socket() as http:
        rpc.bind(("127.0.0.1", 0))
        port = rpc.getsockname()[1]
        http.bind(("127.0.0.1", port + HTTP_OFFSET))
        yield port
