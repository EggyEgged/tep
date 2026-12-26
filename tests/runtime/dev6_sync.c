// Linux POSIX regression tests. Compile with clang -pthread -O2 -g
// tests/runtime/dev6_sync.c -Wl,--wrap=malloc,--wrap=calloc,--wrap=posix_memalign -ldl -lm.
#include "../../runtime/host.c"
#include <assert.h>

// Inject failures only on the submitting thread and only while armed.
static _Thread_local unsigned fail_at;
static int fail_now(void) { return fail_at && --fail_at == 0; }
void *__real_malloc(size_t);
void *__real_calloc(size_t, size_t);
int __real_posix_memalign(void **, size_t, size_t);
void *__wrap_malloc(size_t size) { return fail_now() ? NULL : __real_malloc(size); }
void *__wrap_calloc(size_t count, size_t size) {
    return fail_now() ? NULL : __real_calloc(count, size);
}
int __wrap_posix_memalign(void **p, size_t align, size_t size) {
    return fail_now() ? ENOMEM : __real_posix_memalign(p, align, size);
}

static unsigned expected, alignment;
static void check_drop(void *slot) {
    assert((uintptr_t)slot % alignment == 0);
    assert(*(unsigned char *)slot == expected++);
}

static void storage(void) {
    for (alignment = 1; alignment <= 64; alignment *= 2) {
        unsigned char payload[] = {0, 1, 2}, out[3];
        void *ch = tep_rt_chan_bounded(3, sizeof(payload), alignment, check_drop);
        assert(ch);
        assert(tep_rt_chan_recv_timeout_ms(ch, out, 0) == TEP_CHAN_TIMEOUT);
        for (unsigned i = 0; i < 3; ++i) {
            payload[0] = i;
            assert(!tep_rt_chan_send(ch, payload));
        }
        assert(tep_rt_chan_send_timeout_ms(ch, payload, 0) == TEP_CHAN_TIMEOUT);
        assert(tep_rt_chan_try_send(ch, payload) == TEP_CHAN_WOULD_BLOCK);
        assert(!tep_rt_chan_recv(ch, out) && out[0] == 0);
        payload[0] = 3;
        assert(!tep_rt_chan_send(ch, payload));
        expected = 1;
        void *sel = tep_rt_select_new();
        assert(tep_rt_select_add_recv(sel, ch) == 0);
        tep_rt_chan_receiver_drop(ch);
        assert(tep_rt_chan_send(ch, payload) == TEP_CHAN_DISCONNECTED && payload[0] == 3);
        tep_rt_chan_sender_drop(ch);
        assert(expected == 1);
        assert(!tep_rt_select_ready(sel, NULL));
        tep_rt_select_drop(sel);
        assert(expected == 4);
        void *os = tep_rt_oneshot_new(sizeof(payload), alignment, check_drop);
        assert(os && !tep_rt_oneshot_send(os, payload));
        expected = 3;
        tep_rt_oneshot_sender_drop(os);
        tep_rt_oneshot_receiver_drop(os);
        assert(expected == 4);
        fail_at = 1;
        assert(!tep_rt_chan_bounded(4, 3, alignment, NULL));
        fail_at = 1;
        assert(!tep_rt_oneshot_new(3, alignment, NULL));
        if (alignment > _Alignof(TepChannel)) {
            fail_at = 2;
            assert(!tep_rt_chan_bounded(4, 3, alignment, NULL));
            fail_at = 2;
            assert(!tep_rt_oneshot_new(3, alignment, NULL));
        }
    }
    void *z = tep_rt_chan_bounded(3, 0, 1, NULL);
    assert(z && !tep_rt_chan_send(z, NULL) && !tep_rt_chan_recv(z, NULL));
    tep_rt_chan_sender_drop(z);
    tep_rt_chan_receiver_drop(z);
    assert(!tep_rt_chan_bounded(SIZE_MAX, 32, 8, NULL));
}

typedef struct {
    void *ch;
    unsigned producer, count;
    int single_reader;
    _Atomic unsigned char *seen;
} Lane;

static void *producer(void *ptr) {
    Lane *a = ptr;
    for (size_t i = 0; i < a->count; ++i) {
        size_t value = a->producer * a->count + i;
        int rc = TEP_CHAN_WOULD_BLOCK;
        if (i % 7 == 0) rc = tep_rt_chan_try_send(a->ch, &value);
        if (rc == TEP_CHAN_WOULD_BLOCK) rc = tep_rt_chan_send(a->ch, &value);
        assert(!rc);
        if ((value * 79 + 5) % 127 == 0) sched_yield();
    }
    tep_rt_chan_sender_drop(a->ch);
    return NULL;
}

