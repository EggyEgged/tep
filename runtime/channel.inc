// Thread-safe C17 MPMC channels (rendezvous, bounded, unbounded), oneshot
// channels, and cross-channel receive readiness Select.
//
// Status codes returned by channel, oneshot, and select operations:
//   0 = OK
//   1 = FULL (try_send) / EMPTY (try_recv) / NONE READY (select_try_ready)
//   2 = DISCONNECTED (closed) / EMPTY SELECTOR (select_ready)
//   3 = TIMEOUT
//
// Ownership contract:
//   - On ANY failed send (FULL, TIMEOUT, DISCONNECTED), the runtime never
//     copies from, modifies, or calls drop_fn on the caller's item.
//   - For MPMC channels, tep_rt_chan_close_sender(ch) decrements the sender
//     refcount identically to tep_rt_chan_sender_drop(ch); the send half closes
//     once the last sender handle drops (so Sender.close(self) should consume
//     self and call close_sender/sender_drop exactly once).
//   - Each Select registration retains the allocation without keeping either
//     endpoint connected. The final owner drops buffered elements in FIFO order.
//
// Lock ordering:
//   - Strictly ch->mu -> st->mu (Select waiter mutex).
//   - Select never acquires any channel mutex while holding st->mu.

#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#ifndef TEP_DROP_FN_DEFINED
#define TEP_DROP_FN_DEFINED
typedef void (*TepDropFn)(void *);
#endif

enum {
    TEP_CHAN_OK = 0,
    TEP_CHAN_WOULD_BLOCK = 1,
    TEP_CHAN_DISCONNECTED = 2,
    TEP_CHAN_TIMEOUT = 3,
};

typedef enum {
    TEP_CHAN_KIND_RENDEZVOUS = 0,
    TEP_CHAN_KIND_BOUNDED = 1,
    TEP_CHAN_KIND_UNBOUNDED = 2,
} TepChanKind;

typedef struct TepSelectState {
    pthread_mutex_t mu;
    pthread_cond_t cv;
    int notified;
} TepSelectState;

typedef struct TepChannel TepChannel;

typedef struct TepSelectNode {
    TepChannel *ch;
    TepSelectState *state;
    struct TepSelectNode *prev;
    struct TepSelectNode *next;
} TepSelectNode;

typedef struct TepRdvNode {
    pthread_cond_t cv;
    const void *send_item;
    void *recv_out;
    int matched;
    int has_cv;
    struct TepRdvNode *prev;
    struct TepRdvNode *next;
} TepRdvNode;

struct TepChannel {
    // Keep the ring cursors next to the lock. A blocking operation
    // rarely needs the condition variables while both sides are running.
    pthread_mutex_t mu;
    size_t head;
    size_t tail;
    size_t len;
    size_t waiting_send;
    size_t waiting_recv;
    size_t senders;
    size_t receivers;
    size_t selectors;

    /* Ring buffer storage (used for BOUNDED and UNBOUNDED). */
    unsigned char *buf;
    size_t cap;
    size_t elem_size;
    size_t elem_stride;
    size_t elem_align;
    TepDropFn drop_fn;
    TepChanKind kind;

    // Rendezvous queues and buffered wait predicates are disjoint.
    union {
        struct {
            TepRdvNode *rdv_send_head;
            TepRdvNode *rdv_send_tail;
            TepRdvNode *rdv_recv_head;
            TepRdvNode *rdv_recv_tail;
        };
        struct {
            pthread_cond_t not_empty;
            pthread_cond_t not_full;
        };
    };

    /* Registered cross-channel Select waiters (protected by mu). */
    TepSelectNode *select_head;
    TepSelectNode *select_tail;
};

typedef struct TepOneshot {
    pthread_mutex_t mu;
    pthread_cond_t cv;
    size_t elem_size;
    size_t elem_align;
    TepDropFn drop_fn;
    unsigned char *slot;
    int has_value;
    int sent;
    int sender_alive;
    int receiver_alive;
    int recv_taken;
} TepOneshot;

typedef struct TepSelect {
    TepChannel **ops;
    size_t len;
    size_t cap;
    _Atomic size_t cursor;
} TepSelect;

/* Non-null aligned address passed to drop_fn for zero-sized elements. */
static _Alignas(max_align_t) unsigned char tep_chan_zst_storage;

_Noreturn static void tep_chan_oom(void) {
    fputs("panic at channel: allocation failed\n", stderr);
    fflush(stderr);
    abort();
}

static int tep_chan_cond_init_monotonic(pthread_cond_t *cv) {
    pthread_condattr_t attr;
    int rc = pthread_condattr_init(&attr);
    if (rc != 0) return rc;
#if !defined(__APPLE__) && !defined(_WIN32)
    rc = pthread_condattr_setclock(&attr, CLOCK_MONOTONIC);
#endif
    if (rc == 0) rc = pthread_cond_init(cv, &attr);
    pthread_condattr_destroy(&attr);
    return rc;
}

static int tep_chan_deadline_from_ms(uint64_t ms, struct timespec *out) {
    struct timespec now;
    if (clock_gettime(CLOCK_MONOTONIC, &now) != 0) return -1;
    uint64_t sec_add = ms / UINT64_C(1000);
    uint64_t nsec_add = (ms % UINT64_C(1000)) * UINT64_C(1000000);
    uint64_t nsec = (uint64_t)now.tv_nsec + nsec_add;
    if (nsec >= UINT64_C(1000000000)) {
        nsec -= UINT64_C(1000000000);
        sec_add += UINT64_C(1);
    }
    /* Clamp delta to 100 years so kernel ktime_t arithmetic cannot overflow. */
    const uint64_t max_delta_sec = UINT64_C(3153600000);
    if (sec_add > max_delta_sec) {
        sec_add = max_delta_sec;
        nsec = UINT64_C(999999999);
    }
    uint64_t max_sec = (sizeof(time_t) >= 8) ? (uint64_t)INT64_MAX : (uint64_t)INT32_MAX;
    if (now.tv_sec < 0 || (uint64_t)now.tv_sec > max_sec ||
        sec_add > max_sec - (uint64_t)now.tv_sec) {
        out->tv_sec = (time_t)max_sec;
        out->tv_nsec = 999999999L;
    } else {
        out->tv_sec = now.tv_sec + (time_t)sec_add;
        out->tv_nsec = (long)nsec;
    }
    return 0;
}

