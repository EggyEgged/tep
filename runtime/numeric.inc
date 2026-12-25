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
static size_t decimal(char *buf, uint64_t low, uint64_t high, unsigned negative) {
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
