static size_t encode(char *s, uint32_t c) {
    if (c < 0x80) { s[0] = (char)c; return 1; }
    size_t len = c < 0x800 ? 2 : c < 0x10000 ? 3 : 4;
    for (size_t i = len - 1; i; --i) {
        s[i] = (char)(0x80 | (c & 63));
        c >>= 6;
    }
    s[0] = (char)((len == 2 ? 0xc0 : len == 3 ? 0xe0 : 0xf0) | c);
    return len;
}

// Pass the magnitude as two words to avoid target ABI classification of i128.
#if defined(__GNUC__)
__attribute__((noinline))
#endif
static size_t wide_decimal(char *buf, uint64_t low, uint64_t high, unsigned negative) {
    char tmp[40];
    size_t i = 0, j = 0;
#if defined(__SIZEOF_INT128__) && !defined(__wasm__)
    __uint128_t n = ((__uint128_t)high << 64) | low;
    do {
        tmp[i++] = (char)('0' + n % 10);
        n /= 10;
    } while (n);
#else
    // Long division by 10 in base 2^32. No 128-bit runtime helper required.
    uint32_t limbs[] = {high >> 32, (uint32_t)high, low >> 32, (uint32_t)low};
    do {
        uint64_t rem = 0;
        for (unsigned k = 0; k < 4; ++k) {
            uint64_t current = (rem << 32) | limbs[k];
            limbs[k] = (uint32_t)(current / 10);
            rem = current % 10;
        }
        tmp[i++] = (char)('0' + rem);
    } while (limbs[0] | limbs[1] | limbs[2] | limbs[3]);
#endif
    if (negative) buf[j++] = '-';
    while (i) buf[j++] = tmp[--i];
    return j;
}

// The caller proves room for the decimal representation. Up to four digits
// need just one quotient. For larger values find the end and fill backwards.
size_t tep_rt_decimal(char *out, uint64_t low, uint64_t high, unsigned negative) {
    if (high) return wide_decimal(out, low, high, negative);
    static const char pairs[] =
        "0001020304050607080910111213141516171819"
        "2021222324252627282930313233343536373839"
        "4041424344454647484950515253545556575859"
        "6061626364656667686970717273747576777879"
        "8081828384858687888990919293949596979899";
    char *dest = out;
    if (negative) *dest++ = '-';
    if (low < 10000) {
        unsigned v = (unsigned)low;
        if (v >= 100) {
            unsigned upper = v / 100;
            if (upper < 10) *dest++ = (char)('0' + upper);
            else {
                memcpy(dest, pairs + 2 * upper, 2);
                dest += 2;
            }
            v %= 100;
        } else if (v < 10) {
            *dest++ = (char)('0' + v);
            return (size_t)(dest - out);
        }
        memcpy(dest, pairs + 2 * v, 2);
        return (size_t)(dest + 2 - out);
    }
    // floor(bits * 1233 / 4096) == floor(log10(2^bits)) for bits=1..64.
    // A bits-wide value has that many digits, or one more above the cutoff.
    static const uint64_t powers[] = {
        1, 10, 100, 1000, 10000, 100000, 1000000, 10000000, 100000000, 1000000000,
        10000000000, 100000000000, 1000000000000, 10000000000000, 100000000000000,
        1000000000000000, 10000000000000000, 100000000000000000,
        1000000000000000000, UINT64_C(10000000000000000000)
    };
    unsigned bits = 64 - __builtin_clzll(low);
    unsigned width = (bits * 1233) >> 12;
    width += low >= powers[width];
    char *end = dest + width;
    while (low >= 100) {
        end -= 2;
        memcpy(end, pairs + 2 * (low % 100), 2);
        low /= 100;
    }
    if (low < 10) *dest = (char)('0' + low);
    else memcpy(dest, pairs + 2 * low, 2);
    return (size_t)(dest - out) + width;
}
