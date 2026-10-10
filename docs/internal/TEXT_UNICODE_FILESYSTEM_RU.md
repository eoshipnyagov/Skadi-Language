# Unicode migration: args и файловые пути

Дата: 2026-10-11. Контракт уточнен пользователем; реализация development-only.
Обычный CLI/default backend не переключены.

## Контракт

| Форма | Новый результат | Поведение |
| --- | --- | --- |
| args() on error | Text List | Аргументы без executable, в исходном порядке; не parser флагов |
| fs.list(directory) on error | Path List | Имена внутри directory, без . и ..; порядок не обещается |
| fs.join(directory, name) | Path | Только лексическое соединение, без filesystem access/normalization |
| fs.is_dir(path) | Bool | Directory predicate; missing/non-directory дают false |

Text/Path допустимы как OS-arguments, но ordinary Text variable не становится
Path binding автоматически. Invalid encoding аргумента args отказывает операцию
целиком. Fs.list не трактует OS-имя как Text: POSIX non-UTF-8 bytes остаются Path.
Directory I/O/close/allocation/profile errors не заменяют target частичным результатом.

Fs.join сохраняет простую модель без absolute-right reset: root + /file дает
root//file, trailing separator не дублируется; root + empty дает root/.
POSIX backslash — обычный filename byte, Windows slash/backslash — separators.
Embedded NUL на join/OS boundary отклоняется, не открывает имя-префикс.
Allocation failure join следует действующей Memory policy; invalid path/limit
дает diagnostic, не новый незаявленный on error синтаксис. Fs.is_dir не превращает
missing path в ошибку, но invalid path/allocation failure не маскируются как false.

Рабочий пример нового пути, пока не команды установленного CLI:

```skadi
new Path directory = "data"
new Path List names = fs.list(directory) on error { return 1 }
iterate names as name {
    new Path file = fs.join(directory, name)
    if not fs.is_dir(file) {
        new Text text = read(file) on error { return 1 }
        output(text)
    }
}
```

## Carriers и lifetime

Path List имеет самостоятельный массив компактных data/byte-length slots;
region хранится у контейнера, не дублируется в каждом элементе. Literal, copy,
assignment, push/index/index assignment/pop, iteration, value/view/edit params,
results и plain/nested struct fields используют те же scoped cleanup rules.
Поле Path List проверяется собственным layout gate, не legacy Text List lowering.

Copy строит свежий массив и независимые opaque payloads до commit. В отличие
от Text List, immutable payload sharing Path List этим этапом не добавлено:
value copy O(n + суммарные bytes), с отдельными allocations. Same-region take
переносит owner без копии; cross-region transfer копирует. Region drop не читает
data после clear/destroy. Indexed/iterator Path удерживает scoped reader до
конца использования и переживает замену/рост/освобождение source List.

Len/index/view iteration используют stored metadata, без strlen/allocations
на чтении. C-string strlen допустим на POSIX argv/directory boundary, не как
часть дальнейшего чтения Path/Text. OOM/invalid element очищает fresh results,
не откатывает region bump usage или уже выполненные внешние side effects.

## Платформы

POSIX использует opendir/readdir/closedir и исходные filename bytes. Windows —
GetFileAttributesW/FindFirstFileW/FindNextFileW/FindClose и checked UTF-16/UTF-8
boundary. Empty directory — успех, missing/not-directory — обработанная ошибка.
Все пути окончания enumeration закрывают native handle.

Args на POSIX берет argc/argv реального main, пропускает argv[0] и валидирует
каждый аргумент как UTF-8. Windows использует CommandLineToArgvW/GetCommandLineW,
не ANSI argv; empty/quoted/unicode arguments сохраняются, LocalFree выполняется
также при failure. Новая argc/argv entry применяется только программам с args;
ordinary user main() сохраняет прежнюю source signature.

Windows surrogate filenames, не представимые строгим UTF-8, пока не имеют
lossless carrier: listing отказывает без U+FFFD. Полная native-wide Path model
не объявляется завершенной; POSIX opaque names уже работают без Unicode reinterpretation.

## Проверки и дальнейшее включение

`tests/unicode_filesystem_sources.rs`: 14 tests Windows O0/O2 и 16 Linux
ASan/UBSan (два POSIX-only cases):

- Args order/empty/unicode/spaces/quotes/backslash, repeated independent snapshots.
- Invalid POSIX argv/Windows surrogate argument: no partial target commit.
- Directory names/types, dot filtering, actual join -> is_dir/read workflow.
- Empty/missing/not-directory/NUL path, allocator failure sweep каждой позиции.
- Int i8 argument/count limits и сохранность прежнего списка.
- Path List params/results/fields/copies/pop/iteration и cross-region clear.
- Index snapshot до sibling edit и no-allocation view reads.
- Pure join, OOM recovery, invalid NUL diagnostic, POSIX backslash/raw names.

Heap allocations/readers/active region/failure state проверяются после cleanup.
Clippy и прежние source suites green. Полный language/CLI gate еще не запускался.

Новые типы/правила разрешены только scoped Unicode semantic policy. Default
fs.list/fs.join пока сохраняют прежнюю Text surface; пользовательская справка
не объявляет новый API установленным. File methods перенесены следующим
[resource checkpoint](TEXT_UNICODE_FILE_RESOURCES_RU.md). До общего rollout остаются
остальные types/methods/payloads, scalar Text API, docs/tooling/target gates.
