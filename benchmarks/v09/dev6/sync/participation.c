// Diagnostic only. The tested parallel_sum kernel makes one synchronous
// top-level dispatch at a time. Record the caller and other participating
// threads separately, without changing the task policy in either version.
#include <assert.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>

typedef void (*Body)(void *, size_t);
void __real_tep_rt_par_for_chunks(void *, size_t, void *, Body);
typedef struct {
    _Atomic unsigned next;
    size_t jobs[8];
    unsigned generation;
    Body fn;
    void *ctx;
} Trace;
static _Thread_local unsigned generation, slot;
static unsigned epoch;
static void record(void *p, size_t i) {
    Trace *t = p;
    if (generation != t->generation) {
        slot = atomic_fetch_add(&t->next, 1);
        assert(slot < 8);
        generation = t->generation;
    }
    t->jobs[slot]++;
    t->fn(t->ctx, i);
}
void __wrap_tep_rt_par_for_chunks(void *pool, size_t n, void *ctx, Body fn) {
    Trace t = {.next = 1, .generation = ++epoch, .fn = fn, .ctx = ctx};
    slot = 0;
    generation = t.generation;
    __real_tep_rt_par_for_chunks(pool, n, &t, record);
    size_t jobs = 0;
    for (unsigned i = 0; i < t.next; ++i) {
        jobs += t.jobs[i];
        fprintf(stderr, "%zu ", t.jobs[i]);
    }
    assert(jobs == n);
    fputc('\n', stderr);
}
