// SESSION-001. Compile the pinned Identity method with only the types it needs.
// The empty base holds no device. The pinned constructor receives a null mount.
#include "calibration_transform.h"
#include "guide_move_plan.h"
#include "star_find_core.h"
#include <array>
#include <cmath>
#include <chrono>
#include "shadow.h"
#include <string_view>
#include <iomanip>
#include <iostream>

struct Mount;
enum GuideAxis { GUIDE_RA, GUIDE_DEC };
enum GUIDE_ALGORITHM { GUIDE_ALGORITHM_IDENTITY };
struct GuideAlgorithm {
    GuideAlgorithm(Mount*, GuideAxis) {}
};
struct GuideAlgorithmIdentity : GuideAlgorithm {
    GuideAlgorithmIdentity(Mount*, GuideAxis);
    ~GuideAlgorithmIdentity();
    GUIDE_ALGORITHM Algorithm() const;
    void reset();
    double result(double);
};
#include "guide_algorithm_identity.cpp"

static int signed_ms(guide_move_plan::Dir dir, int ms) {
    using guide_move_plan::Dir;
    return dir == Dir::West || dir == Dir::South ? ms : -ms;
}

int main(int argc, char** argv) {
    const std::string_view mode = argc == 2 ? argv[1] : "";
    const bool simulation = mode == "--simulation";
    const bool shadow = mode == "--shadow";
    Tap tap;
    using Clock = std::chrono::steady_clock;
    using namespace guide_move_plan;
    using namespace calibration_transform;
    GuideAlgorithmIdentity ra(nullptr, GUIDE_RA), dec(nullptr, GUIDE_DEC);
    AxisPolicy policy;
    policy.maxRaMs = 300;
    policy.maxDecMs = 250;
    LimitTracker ra_limits, dec_limits;
    std::array<unsigned short, 33 * 33> pixels;
    star_find::StarImage image;
    image.width = image.height = 33;
    image.data = pixels.data();
    std::cout << std::setprecision(17);
    constexpr int schedule[] = {1000, 2000, 4000, 6000, 8000, 9000};
    for (int k = 0; k < (simulation ? 120 : 6); ++k) {
        int expected = simulation ? k : schedule[k];
        int time;
        if (!(std::cin >> time) || time != expected)
            return 1;
        for (auto& pixel : pixels)
            if (!(std::cin >> pixel))
                return 2;
        auto start = Clock::now();
        auto star = star_find::FindStar(image, 16, 16, 4, star_find::Mode::Centroid, 0, 99, 65535);
        if (simulation && !star.found) {
            auto ns = std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-start).count();
            std::cout << k << " 0 0 0 0 0 " << ns << std::endl;
            continue;
        }
        if (time == 9000) {
            if (star.found || !(std::cin >> std::ws).eof())
                return 3;
            if (shadow) {
                tap.offer({6, time, pixels, false, 0, 0, 0, 0, 0, 0});
                export_shadow(tap);
            }
            return 0;
        }
        if (star.result != star_find::Result::Ok)
            return 4;
        auto offset = CameraToMount(star.x - 16, star.y - 16, 0, YAngleError(0, std::acos(-1.) / 2)).mount;
        auto plan = PlanOffset(ra.result(offset.x), dec.result(offset.y), 0.004, 0.005);
        auto x = PlanAxis(plan.raDir, plan.raMs, ALGO_RESULT, policy, ra_limits, dec_limits);
        auto y = PlanAxis(plan.decDir, plan.decMs, ALGO_RESULT, policy, ra_limits, dec_limits);
        if (simulation || shadow) {
            int west = k ? signed_ms(plan.raDir, x.ms) : 0;
            int south = k ? signed_ms(plan.decDir, y.ms) : 0;
            if (shadow) {
                tap.offer({unsigned(k+1), time, pixels, true, star.x, star.y, west, south,
                           k ? signed_ms(plan.raDir, plan.raMs) : 0,
                           k ? signed_ms(plan.decDir, plan.decMs) : 0});
                continue;
            }
            auto ns = std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-start).count();
            std::cout << k << " 1 " << star.x - 16 << ' ' << star.y - 16 << ' '
                      << west << ' ' << south << ' ' << ns << std::endl;
            continue;
        }
        std::cout << time << ' ' << star.x << ' ' << star.y << ' ' << offset.x << ' ' << offset.y
                  << ' ' << signed_ms(plan.raDir, plan.raMs) << ' ' << signed_ms(plan.decDir, plan.decMs)
                  << ' ' << signed_ms(plan.raDir, x.ms) << ' ' << signed_ms(plan.decDir, y.ms) << '\n';
    }
}
