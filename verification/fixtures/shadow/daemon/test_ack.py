"""Exercise the reader with a pipe that stays open after a partial reply."""

import os
import unittest

from ack import expect_matches


class Responses(unittest.TestCase):
    def setUp(self):
        read, write = os.pipe()
        self.source = os.fdopen(read, "rb", buffering=0)
        self.sink = os.fdopen(write, "wb", buffering=0)
        self.addCleanup(self.source.close)
        self.addCleanup(self.sink.close)

    def test_adjacent(self):
        self.sink.write(b"matched 1\nmatched 2\n")
        expect_matches(self.source, 2)

    def test_partial(self):
        self.sink.write(b"matched ")
        with self.assertRaises(TimeoutError):
            expect_matches(self.source, 1, timeout=0.05)

    def test_wrong_order(self):
        self.sink.write(b"matched 2\n")
        with self.assertRaises(RuntimeError):
            expect_matches(self.source, 1)

    def test_closed(self):
        self.sink.close()
        with self.assertRaises(RuntimeError):
            expect_matches(self.source, 1)


if __name__ == "__main__":
    unittest.main()
