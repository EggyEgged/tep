// Native Linux white-box races. Compile with -pthread -Wl,--wrap=calloc.
#include "../../runtime/host.c"
#include <assert.h>

static _Atomic int fail_growth;
void *__real_calloc(size_t count, size_t size);
void *__wrap_calloc(size_t count, size_t size) {
    if (count == 4 * TEP_ASYNC_FD_BUCKETS && size == sizeof(TepAsyncFdEntry *) &&
        atomic_load(&fail_growth)) {
        errno = ENOMEM;
        return NULL;
    }
    return __real_calloc(count, size);
}

static void index_fallback(void) {
    TepAsyncRuntime *rt = tep_rt_async_rt_current_thread();
    tep_async_set_current_rt(rt);
    uint64_t tokens[512];
    atomic_store(&fail_growth, 1);
    // Simulate registration without a live socket. Saturate one hash bucket.
    for (int i = 0; i < 512; i++) {
        TepAsyncFdEntry *e = tep_async_fd_get_or_create_locked(rt, 64 * i);
        assert(e);
        tokens[i] = e->token;
    }
    assert(rt->fd_bucket_count == TEP_ASYNC_FD_BUCKETS);
    atomic_store(&fail_growth, 0);
    assert(tep_async_fd_get_or_create_locked(rt, 1));
    assert(rt->fd_bucket_count > TEP_ASYNC_FD_BUCKETS);
    for (int i = 0; i < 512; i++) {
        assert(tep_async_fd_find_by_token_locked(rt, tokens[i])->fd == 64 * i);
        assert(!tep_rt_async_reactor_deregister_fd(64 * i));
        assert(!tep_async_fd_find_by_token_locked(rt, tokens[i]));
    }
    assert(!tep_rt_async_reactor_deregister_fd(1));
    assert(!rt->fd_count && !rt->fd_buckets);
    assert(tep_async_fd_get_or_create_locked(rt, 1));
    tep_async_set_current_rt(NULL);
    tep_rt_async_rt_drop(rt); // shutdown also drains a live index
}

typedef struct {
    unsigned polls, expected;
    _Atomic unsigned drops, consumed;
    _Atomic int in_poll;
} Job;

static void frame_drop(void *raw) {
    Job *j = raw;
    assert(!atomic_load(&j->in_poll));
    assert(!atomic_fetch_add(&j->drops, 1));
}

static void output_drop(void *raw) {
    Job *j = *(Job **)raw;
    assert(atomic_load(&j->drops) == 1);
    assert(!atomic_fetch_add(&j->consumed, 1));
}

static uint8_t poll_job(void *state, void *cx, void *out) {
    Job *j = state;
    assert(!atomic_exchange(&j->in_poll, 1));
    assert(!atomic_load(&j->drops));
    int ready = ++j->polls == j->expected;
    if (ready) *(Job **)out = j;
    else {
        assert(!tep_rt_async_yield(cx));
        assert(!tep_rt_async_yield(cx)); // duplicate self-wake
    }
    atomic_store(&j->in_poll, 0);
    return ready;
}

static const void *const vtable[] = {(const void *)frame_drop, (const void *)poll_job};

enum { JOBS = 257 };
static void task_races(unsigned threads) {
    Job jobs[JOBS] = {0};
    TepAsyncTask *tasks[JOBS];
    TepAsyncRuntime *rt = tep_rt_async_rt_multi_thread(threads);
    for (unsigned i = 0; i < JOBS; i++) {
        jobs[i].expected = 1 + i * 937 % 17;
        tasks[i] = tep_rt_async_spawn(rt, jobs+i, vtable, sizeof(Job *), _Alignof(Job *), output_drop);
    }
    for (unsigned i = 0; i < JOBS; i++) {
        TepAsyncTask *t = tasks[i];
        for (int j = 0; j < 5; j++) tep_rt_async_waker_wake(&t->waker);
        if (i % 3 == 0) {
            tep_rt_async_task_cancel(t);
            tep_rt_async_task_cancel(t);
            tep_rt_async_task_detach_drop(t);
        } else {
            TepAsyncFuture join;
            tep_rt_async_task_join_new(t, sizeof(Job *), &join);
            if (i % 3 == 1) {
                Job *out;
                tep_rt_async_rt_block_on(rt, join.state, join.vtable, &out);
                assert(out == jobs+i && out->polls == out->expected);
                output_drop(&out);
            } else {
                tep_async_future_drop(&join);
            }
        }
    }
    tep_rt_async_rt_shutdown(rt);
    tep_rt_async_rt_shutdown(rt);
    tep_rt_async_rt_drop(rt);
    for (unsigned i = 0; i < JOBS; i++) {
        assert(atomic_load(&jobs[i].drops) == 1);
        assert(atomic_load(&jobs[i].consumed) == (unsigned)(jobs[i].polls == jobs[i].expected));
    }
}

typedef struct {
    pthread_barrier_t gate;
    TepAsyncCancelToken *token;
} Race;

static void *cancel(void *raw) {
    Race *r = raw;
    pthread_barrier_wait(&r->gate);
    tep_rt_async_cancel_token_cancel(r->token);
    return NULL;
}

static void cancellation_races(void) {
    TepAsyncRuntime *rt = tep_rt_async_rt_multi_thread(3);
    for (int i = 0; i < 256; i++) {
        Race r = {.token = tep_rt_async_cancel_token_new()};
        pthread_t thread;
        assert(!pthread_barrier_init(&r.gate, NULL, 2));
        assert(!pthread_create(&thread, NULL, cancel, &r));
        TepAsyncFuture wait, join;
        tep_rt_async_cancel_token_cancelled_new(r.token, &wait);
        if (i % 2) pthread_barrier_wait(&r.gate);
        void *t = tep_rt_async_spawn(rt, wait.state, wait.vtable, 0, 1, NULL);
        if (!(i % 2)) pthread_barrier_wait(&r.gate);
        void *child = tep_rt_async_cancel_token_child(r.token);
        void *leaf = tep_rt_async_cancel_token_child(child);
        tep_rt_async_cancel_token_drop(child);
        tep_rt_async_task_join_new(t, 0, &join);
        tep_rt_async_rt_block_on(rt, join.state, join.vtable, NULL);
        assert(!pthread_join(thread, NULL));
        assert(!pthread_barrier_destroy(&r.gate));
        assert(tep_rt_async_cancel_token_is_cancelled(leaf));
        tep_rt_async_cancel_token_drop(leaf);
        tep_rt_async_cancel_token_drop(r.token);
    }
    tep_rt_async_rt_drop(rt);
}

int main(void) {
    index_fallback();
    for (int i = 0; i < 64; i++) task_races(1 + i % 4);
    cancellation_races();
    puts("async ownership, wake, registration and teardown races passed");
}
