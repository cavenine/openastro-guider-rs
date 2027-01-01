#pragma once
#include "tap.h"
#include <iostream>
#include <cstdlib>

// Consumer for the six-frame synthetic case only. No formatting or I/O runs
// during the guiding loop. The two serial completion times are simulated.
inline void export_shadow(Tap& tap) {
    std::cout << R"({"format":"shadow-1","profile":"SESSION-001","frames":6,"size":[33,33],"lock":[16,16],"exposure_ms":1000,"angle_rad":[0,1.5707963267948966],"px_per_ms":[0.004,0.005],"limits_ms":[300,250]})" << '\n';
    Observation row;
    while (tap.take(row)) {
        std::cout << R"({"frame":)" << row.number << R"(,"ready_ms":)" << row.ready_ms << R"(,"centroid":)";
        if (row.found)
            std::cout << '[' << row.x << ',' << row.y << ']';
        else
            std::cout << "null";
        std::cout << R"(,"requested_ms":[)" << row.requested_ra << "," << row.requested_dec << "]";
        std::cout << R"(,"pulse_ms":[)" << row.west_ms << ',' << row.south_ms << R"(],"complete_ms":[)";
        int t = row.ready_ms;
        bool first = true;
        for (int duration : {row.west_ms, row.south_ms}) {
            if (!first) std::cout << ",";
            first = false;
            if (duration) {
                t += std::abs(duration);
                std::cout << t;
            } else {
                std::cout << "null";
            }
        }
        std::cout << R"(],"pixels":[)";
        for (size_t i = 0; i < row.pixels.size(); ++i)
            std::cout << (i ? "," : "") << row.pixels[i];
        std::cout << "]}\n";
    }
    std::cout << "{\"end\":6}\n";
}
