// Isolated C++ oracle for the simulated mount in tests/run.rs.
#include "calibration_run.h"
#include <iostream>
#include <iomanip>
using namespace calibration_run;

struct Mount : Probe, Sink {
    int west = 0, north = 0;
    bool stuck = false;
    bool Coordinates(double*, double*) override { return false; }
    bool GuideRates(double*, double*) override { return false; }
    bool CanPulseGuide() override { return true; }
    void Emit(const Effect& e) override {
        if (e.kind != Effect::Move) return;
        std::cout << " " << "NSEW"[int(e.dir)] << e.ms;
        switch (e.dir) {
            case Dir::West: west += e.ms; break;
            case Dir::East: west -= e.ms; break;
            case Dir::North: if (!stuck) north += e.ms; break;
            case Dir::South: north -= e.ms; break;
        }
    }
};

int main() {
    std::cout << std::setprecision(17);
    for (int scenario = 0; scenario < 6; ++scenario) {
        Settings s;
        s.stepMs = 500;
        s.distancePx = 16;
        s.fastRecenter = scenario != 2;
        s.assumeOrthogonal = scenario == 3;
        Mount m;
        m.stuck = scenario == 4;
        CalibrationRun run;
        run.Begin(Pt::At(100,80), std::nullopt);
        std::cout << scenario;
        for (int i=0; i<200; ++i) {
            Frame frame;
            frame.number = i;
            frame.timeMs = 2000*i;
            double drift = scenario == 0 ? 0 : 0.00005*frame.timeMs;
            frame.star = Pt::At(100 - 0.004*m.west + 0.0005*m.north + drift,
                               80 + (scenario == 1 ? -0.004 : 0.004)*m.north - drift);
            if (scenario == 5) frame.star = Pt::At(100,80);
            auto r = run.OnFrame(frame,s,m,m);
            if (r.outcome == Outcome::Failed) {
                std::cout << " fail " << int(r.fail) << "\n";
                break;
            }
            if (r.outcome == Outcome::Complete) {
                auto a=run.measured();
                std::cout << " ok " << a.xAngle << ' ' << a.yAngle << ' ' << a.xRate << ' ' << a.yRate << "\n";
                break;
            }
            if (i == 199) return 1;
        }
    }
}
