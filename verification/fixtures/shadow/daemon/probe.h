// Test-only. One synthetic session, one mount, one guiding worker. Main and
// worker have disjoint storage. Only complete pairs are published.
#pragma once
#include <algorithm>
#include <atomic>
#include <fcntl.h>
#include <new>
#include <sys/mman.h>
#include <unistd.h>
#include <chrono>
#include <cstdio>
#include <cstdlib>

namespace shadow_probe {
using Tick = long long;
inline Tick now() {
    return std::chrono::duration_cast<std::chrono::nanoseconds>(
        std::chrono::steady_clock::now().time_since_epoch()).count();
}
struct Image {
    unsigned frame, id, width, height;
    Tick ready, copied;
    unsigned short pixels[640 * 480];
};
struct Move {
    unsigned frame;
    Tick start, dispatched[2], finished[2];
    double guide_x, guide_y, sx, sy, dx, dy, mx, my, angle_x, angle_y, rate_x, rate_y;
    int requested[2], limited[2], result[2];
};
struct Storage {
    std::atomic<unsigned> published{0};
    Image images[24]{};
    Move moves[24]{};
};
static_assert(std::atomic<unsigned>::is_always_lock_free);

#ifndef SHADOW_READER
inline Storage* allocate() {
    const char* path = std::getenv("SHADOW_CHANNEL");
    if (!path) return new Storage{};
    int fd = open(path, O_RDWR|O_CREAT|O_EXCL|O_CLOEXEC, 0600);
    if (fd < 0 || posix_fallocate(fd, 0, sizeof(Storage))) std::abort();
    void* map = mmap(nullptr, sizeof(Storage), PROT_READ|PROT_WRITE, MAP_SHARED, fd, 0);
    close(fd);
    if (map == MAP_FAILED) std::abort();
    return new(map) Storage{};
}
inline Storage* store = allocate();
inline unsigned nimages = 0, nmoves = 0;
inline thread_local Move *current = nullptr;
inline thread_local unsigned axis = 0;

inline void sample(unsigned frame, unsigned id, unsigned w, unsigned h, const unsigned short* pixels) {
    if (nimages == 24 || !pixels || w > 640 || h > 480)
        return;
    Image& i = store->images[nimages++];
    i.ready = now();
    i.frame = frame;
    i.id = id;
    i.width = w;
    i.height = h;
    std::copy_n(pixels, w*h, i.pixels);
    i.copied = now();
}

inline void begin(unsigned frame, double x, double y, double ax, double ay, double rx, double ry,
                  int ra, int dec) {
    current = nullptr;
    if (nmoves == 24)
        return;
    current = &store->moves[nmoves++];
    axis = 0;
    current->frame = frame;
    current->guide_x = x;
    current->guide_y = y;
    current->angle_x = ax;
    current->angle_y = ay;
    current->rate_x = rx;
    current->rate_y = ry;
    current->requested[0] = ra;
    current->requested[1] = dec;
    current->start = now();
}
inline void dispatch(int ms) {
    if (current) {
        current->limited[axis] = ms;
        current->dispatched[axis] = now();
    }
}
inline void finish(int result) {
    if (current) {
        current->finished[axis] = now();
        current->result[axis] = result;
        if (axis == 1) {
            // A move follows the corresponding image on this single-worker run.
            // Never wait for a reader. Slots are immutable after publication.
            store->published.store(nmoves, std::memory_order_release);
            current = nullptr;
        } else axis = 1;
    }
}

#endif

inline void image_row(FILE* f, const Image& i) {
    std::fprintf(f, "F %u %u %u %u %lld %lld\n", i.frame, i.id, i.width, i.height, i.ready, i.copied);
    std::fwrite(i.pixels, sizeof(unsigned short), i.width*i.height, f);
}
inline void move_row(FILE* f, const Move& m) {
        std::fprintf(f,"M %u %lld %.17g %.17g %.17g %.17g %.17g %.17g",
                     m.frame, m.start, m.guide_x, m.guide_y, m.angle_x, m.angle_y, m.rate_x, m.rate_y);
        std::fprintf(f," %.17g %.17g %.17g %.17g %.17g %.17g",m.sx,m.sy,m.dx,m.dy,m.mx,m.my);
        for (int a : {0,1})
            std::fprintf(f," %d %d %lld %lld %d",m.requested[a],m.limited[a],m.dispatched[a],m.finished[a],m.result[a]);
    std::fputc('\n', f);
}

#ifndef SHADOW_READER
inline void dump() {
    const char* path = std::getenv("SHADOW_TRIAL");
    if (!path) return;
    FILE* f = std::fopen(path, "wbx");
    if (!f) return;
    for (unsigned n = 0; n < nimages; ++n) image_row(f,store->images[n]);
    for (unsigned n = 0; n < nmoves; ++n) move_row(f,store->moves[n]);
    std::fclose(f);
}
inline int registered = std::atexit(dump);
#endif
}
