// Exclusive RAM for the foreground task. Never allocate from an IRQ.
#include <stdint.h>

_Alignas(16) static unsigned char arena[4096];

uintptr_t tep_heap_start(void) { return (uintptr_t)arena; }
uintptr_t tep_heap_end(void) { return (uintptr_t)(arena + sizeof arena); }
