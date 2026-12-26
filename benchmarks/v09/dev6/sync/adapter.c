// One operation per value, no queue batching. The pthread control uses
// the same positive capacity, zero-capacity handoff and growable FIFO.
#include <assert.h>
#include <pthread.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef void (*Body)(void *, size_t);
uint64_t now_ns(void);
typedef struct {
    uint64_t words[WIDTH];
} Message;
#ifdef TEP
void *tep_rt_chan_bounded(size_t, size_t, size_t, void (*)(void *));
void *tep_rt_chan_unbounded(size_t, size_t, void (*)(void *));
int tep_rt_chan_send(void *, const void *);
int tep_rt_chan_recv(void *, void *);
void tep_rt_chan_sender_drop(void *);
void tep_rt_chan_receiver_drop(void *);
int tep_rt_par_pool_new(size_t, void **);
void tep_rt_par_for_chunks(void *, size_t, void *, Body);
void tep_rt_par_pool_drop(void *);
typedef void Queue;
static void send_item(Queue *q, Message m) { assert(!tep_rt_chan_send(q, &m)); }
static Message receive(Queue *q) {
    Message m;
    assert(!tep_rt_chan_recv(q, &m));
    return m;
}
#else
typedef struct Node {
    struct Node *next;
    pthread_cond_t ready;
    int done;
    Message *value;
} Node;
typedef struct {
    pthread_mutex_t mu;
    pthread_cond_t readable, writable;
    size_t head, tail, count, cap;
    int unbounded;
    Message *ring;
    Node *first, *last;
} Queue;

static void send_item(Queue *q, Message m) {
    pthread_mutex_lock(&q->mu);
    if (!q->cap) {
        Node node = {NULL, PTHREAD_COND_INITIALIZER, 0, &m};
        if (q->last)
            q->last->next = &node;
        else
            q->first = &node;
        q->last = &node;
        pthread_cond_signal(&q->readable);
        while (!node.done)
            pthread_cond_wait(&node.ready, &q->mu);
        pthread_cond_destroy(&node.ready);
    } else {
        if (q->unbounded && q->count == q->cap) {
            Message *b = malloc(q->cap * 2 * sizeof(*b));
            assert(b);
            size_t left = q->cap - q->head;
            memcpy(b, q->ring + q->head, left * sizeof(*b));
            memcpy(b + left, q->ring, q->head * sizeof(*b));
            free(q->ring);
            q->ring = b;
            q->tail = q->cap;
            q->head = 0;
            q->cap *= 2;
        }
        while (q->count == q->cap)
            pthread_cond_wait(&q->writable, &q->mu);
        q->ring[q->tail] = m;
        if (++q->tail == q->cap)
            q->tail = 0;
        ++q->count;
        pthread_cond_signal(&q->readable);
    }
    pthread_mutex_unlock(&q->mu);
}
static Message receive(Queue *q) {
    Message m;
    pthread_mutex_lock(&q->mu);
    if (!q->cap) {
        while (!q->first)
            pthread_cond_wait(&q->readable, &q->mu);
        Node *node = q->first;
        if (!(q->first = node->next))
            q->last = NULL;
        m = *node->value;
        node->done = 1;
        pthread_cond_signal(&node->ready);
    } else {
        while (!q->count)
            pthread_cond_wait(&q->readable, &q->mu);
        m = q->ring[q->head];
        if (++q->head == q->cap)
            q->head = 0;
        --q->count;
        if (!q->unbounded)
            pthread_cond_signal(&q->writable);
    }
    pthread_mutex_unlock(&q->mu);
    return m;
}
#endif

