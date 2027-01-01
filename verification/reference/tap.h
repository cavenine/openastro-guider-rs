#pragma once
#include <array>
#include <atomic>
#include <cstdint>

// SHADOW-001. A single producer and a single optional reader. No pointers to
// the camera buffer, mutable guider state or actuators cross this boundary.
struct Observation {
    unsigned number;
    int ready_ms;
    std::array<unsigned short, 33 * 33> pixels;
    bool found;
    double x, y;
    int west_ms, south_ms, requested_ra, requested_dec;
};

class Tap {
    static_assert(std::atomic<unsigned>::is_always_lock_free);
    std::array<Observation, 9> rows{};
    std::atomic<unsigned> head{0}, tail{0};
public:
    // Only the producer calls offer. Drop the new sample if the reader stalls.
    bool offer(const Observation& row) noexcept {
        unsigned index = head.load(std::memory_order_relaxed);
        unsigned next = (index + 1) % rows.size();
        if (next == tail.load(std::memory_order_acquire))
            return false;
        rows[index] = row;
        head.store(next, std::memory_order_release);
        return true;
    }

    bool take(Observation& row) noexcept {
        unsigned index = tail.load(std::memory_order_relaxed);
        if (index == head.load(std::memory_order_acquire))
            return false;
        row = rows[index];
        tail.store((index + 1) % rows.size(), std::memory_order_release);
        return true;
    }
};
