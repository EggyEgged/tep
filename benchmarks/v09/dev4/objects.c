// Build against one snapshot at a time, e.g. clang -O3 -Iruntime -fstack-usage ...
#include "host.c"
#define SHOW(t) printf(#t " %zu %zu\n", sizeof(t), _Alignof(t))

int main(void) {
    SHOW(TepBuffer);
    SHOW(TepPoolTask);
    SHOW(TepAsyncTask);
    SHOW(TepAsyncWaker);
    SHOW(TepAsyncRootWaiter);
    SHOW(TepAsyncCancelToken);
    SHOW(TepAsyncRuntime);
}
