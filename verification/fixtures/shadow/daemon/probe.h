// Test-only. One synthetic session, one mount, one guiding worker. Main and
// worker have disjoint storage. Export only at normal exit after shutdown.
#pragma once
#include <algorithm>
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
inline Image images[24]{};
inline Move moves[24]{};
inline unsigned nimages = 0, nmoves = 0;
inline thread_local Move *current = nullptr;
inline thread_local unsigned axis = 0;

inline void sample(unsigned frame, unsigned id, unsigned w, unsigned h, const unsigned short* pixels) {
    if (nimages == 24 || !pixels || w > 640 || h > 480)
        return;
    Image& i = images[nimages++];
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
    current = &moves[nmoves++];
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
        if (axis == 1) current = nullptr;
        else axis = 1;
    }
}

inline void dump() {
    const char* path = std::getenv("SHADOW_TRIAL");
    if (!path) return;
    FILE* f = std::fopen(path, "wbx");
    if (!f) return;
    for (unsigned n = 0; n < nimages; ++n) {
        const Image& i = images[n];
        std::fprintf(f, "F %u %u %u %u %lld %lld\n", i.frame, i.id, i.width, i.height, i.ready, i.copied);
        std::fwrite(i.pixels, sizeof(unsigned short), i.width*i.height, f);
    }
    for (unsigned n = 0; n < nmoves; ++n) {
        const Move& m = moves[n];
        std::fprintf(f,"M %u %lld %.17g %.17g %.17g %.17g %.17g %.17g",
                     m.frame, m.start, m.guide_x, m.guide_y, m.angle_x, m.angle_y, m.rate_x, m.rate_y);
        std::fprintf(f," %.17g %.17g %.17g %.17g %.17g %.17g",m.sx,m.sy,m.dx,m.dy,m.mx,m.my);
        for (int a : {0,1})
            std::fprintf(f," %d %d %lld %lld %d",m.requested[a],m.limited[a],m.dispatched[a],m.finished[a],m.result[a]);
        std::fputc('\n', f);
    }
    std::fclose(f);
}
inline int registered = std::atexit(dump);
}
