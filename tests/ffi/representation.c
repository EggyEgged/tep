#include <assert.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include "representation.h"

// Independent definitions, including native C bitfields and tail padding.
union RawWord { float x; uint32_t bytes; uint8_t lo; };
struct Packet { uint8_t type; uint64_t n; } __attribute__((packed));
struct Entry { uint32_t i; uint8_t enabled; } __attribute__((aligned(16)));
struct Options { unsigned type:3, n:21, status:8; };
struct Expected {
    struct Packet header;
    union RawWord data;
    struct Options options;
    struct Entry entries[2];
    uint8_t end;
};

struct Receiver { int16_t last; };
static void notify(struct Receiver *receiver, int16_t value) {
    receiver->last = value;
}

int main(void) {
    struct Receiver receiver = {0};
    const struct Hooks hooks = {notify, &receiver};
    frame_notify(&hooks, -1200);
    assert(receiver.last == -1200);
    _Static_assert(sizeof(struct Wire) == sizeof(struct Packet), "packed size");
    _Static_assert(offsetof(struct Wire, length) == offsetof(struct Packet, n), "packed offset");
    _Static_assert(sizeof(struct Slot) == sizeof(struct Entry), "aligned stride");
    _Static_assert(_Alignof(struct Slot) == _Alignof(struct Entry), "aligned storage");
    _Static_assert(sizeof(struct Flags) == sizeof(struct Options), "bitfields");
    _Static_assert(sizeof(union Word) == sizeof(union RawWord), "union");
    _Static_assert(sizeof(struct Frame) == sizeof(struct Expected), "whole layout");
    assert(frame_size() == sizeof(struct Expected));
    assert(frame_align() == _Alignof(struct Expected));
    assert(slots_offset() == offsetof(struct Expected, entries));
    struct Frame f = {
        .head = {5, 0x100000005ULL}, .word = {.number = 1.0f},
        .flags = {7, 0x12345, 39}, .slots = {{1, 1}, {2, 1}}, .tail = 15
    };
    assert(frame_edit(&f) == 0x3f80002aU);
    assert(f.head.tag == 5 && f.head.length == 0x100000016ULL);
    assert(f.word.low == 42 && f.word.bits == 0x3f80002aU);
    struct Options expected = {7, 0x12346, 0xfe};
    assert(memcmp(&expected, &f.flags, sizeof expected) == 0);
    assert(f.slots[0].active == 1 && f.slots[1].active == 0);
    assert(f.slots[1].index == 2 && f.tail == 15);
}
