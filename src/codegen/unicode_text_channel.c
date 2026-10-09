/* Private Unicode carrier wrappers over the same channel synchronization layer.
   Queue ownership is transferred only after successful publication. */
static int64_t sk_channel_send_for_unicode_text(SkChannel *channel, SkUnicodeText value, int64_t timeout_ns) {
    SkUnicodeText copy = {0};
    if (!sk_unicode_payload_copy(value, &copy, NULL)) return SK_CHANNEL_NO_MEMORY;
    SkChannelStatus status = sk_channel_send_raw(channel, &copy, timeout_ns);
    if (status != SK_CHANNEL_OK) sk_unicode_payload_drop(&copy);
    return status;
}
static bool sk_channel_try_send_unicode_text(SkChannel *channel, SkUnicodeText value) {
    if (!sk_channel_payload_can_try_send(channel)) return false;
    SkUnicodeText copy = {0};
    if (!sk_unicode_payload_copy(value, &copy, NULL)) return false;
    bool sent = sk_channel_try_send_raw(channel, &copy);
    if (!sent) sk_unicode_payload_drop(&copy);
    return sent;
}
static SkChannelStatus sk_channel_receive_unicode_text(SkChannel *channel, SkUnicodeTextBinding *out,
                                                       int64_t timeout_ns) {
    SkUnicodeTextBinding incoming = sk_unicode_binding_empty(NULL);
    SkChannelStatus status = sk_channel_receive_raw(channel, &incoming.value, timeout_ns);
    if (status != SK_CHANNEL_OK) return status;
    bool copied = sk_unicode_binding_take(out, &incoming, NULL);
    sk_unicode_binding_drop(&incoming);
    return copied ? SK_CHANNEL_OK : SK_CHANNEL_NO_MEMORY;
}