static int tep_chan_norm_align(size_t elem_align, size_t *out_align) {
    size_t a = (elem_align == 0) ? 1 : elem_align;
    if ((a & (a - 1)) != 0) return 0;
    *out_align = a;
    return 1;
}

static int tep_chan_calc_stride(size_t elem_size, size_t elem_align, size_t *out_stride) {
    if (elem_size == 0) {
        *out_stride = 0;
        return 1;
    }
    size_t rem = elem_size % elem_align;
    size_t stride = elem_size;
    if (rem != 0) {
        size_t pad = elem_align - rem;
        if (elem_size > SIZE_MAX - pad) return 0;
        stride = elem_size + pad;
    }
    if (stride > (size_t)PTRDIFF_MAX) return 0;
    *out_stride = stride;
    return 1;
}

static void *tep_chan_alloc_aligned(size_t bytes, size_t align) {
    if (bytes == 0) return NULL;
    size_t a = (align < sizeof(void *)) ? sizeof(void *) : align;
    size_t rem = bytes % a;
    size_t padded = bytes;
    if (rem != 0) {
        size_t add = a - rem;
        if (bytes > SIZE_MAX - add) return NULL;
        padded = bytes + add;
    }
    void *slot = NULL;
    return posix_memalign(&slot, a, padded) ? NULL : slot;
}

static void tep_rdv_push(TepRdvNode **head, TepRdvNode **tail, TepRdvNode *n) {
    n->prev = *tail;
    n->next = NULL;
    if (*tail != NULL) (*tail)->next = n;
    else *head = n;
    *tail = n;
}

static TepRdvNode *tep_rdv_pop(TepRdvNode **head, TepRdvNode **tail) {
    TepRdvNode *n = *head;
    if (n == NULL) return NULL;
    *head = n->next;
    if (*head != NULL) (*head)->prev = NULL;
    else *tail = NULL;
    n->prev = NULL;
    n->next = NULL;
    return n;
}

static void tep_rdv_unlink(TepRdvNode **head, TepRdvNode **tail, TepRdvNode *n) {
    if (n->prev != NULL) n->prev->next = n->next;
    else *head = n->next;
    if (n->next != NULL) n->next->prev = n->prev;
    else *tail = n->prev;
    n->prev = NULL;
    n->next = NULL;
}

static void tep_rdv_signal_all_locked(TepRdvNode *head) {
    for (TepRdvNode *n = head; n != NULL; n = n->next) {
        if (n->has_cv) pthread_cond_signal(&n->cv);
    }
}

static void tep_select_push(TepChannel *ch, TepSelectNode *n) {
    n->prev = ch->select_tail;
    n->next = NULL;
    if (ch->select_tail != NULL) ch->select_tail->next = n;
    else ch->select_head = n;
    ch->select_tail = n;
}

static void tep_select_unlink(TepChannel *ch, TepSelectNode *n) {
    if (n->prev != NULL) n->prev->next = n->next;
    else ch->select_head = n->next;
    if (n->next != NULL) n->next->prev = n->prev;
    else ch->select_tail = n->prev;
    n->prev = NULL;
    n->next = NULL;
}

static void tep_chan_notify_select_locked(TepChannel *ch) {
    for (TepSelectNode *n = ch->select_head; n != NULL; n = n->next) {
        TepSelectState *st = n->state;
        pthread_mutex_lock(&st->mu);
        st->notified = 1;
        pthread_cond_signal(&st->cv);
        pthread_mutex_unlock(&st->mu);
    }
}

static int tep_chan_is_recv_ready_locked(const TepChannel *ch) {
    if (ch->receivers == 0) return 1;
    if (ch->kind == TEP_CHAN_KIND_RENDEZVOUS) {
        return (ch->rdv_send_head != NULL || ch->senders == 0);
    }
    return (ch->len > 0 || ch->senders == 0);
}

static int tep_chan_grow_locked(TepChannel *ch) {
    if (ch->elem_stride == 0) return 1;
    size_t limit = (size_t)PTRDIFF_MAX / ch->elem_stride;
    if (ch->cap >= limit) return 0;
    size_t new_cap;
    if (ch->cap == 0) {
        new_cap = (limit < 16) ? limit : 16;
    } else if (ch->cap > limit / 2) {
        new_cap = limit;
    } else {
        new_cap = ch->cap * 2;
    }
    unsigned char *new_buf = tep_chan_alloc_aligned(new_cap * ch->elem_stride, ch->elem_align);
    if (new_buf == NULL) return 0;
    if (ch->len > 0) {
        size_t first = ch->cap - ch->head;
        if (ch->len <= first) {
            memcpy(new_buf, ch->buf + ch->head * ch->elem_stride, ch->len * ch->elem_stride);
        } else {
            memcpy(new_buf, ch->buf + ch->head * ch->elem_stride, first * ch->elem_stride);
            memcpy(new_buf + first * ch->elem_stride, ch->buf, (ch->len - first) * ch->elem_stride);
        }
    }
    free(ch->buf);
    ch->buf = new_buf;
    ch->cap = new_cap;
    ch->head = 0;
    ch->tail = ch->len;
    return 1;
}

static void tep_chan_push_buf_locked(TepChannel *ch, const void *item) {
    if (ch->elem_size > 0) {
        void *slot = ch->buf + ch->tail * ch->elem_stride;
        if (ch->elem_size == sizeof(size_t)) memcpy(slot, item, sizeof(size_t));
        else memcpy(slot, item, ch->elem_size);
        if (++ch->tail == ch->cap) ch->tail = 0;
    }
    ch->len++;
}

