# Миграция Unicode Text: технический checkpoint

Дата: 2026-10-09. Статус: внутренний фундамент реализован, публичный API прежний.
Контракт: [проект Text/Symbol](../TEXT_UNICODE_CONTRACT_DRAFT_RU.md).

## Выполненный первый slice

- Внутренний Rust-модуль `src/unicode.rs`: checked Unicode scalar, UTF-8 validation,
  byte/scalar lengths, ASCII fast path, sparse checkpoints и нормализованные срезы.
- Подготовленные C helper-ы `src/codegen/unicode_runtime.c`: measure/encode/decode,
  caller-owned checkpoint storage, checked index и slice bounds.
- Signed/unsigned индексы проверяются до приведения; большие unsigned границы
  срезов не превращаются в отрицательные. Неверный индекс не возвращает NUL.
- ASCII и не-ASCII до 64 символов обходятся без выделения индексной таблицы.
  Нулевая checkpoint-точка не хранится; нет лишней конечной точки.
- NUL является обычными данными. Не используются strlen, malloc или free
  в C helper-ах; срок жизни данных и индексной памяти принадлежит caller.
- Ошибки представлены внутренними structs/enums, не строками; commit результатов
  выполняется после успеха. Это еще не каталог пользовательских SC diagnostics.

Rust-модуль private и пока не вызывается основной компиляцией. C source не
включен в emitted runtime. Этот slice не добавил keyword Symbol, новый public
литерал, новый type/ABI или поведение существующих программ Skadi.
`ValidatedText` является внутренним borrowed Rust view, не обещанием публичных
substring views. `sk_utf8_bind_validated` принимает только metadata того же
валидированного неизменяемого буфера; native caller отвечает за эту предпосылку.

## Проверки

Windows:

```sh
cargo test -p skadi-compiler --lib unicode::tests
cargo test -p skadi-compiler --test unicode_foundation
cargo clippy -p skadi-compiler --lib --test unicode_foundation -- -D warnings
```

Шесть Rust unit tests и один параметризованный native test прошли.
Native test выполняется с GCC при O0 и O2, с `-Wall -Wextra -Werror`.
Для обязательного native исполнения следует задать `SKADI_REQUIRE_NATIVE_TESTS=1`.

Проверены весь диапазон scalar value, суррогаты и значения вне Unicode,
каноническое encode/decode, invalid/truncated UTF-8 и byte offset ошибки,
границы ширин 1/2/3/4, empty/NUL, ASCII и mixed текст,
размеры 0/1/63/64/65/127/128/129/4096, checkpoint offsets и bounded reads.
Все C scalar/index/slice результаты сравниваются с независимым Rust oracle.
Отдельно проверены отсутствие commit при ошибке, нехватка caller index storage,
negative/huge signed/unsigned индексы и смешанные границы slice.

Linux/WSL: Rust unit checks и native C test прошли; C дополнительно проверен
с ASan/UBSan и leak detection. Аллокации внутри helper source запрещены
компиляционным тестовым guard. Rust try_reserve failure представлен в API,
но настоящий системный OOM Rust allocator этим проходом не инъецировался.

Санитайзеры C не означают, что Rust binary собран с sanitizer instrumentation.
Это проверки внутреннего фундамента, не полный frontend/CLI/Skadi e2e gate.
Полный тест языка и CLI suite в этом slice не запускались.

## Дальше

1. Подключить минимальный public Symbol, literal/type rules и полноценное C
   lowering скалярных операций; поддержанные формы не должны падать в C compiler.
2. Разделить правила Path/Text и спроектировать единый Text carrier для всех
   bindings/parameters/results/slots/fields. Сохранить текущие ownership/Memory guards.
3. Перенести Text runtime и I/O producers до публичного переключения
   len/index/slice/find/iteration. Не оставлять смешанные byte/scalar carriers.
4. Добавить split/join/replace и checked conversions; выполнить combined
   correctness/OOM/sanitizer/cost gates и обновить пользовательские docs/tooling.

Char List, u8 List, Memory и existing Buffer(T) boundary не изменены.
Обычные фиксированные массивы и бинарный File API этим checkpoint не добавлены.
