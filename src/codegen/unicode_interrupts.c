static SkInterrupt *sk_unicode_interrupt_empty(SkMemoryRegion *unused) { (void)unused; return NULL; }
static void sk_unicode_interrupt_drop(SkInterrupt **owner) {
    SkInterrupt *interrupt=*owner; *owner=NULL; sk_interrupt_destroy(interrupt);
}
static bool sk_unicode_interrupt_take(SkInterrupt **target,SkInterrupt **source,SkUnicodeTextError *error) {
    (void)error; if(target==source) return true;
    sk_unicode_interrupt_drop(target); *target=*source; *source=NULL; return true;
}