static void tep_chan_pop_buf_locked(TepChannel *ch, void *out) {
    if (ch->elem_size > 0) {
        void *slot = ch->buf + ch->head * ch->elem_stride;
        if (ch->elem_size == sizeof(size_t)) memcpy(out, slot, sizeof(size_t));
        else memcpy(out, slot, ch->elem_size);
        if (++ch->head == ch->cap) ch->head = 0;
    }
    ch->len--;
}

static TepChannel *tep_chan_create(
    TepChanKind kind,
    size_t cap,
    size_t elem_size,
    size_t elem_align,
    TepDropFn drop_fn
) {
    size_t norm_align = 1;
    if (!tep_chan_norm_align(elem_align, &norm_align)) return NULL;
    size_t stride = 0;
    if (!tep_chan_calc_stride(elem_size, norm_align, &stride)) return NULL;

    // Fixed-size rings have exactly the channel lifetime. Leave the
    // payload uninitialized so a large capacity does not fault pages in.
    size_t bytes = 0;
    unsigned char *buf = NULL;
    if (kind == TEP_CHAN_KIND_BOUNDED && stride) {
        if (cap > ((size_t)PTRDIFF_MAX - sizeof(TepChannel)) / stride) return NULL;
        if (norm_align <= _Alignof(TepChannel)) bytes = cap * stride;
        else {
            buf = tep_chan_alloc_aligned(cap * stride, norm_align);
            if (!buf) return NULL;
        }
    }
    TepChannel *ch = malloc(sizeof(*ch) + bytes);
    if (ch == NULL) {
        free(buf);
        return NULL;
    }
    memset(ch, 0, sizeof(*ch));

    if (pthread_mutex_init(&ch->mu, NULL) != 0) {
        free(buf);
        free(ch);
        return NULL;
    }

    if (kind != TEP_CHAN_KIND_RENDEZVOUS) {
        if (tep_chan_cond_init_monotonic(&ch->not_empty) != 0) {
            pthread_mutex_destroy(&ch->mu);
            free(buf);
            free(ch);
            return NULL;
        }
        if (tep_chan_cond_init_monotonic(&ch->not_full) != 0) {
            pthread_cond_destroy(&ch->not_empty);
            pthread_mutex_destroy(&ch->mu);
            free(buf);
            free(ch);
            return NULL;
        }
    }

    ch->kind = kind;
    ch->elem_size = elem_size;
    ch->elem_align = norm_align;
    ch->elem_stride = stride;
    ch->drop_fn = drop_fn;
    ch->buf = bytes ? (unsigned char *)(ch + 1) : buf;
    ch->cap = (kind == TEP_CHAN_KIND_BOUNDED) ? cap : 0;
    ch->senders = 1;
    ch->receivers = 1;
    return ch;
}

static void tep_chan_destroy(TepChannel *ch) {
    if (ch->drop_fn != NULL) {
        while (ch->len > 0) {
            void *slot = (ch->elem_size > 0)
                ? (void *)(ch->buf + ch->head * ch->elem_stride)
                : (void *)&tep_chan_zst_storage;
            ch->drop_fn(slot);
            if (ch->elem_size > 0 && ch->cap > 0) {
                if (++ch->head == ch->cap) ch->head = 0;
            }
            ch->len--;
        }
    }
    if (ch->kind == TEP_CHAN_KIND_UNBOUNDED || ch->elem_align > _Alignof(TepChannel))
        free(ch->buf);
    if (ch->kind != TEP_CHAN_KIND_RENDEZVOUS) {
        pthread_cond_destroy(&ch->not_full);
        pthread_cond_destroy(&ch->not_empty);
    }
    pthread_mutex_destroy(&ch->mu);
    free(ch);
}

static int tep_chan_rdv_send_impl(
    TepChannel *ch,
    const void *item,
    int nonblocking,
    int has_deadline,
    uint64_t ms
) {
    struct timespec deadline = {0, 0};
    int deadline_ready = 0;

    pthread_mutex_lock(&ch->mu);
    if (ch->receivers == 0) {
        pthread_mutex_unlock(&ch->mu);
        return TEP_CHAN_DISCONNECTED;
    }
    TepRdvNode *r = tep_rdv_pop(&ch->rdv_recv_head, &ch->rdv_recv_tail);
    if (r != NULL) {
        if (ch->elem_size > 0) memcpy(r->recv_out, item, ch->elem_size);
        r->matched = 1;
        if (r->has_cv) pthread_cond_signal(&r->cv);
        pthread_mutex_unlock(&ch->mu);
        return TEP_CHAN_OK;
    }
    if (nonblocking) {
        pthread_mutex_unlock(&ch->mu);
        return TEP_CHAN_WOULD_BLOCK;
    }
    if (has_deadline && ms == 0) {
        pthread_mutex_unlock(&ch->mu);
        return TEP_CHAN_TIMEOUT;
    }
    if (has_deadline) {
        pthread_mutex_unlock(&ch->mu);
        if (tep_chan_deadline_from_ms(ms, &deadline) != 0) return TEP_CHAN_TIMEOUT;
        deadline_ready = 1;
        pthread_mutex_lock(&ch->mu);
        if (ch->receivers == 0) {
            pthread_mutex_unlock(&ch->mu);
            return TEP_CHAN_DISCONNECTED;
        }
        r = tep_rdv_pop(&ch->rdv_recv_head, &ch->rdv_recv_tail);
        if (r != NULL) {
            if (ch->elem_size > 0) memcpy(r->recv_out, item, ch->elem_size);
            r->matched = 1;
            if (r->has_cv) pthread_cond_signal(&r->cv);
            pthread_mutex_unlock(&ch->mu);
            return TEP_CHAN_OK;
        }
    }

    TepRdvNode node;
    memset(&node, 0, sizeof(node));
    if (tep_chan_cond_init_monotonic(&node.cv) != 0) {
        pthread_mutex_unlock(&ch->mu);
        return TEP_CHAN_TIMEOUT;
    }
    node.has_cv = 1;
    node.send_item = item;
    tep_rdv_push(&ch->rdv_send_head, &ch->rdv_send_tail, &node);
    if (ch->select_head != NULL) tep_chan_notify_select_locked(ch);

    int timed_out = 0;
    while (!node.matched && ch->receivers > 0) {
        if (deadline_ready) {
            int rc = tep_cond_wait_until(&node.cv, &ch->mu, &deadline);
            if (rc == ETIMEDOUT) {
                timed_out = 1;
                break;
            }
        } else {
            pthread_cond_wait(&node.cv, &ch->mu);
        }
    }

    int status;
    if (node.matched) {
        status = TEP_CHAN_OK;
    } else {
        tep_rdv_unlink(&ch->rdv_send_head, &ch->rdv_send_tail, &node);
        status = (ch->receivers == 0)
            ? TEP_CHAN_DISCONNECTED
            : (timed_out ? TEP_CHAN_TIMEOUT : TEP_CHAN_DISCONNECTED);
    }
    pthread_mutex_unlock(&ch->mu);
    pthread_cond_destroy(&node.cv);
    return status;
}