static void *consumer(void *ptr) {
    Lane *a = ptr;
    size_t next[4] = {0}, value;
    for (;;) {
        int rc = tep_rt_chan_try_recv(a->ch, &value);
        if (rc == TEP_CHAN_WOULD_BLOCK) rc = tep_rt_chan_recv(a->ch, &value);
        if (rc == TEP_CHAN_DISCONNECTED) break;
        assert(!rc && value < a->count * a->producer);
        if (a->single_reader) assert(next[value / a->count]++ == value % a->count);
        assert(!atomic_exchange(&a->seen[value], 1));
    }
    tep_rt_chan_receiver_drop(a->ch);
    return NULL;
}

static void stress(unsigned senders, unsigned readers, size_t cap, unsigned n) {
    _Atomic unsigned char *seen = malloc(n * senders * sizeof(*seen));
    assert(seen);
    for (unsigned i = 0; i < n * senders; ++i) atomic_init(&seen[i], 0);
    void *ch = cap == SIZE_MAX ? tep_rt_chan_unbounded(sizeof(size_t), _Alignof(size_t), NULL)
                               : tep_rt_chan_bounded(cap, sizeof(size_t), _Alignof(size_t), NULL);
    assert(ch);
    pthread_t threads[8];
    Lane lanes[8];
    for (unsigned i = 1; i < senders; ++i) tep_rt_chan_sender_clone(ch);
    for (unsigned i = 1; i < readers; ++i) tep_rt_chan_receiver_clone(ch);
    for (unsigned i = 0; i < readers + senders; ++i) {
        lanes[i] = (Lane){ch, i < senders ? i : senders, n, readers == 1, seen};
        assert(!pthread_create(&threads[i], NULL, i < senders ? producer : consumer, &lanes[i]));
    }
    for (unsigned i = 0; i < readers + senders; ++i) assert(!pthread_join(threads[i], NULL));
    for (unsigned i = 0; i < n * senders; ++i) assert(seen[i] == 1);
    free(seen);
}

static void *blocked_recv(void *ch) {
    size_t out;
    assert(tep_rt_chan_recv(ch, &out) == TEP_CHAN_DISCONNECTED);
    tep_rt_chan_receiver_drop(ch);
    return NULL;
}
static void *blocked_send(void *ch) {
    size_t value = 5;
    assert(tep_rt_chan_send(ch, &value) == TEP_CHAN_DISCONNECTED && value == 5);
    tep_rt_chan_sender_drop(ch);
    return NULL;
}
static void disconnect(int full, size_t cap) {
    TepChannel *ch = tep_rt_chan_bounded(cap, sizeof(size_t), _Alignof(size_t), NULL);
    if (full && cap) assert(!tep_rt_chan_send(ch, &cap));
    pthread_t t;
    assert(!pthread_create(&t, NULL, full ? blocked_send : blocked_recv, ch));
    for (;;) {
        pthread_mutex_lock(&ch->mu);
        int ready = cap ? ch->waiting_recv || ch->waiting_send
                        : ch->rdv_send_head || ch->rdv_recv_head;
        pthread_mutex_unlock(&ch->mu);
        if (ready) break;
        sched_yield();
    }
    if (full) tep_rt_chan_receiver_drop(ch);
    else tep_rt_chan_sender_drop(ch);
    assert(!pthread_join(t, NULL));
}

