"""Self-test the Linux/glibc wrapper using the same link flags as the suite."""
from pathlib import Path
import subprocess
import tempfile

from study import heap_link, census

source = r'''
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
uint64_t probe(uint64_t a, uint64_t b, uint64_t seed) {
    uint8_t *p = malloc(73);
    uint8_t *q = calloc(2, 64);
    void *r;
    if (!p || !q || posix_memalign(&r, 64, 512)) abort();
    p = realloc(p, 147);
    if (!p) abort();
    memcpy(p, q, 128);
    memmove(p + 1, p, 85);
    free(q);
    free(r);
    free(p);
    return a + b + seed;
}
'''
with tempfile.TemporaryDirectory() as lab:
    path = Path(lab)
    subprocess.run(['clang', '-O2', '-fno-builtin', '-c', '-x', 'c', '-', '-o', 'kernel.o'],
                   cwd=lab, input=source.encode(), check=True)
    heap_link(path, 'probe', 'clang')
    for rounds in [1, 256]:
        h = census(path, 1, 2, 3, 6, rounds)
        assert h['calls'] == rounds*4 and h['bytes'] == rounds*860
        assert h['peak_live'] == 787 and h['peak_usable'] >= 787
        assert h['retained_live'] == h['unknown_frees'] == 0
        assert h['reallocations'] == rounds and h['copy_calls_bytes'] == rounds*213
    print('Heap census passed initial and repeated traces')