static int tep_chan_rdv_recv_impl(
    TepChannel *ch,
    void *out,
    int nonblocking,
    int has_deadline,
    uint64_t ms
) {
    struct timespec deadline = {0, 0};
    int deadline_ready = 0;

    pthread_mutex_lock(&ch->mu);
    TepRdvNode *s = tep_rdv_pop(&ch->rdv_send_head, &ch->rdv_send_tail);
    if (s != NULL) {
        if (ch->elem_size > 0) memcpy(out, s->send_item, ch->elem_size);
        s->matched = 1;
        if (s->has_cv) pthread_cond_signal(&s->cv);
        pthread_mutex_unlock(&ch->mu);
        return TEP_CHAN_OK;
    }
    if (ch->senders == 0) {
        pthread_mutex_unlock(&ch->mu);
        return TEP_CHAN_DISCONNECTED;
    }
    if (nonblocking) {
        pthread_mutex_unlock(&ch->mu);
        return TEP_CHAN_WOULD_BLOCK;
    }
    if (has_deadline && ms == 0) {
        pthread_mutex_unlock(&ch->mu);
        return TEP_CHAN_TIMEOUT;
    }
    if (has_deadline) {
        pthread_mutex_unlock(&ch->mu);
        if (tep_chan_deadline_from_ms(ms, &deadline) != 0) return TEP_CHAN_TIMEOUT;
        deadline_ready = 1;
        pthread_mutex_lock(&ch->mu);
        s = tep_rdv_pop(&ch->rdv_send_head, &ch->rdv_send_tail);
        if (s != NULL) {
            if (ch->elem_size > 0) memcpy(out, s->send_item, ch->elem_size);
            s->matched = 1;
            if (s->has_cv) pthread_cond_signal(&s->cv);
            pthread_mutex_unlock(&ch->mu);
            return TEP_CHAN_OK;
        }
        if (ch->senders == 0) {
            pthread_mutex_unlock(&ch->mu);
            return TEP_CHAN_DISCONNECTED;
        }
    }

    TepRdvNode node;
    memset(&node, 0, sizeof(node));
    if (tep_chan_cond_init_monotonic(&node.cv) != 0) {
        pthread_mutex_unlock(&ch->mu);
        return TEP_CHAN_TIMEOUT;
    }
    node.has_cv = 1;
    node.recv_out = out;
    tep_rdv_push(&ch->rdv_recv_head, &ch->rdv_recv_tail, &node);

    int timed_out = 0;
    while (!node.matched && ch->senders > 0) {
        if (deadline_ready) {
            int rc = tep_cond_wait_until(&node.cv, &ch->mu, &deadline);
            if (rc == ETIMEDOUT) {
                timed_out = 1;
                break;
            }
        } else {
            pthread_cond_wait(&node.cv, &ch->mu);
        }
    }

    int status;
    if (node.matched) {
        status = TEP_CHAN_OK;
    } else {
        tep_rdv_unlink(&ch->rdv_recv_head, &ch->rdv_recv_tail, &node);
        status = (ch->senders == 0)
            ? TEP_CHAN_DISCONNECTED
            : (timed_out ? TEP_CHAN_TIMEOUT : TEP_CHAN_DISCONNECTED);
    }
    pthread_mutex_unlock(&ch->mu);
    pthread_cond_destroy(&node.cv);
    return status;
}