typedef struct {
    Queue *q;
    size_t start, end;
    uint64_t sum;
} Arg;
static void *produce(void *arg) {
    Arg *a = arg;
    for (size_t i = a->start; i < a->end; ++i) {
        Message m;
        for (size_t j = 0; j < WIDTH; j++)
            m.words[j] = i;
        send_item(a->q, m);
    }
    return NULL;
}
static void *consume(void *arg) {
    Arg *a = arg;
    uint64_t total = 0;
    for (size_t i = a->start; i < a->end; ++i) {
        Message m = receive(a->q);
        assert(m.words[WIDTH - 1] == m.words[0]);
        total += m.words[0];
    }
    a->sum = total;
    return NULL;
}
static size_t boundary(size_t n, size_t p, size_t i, size_t skew) {
    if (!skew)
        return n * i / p;
    return i ? n / 2 + (n - n / 2) * (i - 1) / (p - 1) : 0;
}
uint64_t transfer(size_t n, size_t cap, size_t p, size_t c, size_t skew, uint64_t seed,
                  size_t width) {
    assert(width == WIDTH && p + c <= 64);
#ifdef TEP
    Queue *q = cap == SIZE_MAX ? tep_rt_chan_unbounded(sizeof(Message), 8, NULL)
                               : tep_rt_chan_bounded(cap, sizeof(Message), 8, NULL);
    assert(q);
#else
    Queue queue = {.mu = PTHREAD_MUTEX_INITIALIZER,
                   .readable = PTHREAD_COND_INITIALIZER,
                   .writable = PTHREAD_COND_INITIALIZER,
                   .cap = cap == SIZE_MAX ? 16 : cap,
                   .unbounded = cap == SIZE_MAX};
    Queue *q = &queue;
    if (cap) {
        q->ring = malloc(sizeof(Message) * q->cap);
        assert(q->ring);
    }
#endif
    pthread_t threads[64];
    Arg args[64];
    for (size_t i = 0; i < p + c; i++) {
        if (i < p)
            args[i] =
                (Arg){q, seed + boundary(n, p, i, skew), seed + boundary(n, p, i + 1, skew), 0};
        else
            args[i] = (Arg){q, n * (i - p) / c, n * (i - p + 1) / c, 0};
        assert(!pthread_create(&threads[i], NULL, i < p ? produce : consume, &args[i]));
    }
    uint64_t total = 0;
    for (size_t i = 0; i < p + c; i++) {
        assert(!pthread_join(threads[i], NULL));
        total += args[i].sum;
    }
#ifdef TEP
    tep_rt_chan_sender_drop(q);
    tep_rt_chan_receiver_drop(q);
#else
    free(q->ring);
    pthread_cond_destroy(&q->readable);
    pthread_cond_destroy(&q->writable);
    pthread_mutex_destroy(&q->mu);
#endif
    return total;
}

#ifndef TEP
typedef struct {
    pthread_barrier_t *bar;
    size_t first, end, reps;
    void *ctx;
    Body body;
} Worker;
static void work(Worker *w) {
    if (w->bar)
        pthread_barrier_wait(w->bar);
    for (size_t i = w->first; i < w->end; i++)
        w->body(w->ctx, i);
    if (w->bar)
        pthread_barrier_wait(w->bar);
}
static void *worker(void *p) {
    Worker *w = p;
    for (size_t i = 0; i <= w->reps; i++)
        work(w);
    return NULL;
}
#endif
void dispatch(size_t p, size_t jobs, size_t reps, void *ctx, Body body, uint64_t *marks) {
#ifdef TEP
    void *pool;
    assert(!tep_rt_par_pool_new(p, &pool));
    tep_rt_par_for_chunks(pool, jobs, ctx, body);
    marks[0] = now_ns();
    for (size_t i = 0; i < reps; ++i)
        tep_rt_par_for_chunks(pool, jobs, ctx, body);
    marks[1] = now_ns();
    tep_rt_par_pool_drop(pool);
#else
    pthread_barrier_t bar;
    assert(p <= 64);
    if (p > 1)
        assert(!pthread_barrier_init(&bar, NULL, p));
    pthread_t threads[64];
    Worker workers[64];
    for (size_t i = 0; i < p; ++i) {
        workers[i] =
            (Worker){p > 1 ? &bar : NULL, i * jobs / p, (i + 1) * jobs / p, reps, ctx, body};
        if (i)
            assert(!pthread_create(&threads[i], NULL, worker, &workers[i]));
    }
    work(&workers[0]);
    marks[0] = now_ns();
    for (size_t i = 0; i < reps; i++)
        work(&workers[0]);
    marks[1] = now_ns();
    for (size_t i = 1; i < p; i++)
        assert(!pthread_join(threads[i], NULL));
    if (p > 1)
        pthread_barrier_destroy(&bar);
#endif
}
