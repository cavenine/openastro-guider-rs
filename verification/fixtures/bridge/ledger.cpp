#include <cstdlib>
#include <fstream>

void record_pulse(int direction, long duration_ms) {
    const char* path = std::getenv("BRIDGE_LEDGER");
    if (!path) std::abort();
    std::ofstream ledger(path, std::ios::app);
    ledger << "{\"direction\":" << direction << ",\"duration_ms\":" << duration_ms << "}\n";
    ledger.close();
    if (!ledger) std::abort();
}