static int tep_chan_send_impl(
    TepChannel *ch,
    const void *item,
    int nonblocking,
    int has_deadline,
    uint64_t ms
) {
    if (ch == NULL) return TEP_CHAN_DISCONNECTED;
    if (ch->kind == TEP_CHAN_KIND_RENDEZVOUS) {
        return tep_chan_rdv_send_impl(ch, item, nonblocking, has_deadline, ms);
    }

    struct timespec deadline = {0, 0};
    int have_deadline = 0;

    pthread_mutex_lock(&ch->mu);
    if (ch->kind == TEP_CHAN_KIND_BOUNDED) {
        if (ch->receivers == 0) {
            pthread_mutex_unlock(&ch->mu);
            return TEP_CHAN_DISCONNECTED;
        }
        if (ch->len == ch->cap) {
            if (nonblocking) {
                pthread_mutex_unlock(&ch->mu);
                return TEP_CHAN_WOULD_BLOCK;
            }
            if (has_deadline && ms == 0) {
                pthread_mutex_unlock(&ch->mu);
                return TEP_CHAN_TIMEOUT;
            }
            if (has_deadline) {
                pthread_mutex_unlock(&ch->mu);
                if (tep_chan_deadline_from_ms(ms, &deadline) != 0) return TEP_CHAN_TIMEOUT;
                have_deadline = 1;
                pthread_mutex_lock(&ch->mu);
            }
            ch->waiting_send++;
            int timed_out = 0;
            while (ch->receivers > 0 && ch->len == ch->cap) {
                if (have_deadline) {
                    int rc = tep_cond_wait_until(&ch->not_full, &ch->mu, &deadline);
                    if (rc == ETIMEDOUT) {
                        timed_out = 1;
                        break;
                    }
                } else {
                    pthread_cond_wait(&ch->not_full, &ch->mu);
                }
            }
            ch->waiting_send--;
            if (ch->receivers == 0) {
                pthread_mutex_unlock(&ch->mu);
                return TEP_CHAN_DISCONNECTED;
            }
            if (ch->len == ch->cap) {
                pthread_mutex_unlock(&ch->mu);
                return timed_out ? TEP_CHAN_TIMEOUT : TEP_CHAN_DISCONNECTED;
            }
        }
    } else {
        /* Unbounded channel. */
        if (ch->receivers == 0) {
            pthread_mutex_unlock(&ch->mu);
            return TEP_CHAN_DISCONNECTED;
        }
        if (ch->len == ch->cap && !tep_chan_grow_locked(ch)) {
            pthread_mutex_unlock(&ch->mu);
            tep_chan_oom();
        }
    }

    tep_chan_push_buf_locked(ch, item);
    // The count includes signalled threads until they reacquire mu.
    // Each previous item already offered a wake. New sleepers can only
    // register at length zero, so surplus notifications do no work.
    if (ch->len <= ch->waiting_recv) pthread_cond_signal(&ch->not_empty);
    if (ch->select_head != NULL) tep_chan_notify_select_locked(ch);
    pthread_mutex_unlock(&ch->mu);
    return TEP_CHAN_OK;
}

static int tep_chan_recv_impl(
    TepChannel *ch,
    void *out,
    int nonblocking,
    int has_deadline,
    uint64_t ms
) {
    if (ch == NULL) return TEP_CHAN_DISCONNECTED;
    if (ch->kind == TEP_CHAN_KIND_RENDEZVOUS) {
        return tep_chan_rdv_recv_impl(ch, out, nonblocking, has_deadline, ms);
    }

    struct timespec deadline = {0, 0};
    int have_deadline = 0;

    pthread_mutex_lock(&ch->mu);
    if (ch->len == 0) {
        if (ch->senders == 0) {
            pthread_mutex_unlock(&ch->mu);
            return TEP_CHAN_DISCONNECTED;
        }
        if (nonblocking) {
            pthread_mutex_unlock(&ch->mu);
            return TEP_CHAN_WOULD_BLOCK;
        }
        if (has_deadline && ms == 0) {
            pthread_mutex_unlock(&ch->mu);
            return TEP_CHAN_TIMEOUT;
        }
        if (has_deadline) {
            pthread_mutex_unlock(&ch->mu);
            if (tep_chan_deadline_from_ms(ms, &deadline) != 0) return TEP_CHAN_TIMEOUT;
            have_deadline = 1;
            pthread_mutex_lock(&ch->mu);
        }
        ch->waiting_recv++;
        int timed_out = 0;
        while (ch->len == 0 && ch->senders > 0) {
            if (have_deadline) {
                int rc = tep_cond_wait_until(&ch->not_empty, &ch->mu, &deadline);
                if (rc == ETIMEDOUT) {
                    timed_out = 1;
                    break;
                }
            } else {
                pthread_cond_wait(&ch->not_empty, &ch->mu);
            }
        }
        ch->waiting_recv--;
        if (ch->len == 0) {
            int disc = (ch->senders == 0);
            pthread_mutex_unlock(&ch->mu);
            if (disc) return TEP_CHAN_DISCONNECTED;
            return timed_out ? TEP_CHAN_TIMEOUT : TEP_CHAN_DISCONNECTED;
        }
    }

    tep_chan_pop_buf_locked(ch, out);
    if (ch->kind == TEP_CHAN_KIND_BOUNDED && ch->cap - ch->len <= ch->waiting_send) {
        pthread_cond_signal(&ch->not_full);
    }
    pthread_mutex_unlock(&ch->mu);
    return TEP_CHAN_OK;
}

/* ========================= MPMC Channel Public API ========================= */

void *tep_rt_chan_bounded(size_t cap, size_t elem_size, size_t elem_align, TepDropFn drop_fn) {
    TepChanKind kind = (cap == 0) ? TEP_CHAN_KIND_RENDEZVOUS : TEP_CHAN_KIND_BOUNDED;
    return tep_chan_create(kind, cap, elem_size, elem_align, drop_fn);
}

void *tep_rt_chan_unbounded(size_t elem_size, size_t elem_align, TepDropFn drop_fn) {
    return tep_chan_create(TEP_CHAN_KIND_UNBOUNDED, 0, elem_size, elem_align, drop_fn);
}

void tep_rt_chan_sender_clone(void *ch_ptr) {
    if (ch_ptr == NULL) return;
    TepChannel *ch = (TepChannel *)ch_ptr;
    pthread_mutex_lock(&ch->mu);
    ch->senders++;
    pthread_mutex_unlock(&ch->mu);
}

void tep_rt_chan_receiver_clone(void *ch_ptr) {
    if (ch_ptr == NULL) return;
    TepChannel *ch = (TepChannel *)ch_ptr;
    pthread_mutex_lock(&ch->mu);
    ch->receivers++;
    pthread_mutex_unlock(&ch->mu);
}

void tep_rt_chan_sender_drop(void *ch_ptr) {
    if (ch_ptr == NULL) return;
    TepChannel *ch = (TepChannel *)ch_ptr;
    int destroy = 0;
    pthread_mutex_lock(&ch->mu);
    if (ch->senders > 0) ch->senders--;
    if (ch->senders == 0) {
        if (ch->kind == TEP_CHAN_KIND_RENDEZVOUS) {
            tep_rdv_signal_all_locked(ch->rdv_recv_head);
        } else {
            pthread_cond_broadcast(&ch->not_empty);
        }
        if (ch->select_head != NULL) tep_chan_notify_select_locked(ch);
        if (ch->receivers == 0 && ch->selectors == 0) destroy = 1;
    }
    pthread_mutex_unlock(&ch->mu);
    if (destroy) tep_chan_destroy(ch);
}

