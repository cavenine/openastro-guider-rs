// Read-only mapping on stdin. Copy committed, immutable frame pairs in order.
#define SHADOW_READER
#include "probe.h"
#include <sys/stat.h>

int main(int argc, char** argv) {
    using namespace shadow_probe;
    struct stat info{};
    if ((argc != 2 && argc != 3) || fstat(0, &info) || info.st_size != sizeof(Storage)
        || (fcntl(0, F_GETFL) & O_ACCMODE) != O_RDONLY) return 1;
    FILE* archive = argc == 3 ? std::fopen(argv[2], "wbx") : nullptr;
    if (argc == 3 && !archive) return 7;
    unsigned count = std::atoi(argv[1]);
    if (!count || count > 24) return 2;
    const void* addr = mmap(nullptr, sizeof(Storage), PROT_READ, MAP_SHARED, 0, 0);
    if (addr == MAP_FAILED) return 3;
    const auto* channel = static_cast<const Storage*>(addr);
    auto deadline = now() + 180000000000LL;
    for (unsigned i=0; i<count; ++i) {
        while (channel->published.load(std::memory_order_acquire) <= i) {
            if (now() > deadline) return 4;
            usleep(5000);
        }
        const auto& image = channel->images[i];
        const auto& move = channel->moves[i];
        if (image.frame != i+1 || move.frame != i+1 || image.width != 640 || image.height != 480) return 5;
        image_row(stdout,image);
        move_row(stdout,move);
        if (fflush(stdout)) return 6;
        if (archive) {
            image_row(archive,image);
            move_row(archive,move);
            if (fflush(archive)) return 8;
        }
    }
}
