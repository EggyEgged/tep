// Link with host.c. Cover small capture, over-aligned fallback, failure
// before publication, and both sides of the worker/handle drop race.
#include <assert.h>
#include <errno.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef void (*drop_fn)(void *);
void *tep_rt_pool_new(size_t);
void tep_rt_pool_drop(void *);
void tep_rt_pool_shutdown(void *);
int tep_rt_pool_submit(void *, void (*)(void *, void *), const void *, size_t,
                       size_t, drop_fn, size_t, size_t, drop_fn, void **);
void tep_rt_pool_task_join(void *, void *);
void tep_rt_pool_task_drop(void *);

static atomic_int drops;
static void release(void *p) {
    assert(*(uint64_t *)p == 43);
    atomic_fetch_add(&drops, 1);
}
static void small(void *env, void *out) {
    assert(!((uintptr_t)env % _Alignof(uint64_t)));
    assert(!((uintptr_t)out % _Alignof(uint64_t)));
    uint64_t x;
    memcpy(&x, env, sizeof x);
    *(uint64_t *)out = x + 1;
}
static void large(void *env, void *out) {
    assert(!((uintptr_t)env % 64) && !((uintptr_t)out % 64));
    memcpy(out, env, 64);
}
static void empty(void *env, void *out) { assert(env && out); }

int main(void) {
    void *pool = tep_rt_pool_new(2), *h;
    assert(pool);
    uint64_t input[8] = {42, 1, 2, 3, 4, 5, 6, 7}, result[8];
    for (int i = 0; i < 512; i++) {
        assert(!tep_rt_pool_submit(pool, small, input, 8, 8, NULL, 8, 8, release, &h));
        if (i & 1) tep_rt_pool_task_drop(h);
        else {
            tep_rt_pool_task_join(h, result);
            assert(result[0] == 43);
        }
    }
    assert(!tep_rt_pool_submit(pool, large, input, 64, 64, NULL, 64, 64, NULL, &h));
    tep_rt_pool_task_join(h, result);
    assert(!memcmp(input, result, 64));
    assert(!tep_rt_pool_submit(pool, empty, NULL, 0, 1, NULL, 0, 1, NULL, &h));
    tep_rt_pool_task_join(h, NULL);
    assert(tep_rt_pool_submit(pool, small, input, 8, 8, NULL, SIZE_MAX, 8, NULL, &h) == ENOMEM && !h);
    tep_rt_pool_shutdown(pool);
    assert(tep_rt_pool_submit(pool, small, input, 8, 8, NULL, 8, 8, release, &h) == ESHUTDOWN && !h);
    tep_rt_pool_drop(pool);
    assert(drops == 256);
}
