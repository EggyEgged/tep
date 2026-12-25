// Untimed glibc / SysV x86-64 observations. Link to the unchanged kernel objects.
#include <inttypes.h>
#include <malloc.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

extern uint64_t compute(uint64_t, uint64_t, uint64_t);
static uintptr_t caller, depth;
static size_t seen, last;
static struct mallinfo2 holes;

void observe(const uint8_t *data, size_t n) {
    __asm__ volatile("" : : "r"(data), "r"(n) : "memory");
    // With a frame pointer, frame + saved rbp + return pc is the caller's
    // stack pointer immediately before its call to observe.
    depth = caller - ((uintptr_t)__builtin_frame_address(0) + 16);
    if (++seen == last && last > 1) holes = mallinfo2();
}

int main(int argc, char **argv) {
    if (argc != 5) return 2;
    size_t id = strtoul(argv[1], NULL, 10), n = strtoul(argv[2], NULL, 10);
    uint64_t seed = strtoull(argv[3], NULL, 10), expected = strtoull(argv[4], NULL, 10);
    last = id == 29 ? 1 : n + (n + 1) / 2;
    __asm__ volatile("mov %%rsp, %0" : "=r"(caller) : : "memory");
    if (compute(id, n, seed) != expected || seen != last || depth > 1048576) return 1;
    if (id == 29) {
        printf("{\"observer_depth_bytes\":%zu}\n", (size_t)depth);
    } else {
        if (holes.fordblks < holes.keepcost) return 1;
        printf("{\"arena_bytes\":%zu,\"non_top_free_bytes\":%zu,\"free_chunks\":%zu}\n",
               holes.arena, holes.fordblks - holes.keepcost, holes.ordblks);
    }
}
