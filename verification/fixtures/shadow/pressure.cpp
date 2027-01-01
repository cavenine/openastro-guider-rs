// A frozen consumer cannot hold the producer, even while it owns a row.
#include "tap.h"
#include <cassert>
#include <thread>
#include <iostream>

int main() {
    Tap tap;
    Observation sample{}, received{};
    assert(!tap.take(received));
    for (unsigned n = 1; n <= 100000; ++n) {
        sample.number = n;
        bool ok = tap.offer(sample);
        assert(ok == (n <= 8));
    }
    for (unsigned n = 1; n <= 8; ++n) {
        assert(tap.take(received));
        assert(received.number == n);
    }
    assert(!tap.take(received));
    std::atomic<bool> done{false};
    unsigned accepted = 0, count = 0, last = 0;
    std::thread consumer([&] {
        for (;;) {
            bool finished = done.load();
            if (tap.take(received)) {
                assert(received.number > last);
                for (auto pixel : received.pixels)
                    assert(pixel == (received.number & 65535));
                last = received.number;
                ++count;
            } else if (finished) {
                return;
            }
        }
    });
    for (unsigned n = 1; n <= 100000; ++n) {
        sample.number = n;
        sample.pixels.fill(n & 65535);
        accepted += tap.offer(sample);
    }
    done = true;
    consumer.join();
    assert(accepted == count && count >= 8);
    std::cout << "SHADOW-001 frozen 99992 drops, concurrent " << count << " intact rows\n";
}
