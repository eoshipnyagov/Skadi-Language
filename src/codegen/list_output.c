/* Streaming display: no owning Text, list clone, or buffer proportional to the list. */
static bool sk_list_output_quoted(const unsigned char *data, size_t length, int quote, bool byte) {
    if (fputc(quote, stdout) == EOF) return false;
    size_t start = 0;
    for (size_t i = 0; i < length; ++i) {
        unsigned char c = data[i];
        const char *escaped = NULL; size_t count = 2;
        char hex[4] = {'\\','x',0,0};
        if (c == '\\') escaped = "\\\\";
        else if (c == (unsigned char)quote) escaped = quote == '"' ? "\\\"" : "\\'";
        else if (!c) escaped = "\\0";
        else if (c == '\n') escaped = "\\n";
        else if (c == '\r') escaped = "\\r";
        else if (c == '\t') escaped = "\\t";
        else if (c < 32 || c == 127 || (byte && c >= 128)) {
            const char *digits = "0123456789abcdef";
            hex[2] = digits[c >> 4]; hex[3] = digits[c & 15]; escaped = hex; count = 4;
        }
        if (escaped) {
            if (i > start && fwrite(data + start,1,i - start,stdout) != i - start) return false;
            if (fwrite(escaped,1,count,stdout) != count) return false;
            start = i + 1;
        }
    }
    if (length > start && fwrite(data + start,1,length - start,stdout) != length - start) return false;
    return fputc(quote,stdout) != EOF;
}
