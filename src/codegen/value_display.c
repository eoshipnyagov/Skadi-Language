/* Human-readable values, not serialization. Bounded stack storage, no Text allocation or locale mutation. */
typedef struct { char bytes[384]; size_t length; bool valid; } SkValueDisplay;
static void sk_display_append(SkValueDisplay *out, const char *bytes, size_t length) {
    if (!out->valid) return;
    if (length > sizeof(out->bytes) - out->length) { out->valid = false; return; }
    memcpy(out->bytes + out->length, bytes, length);
    out->length += length;
}
static void sk_display_word(SkValueDisplay *out, const char *word) {
    sk_display_append(out, word, strlen(word));
}
static void sk_display_unsigned(SkValueDisplay *out, uint64_t value) {
    char digits[20]; size_t count = 0;
    do { digits[count++] = (char)('0' + value % 10); value /= 10; } while (value);
    while (count) sk_display_append(out, &digits[--count], 1);
}
static uint64_t sk_display_magnitude(int64_t value) {
    return value < 0 ? (uint64_t)(-(value + 1)) + 1 : (uint64_t)value;
}
static void sk_display_signed(SkValueDisplay *out, int64_t value) {
    if (value < 0) sk_display_word(out, "-");
    sk_display_unsigned(out, sk_display_magnitude(value));
}
/* %g has no grouping flag. Replace only the locale decimal separator in its mantissa. */
static void sk_display_decimal(SkValueDisplay *out, const char *number, size_t length) {
    size_t i = 0;
    if (i < length && (number[i] == '-' || number[i] == '+'))
        sk_display_append(out, &number[i++], 1);
    while (i < length && number[i] >= '0' && number[i] <= '9')
        sk_display_append(out, &number[i++], 1);
    if (i < length && number[i] != 'e' && number[i] != 'E') {
        sk_display_word(out, ".");
        do { ++i; } while (i < length && !(number[i] >= '0' && number[i] <= '9'));
    }
    sk_display_append(out, number + i, length - i);
}
static void sk_display_number(SkValueDisplay *out, double value) {
    if (isnan(value)) { sk_display_word(out, "nan"); return; }
    if (isinf(value)) { sk_display_word(out, signbit(value) ? "-inf" : "inf"); return; }
    if (value == 0) { sk_display_word(out, "0"); return; }
    char number[96];
    int length = snprintf(number, sizeof(number), "%.6g", value);
    if (length < 0 || (size_t)length >= sizeof(number)) { out->valid = false; return; }
    sk_display_decimal(out, number, (size_t)length);
}
static void sk_display_angle(SkValueDisplay *out, float radians) {
    sk_display_number(out, (double)radians * 180.0 / (double)3.14159265358979323846f);
    sk_display_word(out, "deg");
}
/* Integer quotient/remainder preserve all input bits before rounding six fractional places. */
static void sk_display_unit(SkValueDisplay *out, int64_t value, bool duration) {
    static const uint64_t times[] = {1, 1000, 1000000, 1000000000, UINT64_C(60000000000), UINT64_C(3600000000000)};
    static const char *time_names[] = {"ns", "us", "ms", "s", "min", "h"};
    static const uint64_t sizes[] = {1, 1024, 1048576, 1073741824, UINT64_C(1099511627776)};
    static const char *size_names[] = {"b", "kb", "mb", "gb", "tb"};
    const uint64_t *units = duration ? times : sizes;
    const char *const *names = duration ? time_names : size_names;
    size_t last = duration ? 5 : 4, unit = 0;
    uint64_t magnitude = sk_display_magnitude(value);
    while (unit < last && magnitude >= units[unit + 1]) ++unit;
    uint64_t divisor = units[unit];
    uint64_t whole = magnitude / divisor;
    uint64_t fraction = ((magnitude % divisor) * UINT64_C(1000000) + divisor / 2) / divisor;
    if (fraction == 1000000) { ++whole; fraction = 0; }
    if (unit < last && fraction == 0 && whole == units[unit + 1] / divisor) {
        ++unit; whole = 1;
    }
    if (value < 0) sk_display_word(out, "-");
    sk_display_unsigned(out, whole);
    if (fraction) {
        char digits[6];
        for (size_t i = 6; i > 0; --i) { digits[i - 1] = (char)('0' + fraction % 10); fraction /= 10; }
        size_t count = 6;
        while (count && digits[count - 1] == '0') --count;
        sk_display_word(out, ".");
        sk_display_append(out, digits, count);
    }
    sk_display_word(out, names[unit]);
}
static void sk_display_vector(SkValueDisplay *out, const float *components, size_t count) {
    sk_display_word(out, "(");
    for (size_t i = 0; i < count; ++i) {
        if (i) sk_display_word(out, ", ");
        sk_display_number(out, components[i]);
    }
    sk_display_word(out, ")");
}
