// Protect one Skadi output call across all tasks, including separate stdio fragments.
static portMUX_TYPE sk_unicode_output_init_lock = portMUX_INITIALIZER_UNLOCKED;
static StaticSemaphore_t sk_unicode_output_mutex_storage;
static SemaphoreHandle_t sk_unicode_output_mutex;

static void sk_unicode_output_lock(void) {
    portENTER_CRITICAL(&sk_unicode_output_init_lock);
    if (!sk_unicode_output_mutex) {
        sk_unicode_output_mutex = xSemaphoreCreateMutexStatic(&sk_unicode_output_mutex_storage);
    }
    portEXIT_CRITICAL(&sk_unicode_output_init_lock);
    if (!sk_unicode_output_mutex || xSemaphoreTake(sk_unicode_output_mutex, portMAX_DELAY) != pdTRUE) {
        abort();
    }
}

static void sk_unicode_output_unlock(void) {
    if (xSemaphoreGive(sk_unicode_output_mutex) != pdTRUE) abort();
}