static atomic_int release_task, drops;
static void entry(void *p, void *out) {
    while (!atomic_load(&release_task)) sched_yield();
    memcpy(out, p, sizeof(size_t));
}
static void *join_task(void *h) {
    size_t out;
    tep_rt_pool_task_join(h, &out);
    assert(out == 73);
    return NULL;
}
static void drop(void *p) {
    assert(*(size_t *)p == 73);
    ++drops;
}
static void pool_states(void) {
    size_t x[8] = {73};
    void *p = tep_rt_pool_new(2), *h;
    assert(p);
    for (int k = 1; k <= 3; ++k) {
        fail_at = k;
        assert(tep_rt_pool_submit(p, entry, x, sizeof(x), 64, NULL, 64, 64, drop, &h) == ENOMEM);
        assert(!h && !fail_at && !drops);
    }
    for (int k = 0; k < 100; ++k) {
        release_task = 0;
        assert(!tep_rt_pool_submit(p, entry, x, sizeof(*x), _Alignof(size_t), NULL,
                                   sizeof(*x), _Alignof(size_t), drop, &h));
        pthread_t t;
        if (k % 2) {
            assert(!pthread_create(&t, NULL, join_task, h));
            // Force the waiter-registration-first interleaving.
            while (!atomic_load(&((TepPoolTask *)h)->state)) sched_yield();
        } else {
            tep_rt_pool_task_drop(h);
        }
        release_task = 1;
        if (k % 2) assert(!pthread_join(t, NULL));
        for (;;) {
            TepPool *pool = p;
            pthread_mutex_lock(&pool->mu);
            int busy = pool->active || pool->queued;
            pthread_mutex_unlock(&pool->mu);
            if (!busy) break;
            sched_yield();
        }
    }
    void *late;
    assert(!tep_rt_pool_submit(p, entry, x, sizeof(*x), _Alignof(size_t), NULL,
                               sizeof(*x), _Alignof(size_t), drop, &late));
    tep_rt_pool_drop(p);
    join_task(late);
    assert(drops == 50);
    void *scope = tep_rt_scope_new();
    assert(scope);
    // Failure while installing the short capture/result must leave both
    // with the caller. No handle is published into the live scope.
    for (unsigned i = 1; i <= 3; ++i) {
        fail_at = i;
        assert(tep_rt_scope_spawn(scope, entry, x, sizeof(*x), _Alignof(size_t), drop,
                                  sizeof(*x), _Alignof(size_t), drop, 0, NULL, 0, &h) == ENOMEM);
        assert(!h && !fail_at && drops == 50);
    }
    for (int k = 0; k < 32; ++k) {
        assert(!tep_rt_scope_spawn(scope, entry, x, sizeof(*x), _Alignof(size_t), NULL,
                                   sizeof(*x), _Alignof(size_t), drop, 0, NULL, 0, &h));
        if (k % 2) {
            size_t y;
            tep_rt_scope_join(h, &y);
            assert(y == 73);
        }
    }
    tep_rt_scope_finish(scope);
    assert(drops == 66);
}

// The only worker is in this callback. No thief can race these forced
// growth, wraparound and failed-growth transitions on its local queue.
static void queue_transitions(void *raw) {
    TepParPool *p = raw;
    TepParTask t[7] = {0};
    assert(tep_par_is_pool_worker(p, NULL));
    assert(!tep_par_push_task(p, &t[0]));
    assert(!tep_par_push_task(p, &t[1]));
    fail_at = 1;
    assert(!tep_par_push_task(p, &t[2]));
    assert(!fail_at && tep_par_pop_injector(p) == &t[2]);
    assert(tep_par_deque_steal_front(p, 0) == &t[0]);
    for (unsigned i = 3; i < 7; ++i) assert(!tep_par_push_task(p, &t[i]));
    assert(tep_par_deque_steal_front(p, 0) == &t[1]);
    for (unsigned i = 6; i >= 3; --i) assert(tep_par_deque_pop_back(p, 0) == &t[i]);
    assert(!atomic_load(&p->queued));
}

static void parallel_queue(void) {
    void *pool;
    for (unsigned i = 1; i <= 3; ++i) {
        fail_at = i;
        assert(tep_rt_par_pool_new(1, &pool) == ENOMEM);
        assert(!pool && !fail_at);
    }
    assert(!tep_rt_par_pool_new(1, &pool));
    TepParTask job = {.run = queue_transitions, .arg = pool};
    assert(!tep_par_push_task(pool, &job));
    while (!atomic_load_explicit(&job.done, memory_order_acquire)) sched_yield();
    tep_rt_par_pool_drop(pool);
}

static void *take_permit(void *s) {
    tep_rt_semaphore_acquire(s);
    tep_rt_semaphore_permit_drop(s);
    return NULL;
}
static void semaphores(void) {
    void *s = tep_rt_semaphore_new(0);
    assert(!tep_rt_semaphore_try_acquire(s));
    assert(!tep_rt_semaphore_acquire_timeout_ms(s, 1));
    pthread_t t[8];
    for (int i = 0; i < 8; ++i) assert(!pthread_create(&t[i], NULL, take_permit, s));
    tep_rt_semaphore_release(s, 2);
    for (int i = 0; i < 8; ++i) assert(!pthread_join(t[i], NULL));
    assert(tep_rt_semaphore_available(s) == 2);
    assert(tep_rt_semaphore_try_acquire(s));
    assert(tep_rt_semaphore_acquire_timeout_ms(s, 1));
    tep_rt_semaphore_drop(s);
    tep_rt_semaphore_permit_drop(s);
    tep_rt_semaphore_permit_drop(s);
}
int main(void) {
    alarm(90);
    storage();
    pool_states();
    parallel_queue();
    semaphores();
    unsigned seed = 673;
    const size_t cap[] = {0, 1, 3, 64, 257, SIZE_MAX};
    for (unsigned k = 0; k < 96; ++k) {
        unsigned a = 1 + rand_r(&seed) % 4, b = 1 + rand_r(&seed) % 4;
        stress(a, b, cap[k % 6], 1 + rand_r(&seed) % 600);
        disconnect(k % 2, k / 2 % 2);
    }
    puts("sync stress passed");
}
