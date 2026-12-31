#include "phd.h"
#include "guide_algorithm_kernels.h"
#include "guiding_assistant_math.h"
#include <iomanip>
#include <iostream>

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    const std::string mode = argv[1];
    std::cout << std::setprecision(std::numeric_limits<double>::max_digits10);
    if (mode == "hysteresis") {
        using namespace guide_algorithm_kernels;
        HysteresisParams params;
        if (!(std::cin >> params.aggression >> params.hysteresis >> params.minMove)) return 2;
        HysteresisState state;
        for (std::string token; std::cin >> token;) {
            if (token == "reset") {
                state = {};
            } else {
                std::cout << HysteresisResult(state, params, std::stod(token)) << '\n';
            }
        }
        return 0;
    }
    if (mode == "resist") {
        using namespace guide_algorithm_kernels;
        ResistSwitchParams params;
        ResistSwitchState state;
        if (!(std::cin >> params.minMove >> params.aggression >> params.fastSwitchEnabled)) return 2;
        for (std::string token; std::cin >> token;) {
            if (token == "reset") {
                ResistSwitchReset(state);
            } else if (token == "min_px") {
                std::cin >> params.minMove;
                state.currentSide = 0;
            } else if (token == "gain") {
                std::cin >> params.aggression;
            } else if (token == "fast") {
                std::cin >> params.fastSwitchEnabled;
            } else {
                const auto step = ResistSwitchResult(state, params, std::stod(token));
                std::cout << step.result << ' ' << state.currentSide << ' '
                          << static_cast<int>(step.veto) << ' ' << step.fastSwitched << ' '
                          << step.switched;
                for (double value : state.history) std::cout << ' ' << value;
                std::cout << '\n';
            }
        }
        return 0;
    }
    if (mode != "assistant") return 2;
    ga_math::MinMoveInputs params;
    if (!(std::cin >> params.pxScale >> params.smartDefaultDecMinMove)) return 2;
    AxisStats dec;
    for (double t, value; std::cin >> t >> value;) dec.AddGuideInfo(t, value, 0);
    if (dec.GetCount() < 2) return 2;
    const auto result = ga_math::ComputeMinMoveRecs(dec, params);
    std::cout << result.dec << '\n';
}
