/* Explicit checked conversions; invalid input never changes the destination. */
static bool sk_unicode_symbol_from_text(SkUnicodeTextArgument text, uint32_t *out, SkUnicodeTextError *error) {
    uint32_t scalar;
    if (!sk_unicode_single_symbol(text, &scalar, NULL))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_INVALID_SYMBOL, 0);
    *out = scalar;
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
static bool sk_unicode_symbol_from_code(uint64_t code, uint32_t *out, SkUnicodeTextError *error) {
    if (code > UINT32_C(0x10ffff) || !sk_unicode_scalar((uint32_t)code))
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_INVALID_SYMBOL, 0);
    *out = (uint32_t)code;
    if (error) *error = (SkUnicodeTextError){0};
    return true;
}
