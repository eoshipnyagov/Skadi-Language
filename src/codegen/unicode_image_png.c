/* Decode a PNG into owned RGBA8 pixels. The file header determines the
   dimensions; callers do not supply them.

   Decoding is provided by the vendored stb_image.h (v2.34, commit
   21866938dc8288aec83f31bb02e655a0d3847cd7), dual MIT/public domain; the
   license text is included in that header. */
static bool sk_unicode_image_load_png(SkUnicodePathArgument path, SkImage *target,
                                      SkUnicodeTextError *error) {
    FILE *file = sk_unicode_open_path_mode(path, "rb", error);
    if (!file) return false;
    int width = 0, height = 0, channels = 0;
    unsigned char *pixels = stbi_load_from_file(file, &width, &height, &channels, 4);
    int close_result = fclose(file);
    (void)channels;
    if (!pixels) return sk_unicode_text_error(error, SK_UNICODE_TEXT_IO_ERROR, 0);
    if (close_result != 0 || width <= 0 || height <= 0) {
        stbi_image_free(pixels);
        return sk_unicode_text_error(error, SK_UNICODE_TEXT_IO_ERROR, 0);
    }
    SkImage fresh = {pixels, (int32_t)width, (int32_t)height};
    return sk_unicode_image_take(target, &fresh, NULL);
}