void tep_rt_chan_receiver_drop(void *ch_ptr) {
    if (ch_ptr == NULL) return;
    TepChannel *ch = (TepChannel *)ch_ptr;
    int destroy = 0;
    pthread_mutex_lock(&ch->mu);
    if (ch->receivers > 0) ch->receivers--;
    if (ch->receivers == 0) {
        if (ch->kind == TEP_CHAN_KIND_RENDEZVOUS) {
            tep_rdv_signal_all_locked(ch->rdv_send_head);
        } else {
            pthread_cond_broadcast(&ch->not_full);
        }
        if (ch->select_head != NULL) tep_chan_notify_select_locked(ch);
        if (ch->senders == 0 && ch->selectors == 0) destroy = 1;
    }
    pthread_mutex_unlock(&ch->mu);
    if (destroy) tep_chan_destroy(ch);
}

/* Explicit close decrements the sender refcount; the send half closes once the last sender drops. */
void tep_rt_chan_close_sender(void *ch_ptr) {
    tep_rt_chan_sender_drop(ch_ptr);
}

int tep_rt_chan_send(void *ch_ptr, const void *item) {
    return tep_chan_send_impl((TepChannel *)ch_ptr, item, 0, 0, 0);
}

int tep_rt_chan_try_send(void *ch_ptr, const void *item) {
    return tep_chan_send_impl((TepChannel *)ch_ptr, item, 1, 0, 0);
}

int tep_rt_chan_send_timeout_ms(void *ch_ptr, const void *item, uint64_t ms) {
    return tep_chan_send_impl((TepChannel *)ch_ptr, item, 0, 1, ms);
}

int tep_rt_chan_recv(void *ch_ptr, void *out) {
    return tep_chan_recv_impl((TepChannel *)ch_ptr, out, 0, 0, 0);
}

int tep_rt_chan_try_recv(void *ch_ptr, void *out) {
    return tep_chan_recv_impl((TepChannel *)ch_ptr, out, 1, 0, 0);
}

int tep_rt_chan_recv_timeout_ms(void *ch_ptr, void *out, uint64_t ms) {
    return tep_chan_recv_impl((TepChannel *)ch_ptr, out, 0, 1, ms);
}

size_t tep_rt_chan_len(void *ch_ptr) {
    if (ch_ptr == NULL) return 0;
    TepChannel *ch = (TepChannel *)ch_ptr;
    pthread_mutex_lock(&ch->mu);
    size_t len = ch->len;
    pthread_mutex_unlock(&ch->mu);
    return len;
}

size_t tep_rt_chan_cap(void *ch_ptr) {
    if (ch_ptr == NULL) return 0;
    TepChannel *ch = (TepChannel *)ch_ptr;
    if (ch->kind == TEP_CHAN_KIND_UNBOUNDED) return SIZE_MAX;
    return ch->cap;
}

int tep_rt_chan_is_disconnected(void *ch_ptr) {
    if (ch_ptr == NULL) return 1;
    TepChannel *ch = (TepChannel *)ch_ptr;
    pthread_mutex_lock(&ch->mu);
    int disc = (ch->senders == 0 || ch->receivers == 0);
    pthread_mutex_unlock(&ch->mu);
    return disc ? 1 : 0;
}

/* ============================ Oneshot Public API =========================== */

static void tep_oneshot_destroy(TepOneshot *os) {
    if (os->has_value && os->drop_fn != NULL) {
        void *slot = (os->elem_size > 0)
            ? (void *)os->slot
            : (void *)&tep_chan_zst_storage;
        os->drop_fn(slot);
        os->has_value = 0;
    }
    if (os->elem_align > _Alignof(TepOneshot)) free(os->slot);
    pthread_cond_destroy(&os->cv);
    pthread_mutex_destroy(&os->mu);
    free(os);
}

static int tep_oneshot_recv_impl(
    TepOneshot *os,
    void *out,
    int nonblocking,
    int has_deadline,
    uint64_t ms
) {
    if (os == NULL) return TEP_CHAN_DISCONNECTED;
    struct timespec deadline = {0, 0};
    int have_deadline = 0;

    pthread_mutex_lock(&os->mu);
    if (!os->has_value) {
        if (os->recv_taken || !os->sender_alive) {
            pthread_mutex_unlock(&os->mu);
            return TEP_CHAN_DISCONNECTED;
        }
        if (nonblocking) {
            pthread_mutex_unlock(&os->mu);
            return TEP_CHAN_WOULD_BLOCK;
        }
        if (has_deadline && ms == 0) {
            pthread_mutex_unlock(&os->mu);
            return TEP_CHAN_TIMEOUT;
        }
        if (has_deadline) {
            pthread_mutex_unlock(&os->mu);
            if (tep_chan_deadline_from_ms(ms, &deadline) != 0) return TEP_CHAN_TIMEOUT;
            have_deadline = 1;
            pthread_mutex_lock(&os->mu);
        }
        int timed_out = 0;
        while (!os->has_value && !os->recv_taken && os->sender_alive) {
            if (have_deadline) {
                int rc = tep_cond_wait_until(&os->cv, &os->mu, &deadline);
                if (rc == ETIMEDOUT) {
                    timed_out = 1;
                    break;
                }
            } else {
                pthread_cond_wait(&os->cv, &os->mu);
            }
        }
        if (!os->has_value) {
            int disc = (os->recv_taken || !os->sender_alive);
            pthread_mutex_unlock(&os->mu);
            if (disc) return TEP_CHAN_DISCONNECTED;
            return timed_out ? TEP_CHAN_TIMEOUT : TEP_CHAN_DISCONNECTED;
        }
    }

    if (os->elem_size > 0) memcpy(out, os->slot, os->elem_size);
    os->has_value = 0;
    os->recv_taken = 1;
    pthread_mutex_unlock(&os->mu);
    return TEP_CHAN_OK;
}

