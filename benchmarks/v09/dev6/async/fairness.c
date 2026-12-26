// Observe queueing separately from the uninstrumented application. Every
// timestamp is taken on this machine's monotonic clock.
#include "host.c"
#include <assert.h>

typedef struct {
    unsigned turns, round;
    uint64_t initial, last, max_gap, latency;
    TepAsyncFuture join;
    _Atomic int dropped;
} Record;

typedef struct {
    Record *jobs;
    size_t n, completed;
} Batch;

static uint64_t ns(clockid_t id) {
    struct timespec t;
    assert(!clock_gettime(id, &t));
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

static void drop_job(void *state) {
    Record *job = state;
    assert(!atomic_exchange(&job->dropped, 1));
}

static uint8_t run_job(void *state, void *cx, void *out) {
    (void)out;
    Record *job = state;
    uint64_t now = ns(CLOCK_MONOTONIC);
    uint64_t gap = now - job->last;
    if (job->max_gap < gap) job->max_gap = gap;
    job->last = now;
    if (job->round++ < job->turns) return tep_rt_async_yield(cx);
    job->latency = now - job->initial;
    return 1;
}

static const void *const worker[] = {(const void *)drop_job, (const void *)run_job};

static uint8_t run_batch(void *state, void *cx, void *out) {
    (void)out;
    Batch *b = state;
    while (b->completed < b->n) {
        TepAsyncFuture *f = &b->jobs[b->completed].join;
        if (!tep_async_future_poll(f, cx, NULL)) return 0;
        tep_async_future_drop(f);
        b->completed++;
    }
    return 1;
}

static void drop_batch(void *state) {
    Batch *b = state;
    assert(b->completed == b->n);
}
static const void *const root[] = {(const void *)drop_batch, (const void *)run_batch};

static long rss_kib(void) {
    FILE *f = fopen("/proc/self/statm", "r");
    long resident;
    assert(f && fscanf(f, "%*d %ld", &resident) == 1);
    fclose(f);
    return resident * sysconf(_SC_PAGESIZE) / 1024;
}

int main(int argc, char **argv) {
    assert(argc == 4);
    size_t n = strtoul(argv[1], NULL, 10), rounds = strtoul(argv[2], NULL, 10);
    size_t workers = strtoul(argv[3], NULL, 10);
    assert(n && n <= 16384 && rounds && workers <= 64);
    TepAsyncRuntime *rt = workers ? tep_rt_async_rt_multi_thread(workers)
                                  : tep_rt_async_rt_current_thread();
    long before = rss_kib(), warm = 0;
    uint64_t total = 0, cpu = 0;
    for (size_t r = 0; r < rounds; r++) {
        Batch batch = {calloc(n, sizeof(Record)), n, 0};
        assert(batch.jobs);
        uint64_t start = ns(CLOCK_MONOTONIC), process = ns(CLOCK_PROCESS_CPUTIME_ID);
        for (size_t i = 0; i < n; i++) {
            Record *job = &batch.jobs[i];
            job->turns = i % 8 + 1;
            job->initial = job->last = ns(CLOCK_MONOTONIC);
            void *t = tep_rt_async_spawn(rt, job, worker, 0, 1, NULL);
            tep_rt_async_task_join_new(t, 0, &job->join);
        }
        tep_rt_async_rt_block_on(rt, &batch, root, NULL);
        cpu += ns(CLOCK_PROCESS_CPUTIME_ID) - process;
        total += ns(CLOCK_MONOTONIC) - start;
        for (size_t i = 0; i < n; i++) {
            Record *job = &batch.jobs[i];
            assert(atomic_load(&job->dropped) && job->round == job->turns + 1);
            if (r + 1 == rounds) {
                printf("%llu %llu\n", (unsigned long long)job->latency,
                       (unsigned long long)job->max_gap);
            }
        }
        free(batch.jobs);
        if (!r) warm = rss_kib();
    }
    long retained = rss_kib();
    uint64_t start = ns(CLOCK_PROCESS_CPUTIME_ID);
    struct timespec wait = {.tv_nsec=50000000};
    assert(!nanosleep(&wait, NULL));
    uint64_t idle = ns(CLOCK_PROCESS_CPUTIME_ID) - start;
    tep_rt_async_rt_drop(rt);
    printf("%llu %llu %llu %ld %ld %ld %ld\n", (unsigned long long)total,
           (unsigned long long)cpu, (unsigned long long)idle, before, warm, retained, rss_kib());
}
