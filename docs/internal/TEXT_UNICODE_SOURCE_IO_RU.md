# Unicode Text: источники и граница Path

Первый checkpoint: 2026-10-11. Обновление 2026-10-14: этот контракт включён
в default Unicode backend установленного CLI; write стал checked statement.

## Реализовано

`transpile_unicode_carrier_slice` принимает `read(path)` и `input(prompt)` с
`on error` в declaration/assignment/call формах. Read возвращает весь файл как
проверенный UTF-8 Text, включая NUL. Input возвращает одну строку без LF/CRLF:
пустая строка успешна, EOF без данных является ошибкой, последняя строка без LF
принимается. Одинокий CR и U+001A остаются данными. Ограничение 4096 байт не
переносится; scratch растет геометрически в destination allocator/profile.

`write(path, text) on error { ... }` не возвращает значения. Open/write/close
failure передаётся в scoped recovery; статус 0/1 больше не является source API.
Он пишет известную длину в binary-mode файл, а не strlen и не префикс до NUL.
Failure может уже изменить внешний файл: транзакция всего I/O не обещается.

Пример текущего source API:

```skadi
new Path file = "данные.txt"
new Text value = read(file) on error { return 1 }
output(len(value), "|", value)
write("copy.txt", value) on error { return 1 }
```

Len считает Unicode scalars; byte_len считает UTF-8 bytes. Файловые значения
используют тот же Text-контракт, что локальные литералы и параметры.

## Проверка и recovery

Неверный UTF-8, missing/read/close error, EOF input и превышение profile limit
не возвращают пустой Text. Old assignment target сохраняется. Read коммитит
результат после успешных чтения, validation и fclose; затем действуют обычные
правила переноса в allocator назначения. Частичные scratch/owned results
очищаются при failure. Validation вызывается на внешней boundary; последующие
len/copy/передачи пользуются сохраненными metadata.

Allocator failure идет как внутренний MEMORY failure, остальные source errors —
как SOURCE; placement не маскирует неверную кодировку под OOM. Обработчик вызывается
через прежний scoped recovery machinery. `SC-RT-354` резервируется для uncaught
source failure development пути; код не переиспользует Symbol diagnostics
`SC-RT-352/353` и не добавляет пользовательского getter для internal error kind.

Input/file stream consumption и bump offset не откатываются. При invalid input
UTF-8 строка уже прочитана до newline: следующую строку можно читать отдельно.
При раннем OOM/length-limit input может остановиться посреди строки; автоматическое
drain/resynchronization не обещается. Read/input сами не закрывают stdin/stdout.

## Отдельный Path

Path lowering больше не использует SkUnicodeTextBinding. Его opaque bytes carrier
хранит data/byte length/region/borrowed flag, без scalar counts и UTF-8 indexes.
Подключены literal, binding/copy/rebinding, value/view/edit parameters, results,
plain struct fields, byte comparison/len и raw output. Это не добавление
Unicode-normalization или filesystem identity сравнения.

Неявные Text-variable/Path conversions запрещены в development semantic policy.
Contextual literal для Path допустим, включая byte escapes POSIX; embedded NUL
в Path literal отклоняется codegen. Text используется как явный argument OS API
read/write, но не становится Path binding автоматически. Там known length
проверяется на NUL до открытия: файл по префиксу строки не читается и не truncate.

POSIX fopen получает исходные path bytes: non-UTF-8 имя не превращается в Text.
Windows filename boundary принимает UTF-8 bytes, переводит их в UTF-16 и использует
`_wfopen`; invalid UTF-8 отклоняется. Widening scratch учитывается текущим allocator.
Lossless Windows paths с unpaired UTF-16 surrogates этим не реализованы.
Path List/fs.join перенесены последующим [filesystem checkpoint](TEXT_UNICODE_FILESYSTEM_RU.md);
checked Path conversions остаются отдельным scope.

На Windows input временно переводит stdin в binary mode, чтобы не терять Ctrl-Z,
и включает UTF-8 input codepage для настоящей консоли; прежние настройки
восстанавливаются при выходе. Redirected stdin проверен native tests; ручной
acceptance настоящей интерактивной Windows-консоли еще нужен.

## Почему основной workflow не изменился

Shared semantic analysis имеет закрытую scoped migration policy. Обычный
`semantic_analyze` всегда выбирает legacy policy; development entry выбирает
Unicode sources policy. Rust thread-local guard восстанавливает прежний режим
после success/error/panic, не протекает между параллельными анализами. Это временное
разделение до общего включения, не новая пользовательская настройка языка.

Новая policy классифицирует read/input/args/fs.list как fallible и валидирует
их аргументы без разрешения unhandled nested calls. В данном source slice
на исходном I/O checkpoint понижены только read/input. Последующий filesystem
checkpoint переносит args/fs.list, уточняя результат fs.list до Path List.
File resources/methods, остальные producers, task/channel payloads
и default CLI не переключены. Public docs остаются на текущем byte contract.

## Проверки

`tests/unicode_source_io.rs`: 13 tests Windows O0/O2, 14 Linux O0/O2 ASan/UBSan
(один case только POSIX). Fixtures создаются в собственных временных директориях.

- Unicode filename и exact file bytes с NUL после read/write/copy.
- Long input 10004 bytes, Unicode sequence на границе file chunk.
- Invalid UTF-8 forms, empty file/line, EOF, CRLF/lone CR/Ctrl-Z.
- Exact 127-byte CRLF line и overflow при Int profile i8.
- NUL path rejection до открытия/truncate; POSIX opaque filename.
- Path lifetime/value/view/edit/fields и отсутствие implicit Text bridge.
- OOM sweep каждой source allocation с old target и нулевыми leaks/frames.
- Единственная validation boundary и 100 len reads без повторного сканирования.
- Изоляция semantic policy между success/error и четырьмя потоками анализа.
- Read в placement сохраняет region/provenance checks, включая запрет clear.

Прежние 52 source/container/control/recovery checks тоже green под ASan/UBSan.
Clippy без warnings. Full language/CLI suite на этом checkpoint не запускался.

Следующие checkpoints args/fs.list и [File methods](TEXT_UNICODE_FILE_RESOURCES_RU.md)
завершены; далее оставшиеся Path boundaries и единый scalar API rollout.
Нельзя объявлять весь переезд готовым по наличию
этого отдельного development пути.
