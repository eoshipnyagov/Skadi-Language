# Unicode: отделение от byte-Text runtime

Checkpoint 2026-10-14. Default source lowering больше не добавляет byte-Text
owners/arguments, allocation/dup/equality helpers и legacy Text ABI к каждому
generated C. Shared Memory allocator, read guards, deferred free и region
metadata сохранены: это гарантия времени жизни, а не второй строковый тип.

## Архитектура

- Reference Rust C codegen по-прежнему получает исходный byte-Text runtime для
  своих явно отдельных tests. Fingerprint shared reference runtimes сохранён.
- Unicode codegen получает только shared Memory allocator и Unicode Text
  bindings/arguments/payload helpers. Наименования emit_text_runtime и
  emit_text_payload_runtime больше не обозначают временный ABI bridge.
- argv и filesystem inspection helpers подключаются только при необходимости.
  На native argv/directory-name границе один strlen допустим: OS не даёт длину
  C-строки. Text metadata/index/slice не используют его вместо сохранённой длины.
- CLI не использует старый backend как fallback, в том числе для ESP-IDF.

Runtime dependency/target scanning теперь учитывает **сам call** в
DangerAssignOnError/DangerCallOnError, а не только его arguments и handler.
Иначе assignment с fs.list мог оставаться невидимым для выбора runtime и
target restrictions. Regression cases проверяют rejection host fs.list/args/read
на ESP-IDF также в assignment-on-error форме.

## Evidence

`tests/unicode_source_lowering.rs` закрепляет отсутствие SkTextOwner,
SkTextArgument и legacy helper-ов в default source, наличие Unicode ABI и
отсутствие strlen в обычной Text-программе. Explicit reference API остаётся
различимым. Native execution сохраняет Unicode scalars и NUL.

Проверяются Text/function/placement cleanup, Memory.static/child, files и C ABI,
Task/Channel, record/nested lists, Canvas/Input и numeric surfaces. Целевые
ASan/UBSan проверяют source, File и Memory lifecycle. Отдельный real SDK gate
повторяет оба ESP-IDF allocation profiles после очистки runtime.

Общий compiler/CLI/release gate остаётся отдельным требованием: этот checkpoint
не объявляет всю restoration/integration завершённой.

Full Windows CLI pass с required native tests: 107 unit, 9 behavior audit,
20 smoke и 22 Unicode integration tests прошли. Fixtures args/read используют
обязательный on error; smoke source map проверяет непустые ranges по actual
generated-C markers. Strict HTML build и проверки docs links/highlighting прошли.
Полный compiler gate в WSL запущен отдельно, результат ещё не зафиксирован.