void *tep_rt_oneshot_new(size_t elem_size, size_t elem_align, TepDropFn drop_fn) {
    size_t norm_align = 1;
    if (!tep_chan_norm_align(elem_align, &norm_align)) return NULL;
    if (elem_size > (size_t)PTRDIFF_MAX - sizeof(TepOneshot)) return NULL;

    size_t bytes = norm_align <= _Alignof(TepOneshot) ? elem_size : 0;
    unsigned char *slot = NULL;
    if (elem_size > 0 && !bytes) {
        slot = tep_chan_alloc_aligned(elem_size, norm_align);
        if (slot == NULL) return NULL;
    }

    TepOneshot *os = malloc(sizeof(*os) + bytes);
    if (os == NULL) {
        free(slot);
        return NULL;
    }
    memset(os, 0, sizeof(*os));
    if (pthread_mutex_init(&os->mu, NULL) != 0) {
        free(slot);
        free(os);
        return NULL;
    }
    if (tep_chan_cond_init_monotonic(&os->cv) != 0) {
        pthread_mutex_destroy(&os->mu);
        free(slot);
        free(os);
        return NULL;
    }

    os->elem_size = elem_size;
    os->elem_align = norm_align;
    os->drop_fn = drop_fn;
    os->slot = bytes ? (unsigned char *)(os + 1) : slot;
    os->sender_alive = 1;
    os->receiver_alive = 1;
    return os;
}

int tep_rt_oneshot_send(void *os_ptr, const void *item) {
    if (os_ptr == NULL) return TEP_CHAN_DISCONNECTED;
    TepOneshot *os = (TepOneshot *)os_ptr;
    pthread_mutex_lock(&os->mu);
    if (!os->receiver_alive || os->sent) {
        pthread_mutex_unlock(&os->mu);
        return TEP_CHAN_DISCONNECTED;
    }
    if (os->elem_size > 0) memcpy(os->slot, item, os->elem_size);
    os->has_value = 1;
    os->sent = 1;
    pthread_cond_signal(&os->cv);
    pthread_mutex_unlock(&os->mu);
    return TEP_CHAN_OK;
}

void tep_rt_oneshot_sender_drop(void *os_ptr) {
    if (os_ptr == NULL) return;
    TepOneshot *os = (TepOneshot *)os_ptr;
    int destroy = 0;
    pthread_mutex_lock(&os->mu);
    os->sender_alive = 0;
    pthread_cond_broadcast(&os->cv);
    if (!os->receiver_alive) destroy = 1;
    pthread_mutex_unlock(&os->mu);
    if (destroy) tep_oneshot_destroy(os);
}

int tep_rt_oneshot_recv(void *os_ptr, void *out) {
    return tep_oneshot_recv_impl((TepOneshot *)os_ptr, out, 0, 0, 0);
}

int tep_rt_oneshot_try_recv(void *os_ptr, void *out) {
    return tep_oneshot_recv_impl((TepOneshot *)os_ptr, out, 1, 0, 0);
}

int tep_rt_oneshot_recv_timeout_ms(void *os_ptr, void *out, uint64_t ms) {
    return tep_oneshot_recv_impl((TepOneshot *)os_ptr, out, 0, 1, ms);
}

void tep_rt_oneshot_receiver_drop(void *os_ptr) {
    if (os_ptr == NULL) return;
    TepOneshot *os = (TepOneshot *)os_ptr;
    // Only the last endpoint owns the slot destructor. Otherwise the sender
    // could free the slot while a receiver executes the payload destructor.
    pthread_mutex_lock(&os->mu);
    os->receiver_alive = 0;
    int destroy = !os->sender_alive;
    pthread_mutex_unlock(&os->mu);
    if (destroy) tep_oneshot_destroy(os);
}

/* ============================ Select Public API ============================ */

static int tep_select_scan_ready(TepSelect *sel, size_t *out_index) {
    size_t n = sel->len;
    if (n == 0) return 0;
    size_t start = atomic_load_explicit(&sel->cursor, memory_order_relaxed) % n;
    for (size_t i = 0; i < n; ++i) {
        size_t idx = (start + i) % n;
        TepChannel *ch = sel->ops[idx];
        pthread_mutex_lock(&ch->mu);
        int ready = tep_chan_is_recv_ready_locked(ch);
        pthread_mutex_unlock(&ch->mu);
        if (ready) {
            atomic_store_explicit(&sel->cursor, (idx + 1) % n, memory_order_relaxed);
            if (out_index != NULL) *out_index = idx;
            return 1;
        }
    }
    return 0;
}

static void tep_select_unlink_all(TepSelectNode *nodes, size_t count) {
    for (size_t i = 0; i < count; ++i) {
        TepSelectNode *nd = &nodes[i];
        pthread_mutex_lock(&nd->ch->mu);
        tep_select_unlink(nd->ch, nd);
        pthread_mutex_unlock(&nd->ch->mu);
    }
}

