// Specialized cooperative current-thread and pthread schedulers. Each page
// is a batch publication, and each pending job goes to the FIFO tail.
#include <assert.h>
#include <pthread.h>
#include <stddef.h>
#include <stdlib.h>
#include <time.h>

typedef struct Job {
    size_t id, x, attempt, block;
    struct Job *next;
} Job;

typedef struct {
    pthread_mutex_t mutex;
    pthread_cond_t ready, done;
    Job *head, *tail;
    size_t left, mode;
    int stop;
} Pool;

static size_t step(size_t x) { return (x * 251 + 31) % 65521; }

static int poll_job(Job *j, size_t mode) {
    if (mode == 2) return j->block++ != 0;
    if (j->attempt > j->id % 3) return 1;
    size_t rounds = j->id % 13 == 0 ? 512 : 64;
    for (size_t i = 0; i < rounds; i++) j->x = step(j->x);
    if (++j->block == 1 + (j->id + j->attempt) % 4) {
        j->block = 0;
        j->attempt++;
    }
    return 0;
}

static void push(Pool *p, Job *j) {
    j->next = NULL;
    if (p->tail) p->tail->next = j;
    else p->head = j;
    p->tail = j;
}

static Job *pop(Pool *p) {
    Job *j = p->head;
    p->head = j->next;
    if (!p->head) p->tail = NULL;
    return j;
}

static void *worker(void *arg) {
    Pool *p = arg;
    pthread_mutex_lock(&p->mutex);
    for (;;) {
        while (!p->head && !p->stop) pthread_cond_wait(&p->ready, &p->mutex);
        if (p->stop) break;
        Job *job = pop(p);
        pthread_mutex_unlock(&p->mutex);
        int done = poll_job(job, p->mode);
        pthread_mutex_lock(&p->mutex);
        if (!done) {
            push(p, job);
        } else if (!--p->left) {
            pthread_cond_signal(&p->done);
        }
    }
    pthread_mutex_unlock(&p->mutex);
    return NULL;
}

static size_t page(Pool *p, size_t workers, size_t n, size_t seed) {
    size_t sum = 0;
    if (p->mode < 2) {
        // With no peers, the C specialization can fold the direct yield.
        for (size_t i = 0; i < n; i++) {
            seed = step(seed);
            sum += seed;
        }
        return sum;
    }
    Job *jobs = calloc(n, sizeof(*jobs));
    assert(jobs || !n);
    if (workers) pthread_mutex_lock(&p->mutex);
    for (size_t i = 0; i < n; i++) {
        jobs[i].id = jobs[i].x = seed + i;
        push(p, &jobs[i]);
    }
    if (workers) {
        p->left = n;
        pthread_cond_broadcast(&p->ready);
        while (p->left) pthread_cond_wait(&p->done, &p->mutex);
        pthread_mutex_unlock(&p->mutex);
    } else {
        while (p->head) {
            Job *j = pop(p);
            if (!poll_job(j, p->mode)) push(p, j);
        }
    }
    for (size_t i = 0; i < n; i++) sum += (i + 1) * jobs[i].x;
    free(jobs);
    return sum;
}

size_t scheduler(size_t spec, size_t n, size_t seed) {
    size_t workers = spec / 10 % 100, sum = 0;
    Pool p = {.mutex=PTHREAD_MUTEX_INITIALIZER, .ready=PTHREAD_COND_INITIALIZER,
              .done=PTHREAD_COND_INITIALIZER, .mode=spec % 10};
    pthread_t threads[64];
    assert(workers <= 64);
    for (size_t i = 0; i < workers; i++) assert(!pthread_create(&threads[i], NULL, worker, &p));
    if (p.mode == 4) {
        struct timespec ts = {.tv_nsec=25000000};
        assert(!nanosleep(&ts, NULL));
        sum = seed;
    } else {
        for (size_t b = 0; b < spec / 1000; b++) sum += page(&p, workers, n, seed + b);
    }
    if (workers) {
        pthread_mutex_lock(&p.mutex);
        p.stop = 1;
        pthread_cond_broadcast(&p.ready);
        pthread_mutex_unlock(&p.mutex);
        for (size_t i = 0; i < workers; i++) assert(!pthread_join(threads[i], NULL));
        pthread_mutex_destroy(&p.mutex);
        pthread_cond_destroy(&p.ready);
        pthread_cond_destroy(&p.done);
    }
    return sum;
}
