// Synthetic Linux x86-64 trial only. The caller supplies three dedicated
// anonymous pipes and a static observer. Never inherit equipment handles.
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <seccomp.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <unistd.h>

int main(int argc, char **argv) {
    if (argc != 2 && argc != 3) return 2;
    if (close_range(3, UINT_MAX, 0))
        return 2;
    for (int fd = 0; fd < 3; ++fd) {
        struct stat s;
        if (fstat(fd, &s) || !S_ISFIFO(s.st_mode))
            return 3;
    }
    scmp_filter_ctx filter = seccomp_init(SCMP_ACT_ERRNO(EPERM));
    if (!filter)
        return 4;
    const int allowed[] = {
        SCMP_SYS(read), SCMP_SYS(write), SCMP_SYS(poll), SCMP_SYS(execve),
        SCMP_SYS(mmap), SCMP_SYS(munmap), SCMP_SYS(mprotect), SCMP_SYS(brk),
        SCMP_SYS(arch_prctl), SCMP_SYS(set_tid_address), SCMP_SYS(futex),
        SCMP_SYS(rt_sigaction), SCMP_SYS(rt_sigprocmask), SCMP_SYS(rt_sigreturn),
        SCMP_SYS(sigaltstack), SCMP_SYS(clock_gettime), SCMP_SYS(exit_group), SCMP_SYS(exit)
    };
    for (unsigned i = 0; i < sizeof(allowed)/sizeof(*allowed); ++i)
        if (seccomp_rule_add(filter, SCMP_ACT_ALLOW, allowed[i], 0))
            return 5;
    if (seccomp_load(filter))
        return 6;
    if (socket(AF_INET, SOCK_STREAM, 0) != -1 || errno != EPERM)
        return 7;
    if (open("/dev/null", O_RDONLY) != -1 || errno != EPERM)
        return 8;
    char *args[] = {argv[1], argv[2], NULL};
    char *env[] = {NULL};
    execve(argv[1], args, env);
    return 9;
}
