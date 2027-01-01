// Report values from the pinned consumer, including excluded guide entries.
#include "logparser.h"
#include <iomanip>

int main()
{
    GuideLog log;
    if (!LogParser().Parse(std::cin, log) || log.is_debug_log || log.sections.size() != 1 ||
        log.sessions.size() != 1 || !log.sessions.front().starts.IsValid()) {
        std::cerr << "LOG-001 expected one dated guiding session\n";
        return 1;
    }
    const auto& session = log.sessions.front();
    std::cout << std::setprecision(10);
    for (const auto& e : session.entries) {
        std::cout << e.frame << ' ' << e.dt << ' ' << (e.mount == MOUNT) << ' '
                  << e.guiding << ' ' << e.included << ' ' << e.dx << ' ' << e.dy << ' '
                  << e.raraw << ' ' << e.decraw << ' ' << e.raguide << ' ' << e.decguide
                  << ' ' << e.radur << ' ' << e.decdur << ' ' << e.mass << ' ' << e.snr << ' ' << e.err
                  << ' ' << std::quoted(e.info) << '\n';
    }
}
