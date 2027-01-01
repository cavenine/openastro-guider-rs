// Only linked into the test server. Refuse IPv6 so Bridge takes its IPv4 fallback.
#include <arpa/inet.h>
#include <cerrno>
#include <cstdio>
#include <cstdlib>
#include <sys/socket.h>

extern "C" int __real_bind(int, const sockaddr*, socklen_t);
extern "C" int __real_listen(int, int);

extern "C" int __wrap_bind(int fd, const sockaddr* addr, socklen_t size) {
    if (addr->sa_family != AF_INET || size != sizeof(sockaddr_in)) {
        errno = EAFNOSUPPORT;
        return -1;
    }
    sockaddr_in local{};
    local.sin_family = AF_INET;
    local.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    return __real_bind(fd, reinterpret_cast<const sockaddr*>(&local), sizeof(local));
}

extern "C" int __wrap_listen(int fd, int backlog) {
    sockaddr_in local{};
    socklen_t size = sizeof(local);
    if (getsockname(fd, reinterpret_cast<sockaddr*>(&local), &size) != 0 ||
        size != sizeof(local) || local.sin_family != AF_INET ||
        local.sin_addr.s_addr != htonl(INADDR_LOOPBACK) || local.sin_port == 0)
        std::abort();
    int result = __real_listen(fd, backlog);
    if (result == 0) {
        std::printf("LOOPBACK_PORT=%u\n", static_cast<unsigned>(ntohs(local.sin_port)));
        std::fflush(stdout);
    }
    return result;
}
