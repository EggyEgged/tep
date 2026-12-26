// Static layout and configured worker stack reservations. No timing here.
#include "host.c"
#include <assert.h>
static size_t stack(pthread_t thread) {
    pthread_attr_t attr;
    size_t n;
    assert(!pthread_getattr_np(thread, &attr));
    assert(!pthread_attr_getstacksize(&attr, &n));
    assert(!pthread_attr_destroy(&attr));
    return n;
}
int main(void) {
    TepPool *p = tep_rt_pool_new(2);
    void *pool;
    assert(p && !tep_rt_par_pool_new(4, &pool));
    TepParPool *q = pool;
    printf("%zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu\n", sizeof(TepSemaphore),
           sizeof(TepThreadHandle), sizeof(TepPoolTask), sizeof(TepPool), sizeof(TepChannel),
           sizeof(TepOneshot), sizeof(TepParDeque), sizeof(TepParPool), sizeof(TepParTask),
           sizeof(TepMutex), sizeof(TepRwLock), stack(p->workers[0]), stack(q->workers[0]));
    tep_rt_par_pool_drop(q);
    tep_rt_pool_drop(p);
}