static int tep_select_wait(
    TepSelect *sel,
    int has_deadline,
    struct timespec deadline,
    size_t *out_index
) {
    size_t n = sel->len;
    if (n == 0) return TEP_CHAN_DISCONNECTED;

    if (tep_select_scan_ready(sel, out_index)) return TEP_CHAN_OK;

    TepSelectState st;
    st.notified = 0;
    if (pthread_mutex_init(&st.mu, NULL) != 0) return TEP_CHAN_TIMEOUT;
    if (tep_chan_cond_init_monotonic(&st.cv) != 0) {
        pthread_mutex_destroy(&st.mu);
        return TEP_CHAN_TIMEOUT;
    }

    TepSelectNode stack_nodes[16];
    TepSelectNode *nodes = stack_nodes;
    if (n > 16) {
        if (n > SIZE_MAX / sizeof(*nodes)) {
            pthread_cond_destroy(&st.cv);
            pthread_mutex_destroy(&st.mu);
            return TEP_CHAN_TIMEOUT;
        }
        nodes = malloc(n * sizeof(*nodes));
        if (nodes == NULL) {
            pthread_cond_destroy(&st.cv);
            pthread_mutex_destroy(&st.mu);
            return TEP_CHAN_TIMEOUT;
        }
    }

    size_t start = atomic_load_explicit(&sel->cursor, memory_order_relaxed) % n;
    size_t inserted = 0;
    for (size_t i = 0; i < n; ++i) {
        size_t idx = (start + i) % n;
        TepChannel *ch = sel->ops[idx];
        pthread_mutex_lock(&ch->mu);
        if (tep_chan_is_recv_ready_locked(ch)) {
            pthread_mutex_unlock(&ch->mu);
            tep_select_unlink_all(nodes, inserted);
            if (nodes != stack_nodes) free(nodes);
            pthread_cond_destroy(&st.cv);
            pthread_mutex_destroy(&st.mu);
            atomic_store_explicit(&sel->cursor, (idx + 1) % n, memory_order_relaxed);
            if (out_index != NULL) *out_index = idx;
            return TEP_CHAN_OK;
        }
        TepSelectNode *nd = &nodes[inserted++];
        nd->ch = ch;
        nd->state = &st;
        tep_select_push(ch, nd);
        pthread_mutex_unlock(&ch->mu);
    }

    int found = 0;
    size_t found_idx = 0;
    int timed_out = 0;
    for (;;) {
        if (tep_select_scan_ready(sel, &found_idx)) {
            found = 1;
            break;
        }
        pthread_mutex_lock(&st.mu);
        while (!st.notified) {
            if (has_deadline) {
                int rc = tep_cond_wait_until(&st.cv, &st.mu, &deadline);
                if (rc == ETIMEDOUT) {
                    timed_out = 1;
                    break;
                }
            } else {
                pthread_cond_wait(&st.cv, &st.mu);
            }
        }
        st.notified = 0;
        pthread_mutex_unlock(&st.mu);
        if (timed_out) {
            if (tep_select_scan_ready(sel, &found_idx)) found = 1;
            break;
        }
    }

    tep_select_unlink_all(nodes, inserted);
    if (nodes != stack_nodes) free(nodes);
    pthread_cond_destroy(&st.cv);
    pthread_mutex_destroy(&st.mu);

    if (found) {
        if (out_index != NULL) *out_index = found_idx;
        return TEP_CHAN_OK;
    }
    return TEP_CHAN_TIMEOUT;
}

void *tep_rt_select_new(void) {
    return calloc(1, sizeof(TepSelect));
}

size_t tep_rt_select_add_recv(void *sel_ptr, void *ch_ptr) {
    if (sel_ptr == NULL || ch_ptr == NULL) return SIZE_MAX;
    TepSelect *sel = (TepSelect *)sel_ptr;
    if (sel->len == sel->cap) {
        size_t limit = SIZE_MAX / sizeof(*sel->ops);
        if (sel->cap >= limit) return SIZE_MAX;
        size_t new_cap = (sel->cap == 0) ? 8 : (sel->cap > limit / 2 ? limit : sel->cap * 2);
        TepChannel **new_ops = realloc(sel->ops, new_cap * sizeof(*sel->ops));
        if (new_ops == NULL) return SIZE_MAX;
        sel->ops = new_ops;
        sel->cap = new_cap;
    }
    size_t idx = sel->len;
    TepChannel *ch = ch_ptr;
    pthread_mutex_lock(&ch->mu);
    ch->selectors++;
    pthread_mutex_unlock(&ch->mu);
    sel->ops[sel->len++] = ch;
    return idx;
}

int tep_rt_select_try_ready(void *sel_ptr, size_t *out_index) {
    if (sel_ptr == NULL) return TEP_CHAN_WOULD_BLOCK;
    TepSelect *sel = (TepSelect *)sel_ptr;
    if (sel->len == 0) return TEP_CHAN_WOULD_BLOCK;
    return tep_select_scan_ready(sel, out_index) ? TEP_CHAN_OK : TEP_CHAN_WOULD_BLOCK;
}

int tep_rt_select_ready(void *sel_ptr, size_t *out_index) {
    if (sel_ptr == NULL) return TEP_CHAN_DISCONNECTED;
    TepSelect *sel = (TepSelect *)sel_ptr;
    if (sel->len == 0) return TEP_CHAN_DISCONNECTED;
    struct timespec zero = {0, 0};
    return tep_select_wait(sel, 0, zero, out_index);
}

int tep_rt_select_ready_timeout_ms(void *sel_ptr, uint64_t ms, size_t *out_index) {
    if (sel_ptr == NULL) return TEP_CHAN_DISCONNECTED;
    TepSelect *sel = (TepSelect *)sel_ptr;
    if (sel->len == 0) return TEP_CHAN_DISCONNECTED;
    if (ms == 0) {
        return tep_select_scan_ready(sel, out_index) ? TEP_CHAN_OK : TEP_CHAN_TIMEOUT;
    }
    struct timespec deadline;
    if (tep_chan_deadline_from_ms(ms, &deadline) != 0) return TEP_CHAN_TIMEOUT;
    return tep_select_wait(sel, 1, deadline, out_index);
}

void tep_rt_select_drop(void *sel_ptr) {
    if (sel_ptr == NULL) return;
    TepSelect *sel = (TepSelect *)sel_ptr;
    for (size_t i = 0; i < sel->len; ++i) {
        TepChannel *ch = sel->ops[i];
        pthread_mutex_lock(&ch->mu);
        int destroy = --ch->selectors == 0 && !ch->senders && !ch->receivers;
        pthread_mutex_unlock(&ch->mu);
        if (destroy) tep_chan_destroy(ch);
    }
    free(sel->ops);
    free(sel);
}
