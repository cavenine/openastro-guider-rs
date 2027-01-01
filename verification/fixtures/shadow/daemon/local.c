// Reuse the wildcard bind guard. Permit exactly the ephemeral fake endpoint.
#define connect deny_connect
#include "../../package/local.c"
#undef connect
#include <stdlib.h>
int connect(int fd, const struct sockaddr *addr, socklen_t len) {
    const char *port = getenv("TRIAL_FAKE_PORT");
    if (port && addr && addr->sa_family == AF_INET && len == sizeof(struct sockaddr_in)) {
        struct sockaddr_in *a = (struct sockaddr_in *)addr;
        if (ntohl(a->sin_addr.s_addr) == INADDR_LOOPBACK && ntohs(a->sin_port) == atoi(port)) {
            int (*real_connect)(int, const struct sockaddr *, socklen_t) = dlsym(RTLD_NEXT, "connect");
            return real_connect(fd, addr, len);
        }
    }
    errno = EACCES;
    return -1;
}
