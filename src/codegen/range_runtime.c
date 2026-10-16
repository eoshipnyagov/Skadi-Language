/* A stack cursor, independent of the source integer width. No cardinality calculation. */
typedef struct { int64_t current, stop, step; bool active; } SkRange;
static SkRange sk_range_create(int64_t start, int64_t stop, int64_t step) {
    if (!step) sk_numeric_panic("range step must not be zero");
    return (SkRange){start, stop, step, step > 0 ? start < stop : start > stop};
}
static void sk_range_advance(SkRange *range) {
    if (!range->active) return;
    /* Unsigned distance remains exact across the full signed range, including INT64_MIN. */
    uint64_t distance = range->step > 0
        ? (uint64_t)range->stop - (uint64_t)range->current
        : (uint64_t)range->current - (uint64_t)range->stop;
    uint64_t stride = range->step > 0 ? (uint64_t)range->step
        : (uint64_t)(-(range->step + 1)) + 1;
    if (stride >= distance) { range->active = false; return; }
    /* The next value is strictly inside the signed stop boundary, so this cannot overflow. */
    range->current += range->step;
}
