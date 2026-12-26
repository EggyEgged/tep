// Nonblocking failures on connected, stationary rings. Use the real queue
// on both success and failure. Test the contents after the timed region.
#include <assert.h>
#include <inttypes.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
enum { CAP = 64, WOULD_BLOCK = 1 };

#ifdef TEP
void *tep_rt_chan_bounded(size_t, size_t, size_t, void (*)(void *));
int tep_rt_chan_try_send(void *, const void *);
int tep_rt_chan_try_recv(void *, void *);
void tep_rt_chan_sender_drop(void *);
void tep_rt_chan_receiver_drop(void *);
#define offer tep_rt_chan_try_send
#define take tep_rt_chan_try_recv
#else
typedef struct {
    pthread_mutex_t lock;
    size_t head, len;
    uint64_t data[CAP];
} Queue;

static int offer(Queue *q, const uint64_t *v) {
    pthread_mutex_lock(&q->lock);
    int full = q->len == CAP;
    if (!full) {
        q->data[(q->head + q->len) % CAP] = *v;
        ++q->len;
    }
    pthread_mutex_unlock(&q->lock);
    return full ? WOULD_BLOCK : 0;
}

static int take(Queue *q, uint64_t *v) {
    pthread_mutex_lock(&q->lock);
    int empty = q->len == 0;
    if (!empty) {
        *v = q->data[q->head];
        q->head = (q->head + 1) % CAP;
        --q->len;
    }
    pthread_mutex_unlock(&q->lock);
    return empty ? WOULD_BLOCK : 0;
}
#endif

static void *noop(void *x) { return x; }

static uint64_t now(void) {
    struct timespec t;
    assert(!clock_gettime(CLOCK_MONOTONIC, &t));
    return t.tv_sec * UINT64_C(1000000000) + t.tv_nsec;
}

int main(int argc, char **argv) {
    assert(argc == 4);
    int full = atoi(argv[1]);
    uint64_t n = strtoull(argv[2], NULL, 10), seed = strtoull(argv[3], NULL, 10);
    pthread_t t;
    assert(!pthread_create(&t, NULL, noop, NULL) && !pthread_join(t, NULL));
#ifdef TEP
    void *q = tep_rt_chan_bounded(CAP, sizeof(seed), _Alignof(uint64_t), NULL);
    assert(q);
#else
    Queue queue = {.lock = PTHREAD_MUTEX_INITIALIZER}, *q = &queue;
#endif
    uint64_t v = seed;
    assert(!offer(q, &v) && !take(q, &v) && v == seed);
    if (full) {
        for (unsigned i = 0; i < CAP; ++i) {
            uint64_t x = seed + i;
            assert(!offer(q, &x));
        }
    }
    uint64_t begin = now();
    if (full) {
        for (uint64_t i = 0; i < n; ++i) {
            uint64_t x = seed + i;
            assert(offer(q, &x) == WOULD_BLOCK && x == seed + i);
        }
    } else {
        for (uint64_t i = 0; i < n; ++i)
            assert(take(q, &v) == WOULD_BLOCK);
    }
    uint64_t elapsed = now() - begin;
    if (full) {
        for (unsigned i = 0; i < CAP; ++i)
            assert(!take(q, &v) && v == seed + i);
    }
    assert(take(q, &v) == WOULD_BLOCK);
    assert(!offer(q, &seed) && !take(q, &v) && v == seed);
#ifdef TEP
    tep_rt_chan_sender_drop(q);
    tep_rt_chan_receiver_drop(q);
#else
    assert(!pthread_mutex_destroy(&q->lock));
#endif
    printf("%" PRIu64 "\n", elapsed);
}
