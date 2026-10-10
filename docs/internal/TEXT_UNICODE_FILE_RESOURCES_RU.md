# Unicode Text: файловые ресурсы

Дата: 2026-10-11. Внутренний checkpoint миграции, не новый публичный релиз.
Точка проверки — `transpile_unicode_carrier_slice`; обычный CLI/default backend
по-прежнему использует прежний Text. Общий scalar API еще не включен.

## Поддержанная поверхность

| Форма | Результат и правила |
| --- | --- |
| `new File file = fs.open(path, mode) on error { ... }` | Owning File, terminating handler, путь Text или Path |
| `FileMode.Read` | `rb`: чтение существующего файла |
| `FileMode.Write` | `wb`: создание или обнуление файла |
| `FileMode.Append` | `ab`: создание или запись в конец |
| `FileMode.ReadWrite` | `r+b`: чтение/запись существующего файла, без создания |
| `file.read_all() on error { ... }` | Checked UTF-8 Text, каждый раз от начала файла; курсор остается в конце |
| `file.write(text) on error { ... }` | Запись известных bytes, включая NUL, затем fflush; payload только Text |
| `file.close() on error { ... }` | Раннее закрытие владельцем; handle отсоединяется до fclose |
| `edit File` / `edit file` | Scoped borrow для операций с курсором, без передачи владения |
| `view File` / `view file` | Read-only borrow; read_all/write/close запрещены |
| `move File` / `move file` / `return move file` | Передача единственного владельца, без копирования FILE |

Переиспользуются существующие parser/ownership правила. File нельзя копировать,
переназначать, хранить в List/plain struct, использовать после move/close или
игнорировать возвращенный owning result. Borrowed File нельзя закрыть или
передать через move. Новый слой не расширяет эти ограничения.

```skadi
fn relay(move File file) returns File { return move file }
fn contents(edit File file) returns Text {
    new Text text = file.read_all() on error { return "read failed" }
    return text
}
new File file = fs.open("data.txt", FileMode.Read) on error { return 1 }
new File owner = relay(move file)
output(contents(edit owner))
owner.close() on error { return 2 }
```

## Lifetime и ошибки

`SkUnicodeFile` содержит FILE pointer и nominal mode, без Text allocator.
Scope cleanup закрывает оставшийся handle на normal exit, return, error unwind,
break и continue. Move обнуляет прежний handle; callee принимает ownership только
после успешного вычисления всех аргументов. Если поздний аргумент не вычислился,
caller освобождает ранее захваченный File. Out result передается после успеха.

Автоматическая cleanup — best effort без нового on error. Если программе важно
узнать результат закрытия, используется явный close с handler. Ошибка close
не возвращает ownership: handle уже отсоединен, повторного fclose при cleanup нет.

Read сначала позиционирует файл в начало и использует streaming native helper.
Invalid UTF-8, allocation/I/O/profile failure не коммитит Text назначения.
Ошибка не откатывает курсор, уже записанные bytes или bump usage региона.
Переход read/write в ReadWrite следует существующему cursor contract; эта
поверхность не является произвольным stream API или transactional файловой системой.

Файл живет независимо от региона результата. Text, прочитанный внутри placement,
использует текущий allocator; копия в наружный binding сохраняет его allocator
и остается валидной после clear исходного региона. Ownership/provenance checks
не отключены ради нового runtime.

Path на POSIX сохраняет opaque filename bytes; Windows использует checked
UTF-8/UTF-16 boundary и wide fopen. Embedded NUL отвергается до открытия/truncate.
Lossless Windows surrogate paths пока не реализованы; замены на U+FFFD нет.

## Стоимость и проверка

Read_all — O(n) по bytes: геометрически растущий scratch, одна UTF-8 validation
перед созданием owned payload и перенос результата. Scratch и payload некоторое
время существуют одновременно; это не zero-copy чтение. Повторный read_all
намеренно перечитывает весь файл по публичному контракту.
Write — O(n), без strlen и дополнительной Text копии; scoped guard сохраняет
payload до конца операции. Len использует сохраненные metadata и не сканирует
данные. В development slice len пока измеряет bytes, не scalars.

`tests/unicode_file_resources.rs`: 13 tests Windows GCC O0/O2 и 14 Linux GCC
O0/O2 с ASan/UBSan и leak detection. Покрытие:

- Все четыре режима, Unicode filename, NUL payload, повторное чтение и ReadWrite cursor.
- Empty/invalid UTF-8, missing/NUL paths, неверный режим, Int i8 length limit.
- Move declaration/parameter/result, edit borrow и ранние выходы из scope/loop.
- Late argument OOM до вызова, callee error, каждая source allocation failure.
- Частичный stream failure и injected close failure с освобождением handle.
- Regional Text copy после clear и единственная validation на 100 metadata reads.
- POSIX-only open по не-UTF-8 имени; semantic lifecycle/ignored result/copy запреты.

Проверяются heap allocations, native opened/closed streams, reader/temp frames,
active region и failure state. Это targeted correctness/structural cost checks,
не whole-program timing benchmark. Остальные source suites и 183 существующих
parser/semantic/codegen/Symbol/File checks прошли; Clippy без warnings.
Полный language/CLI suite на этом checkpoint не запускался.

Методы обычных структур перенесены следующим
[checkpoint](TEXT_UNICODE_RECORD_METHODS_RU.md).
Далее: оставшиеся типы List и builtin методы, Task/Channel source payloads, другие
fallible boundaries, единый scalar API и общий docs/tooling/target gate.
