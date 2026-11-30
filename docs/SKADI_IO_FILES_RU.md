# Ввод, вывод и файловая система

Пути, различия Text/Path и имена каталогов: [Path и пути ОС](paths.md).

Синтаксис `on error` и выбор действия при отказе разобраны в
[обработке ошибок](error-handling.md).

Текущий I/O слой намеренно небольшой и синхронный. Он не является stream API.

## Консоль и аргументы

```skadi
new Text List cli_args = args() on error { return 1 }
output("Skadi")

new Text name = input("Name: ") on error { return 1 }
output("Hello, ", name)
```

`output` принимает один или несколько аргументов обычных числовых типов
(`Int`, fixed-width integers, `Float/f32/f64`), `Bool`, `Char`, `Symbol`, `Text`
и `Path`, а также `Angle`, `Duration`, `ByteSize`, `Vec2/3/4`.
Значения печатаются подряд без скрытых пробелов и получают один
перевод строки после последнего аргумента. Нужные разделители задаются явно:

```skadi
output("count: ", count, ", ready: ", ready)
```

Такой вывод не создаёт промежуточный `Text`. Для получения текстового значения
по-прежнему используйте `concat` там, где он подходит. `args()` возвращает
`Text List`.

Output(VecN/Angle/Duration/ByteSize) использует компактное представление с
подходящими единицами. To_text(value) явно создаёт owning Text для Canvas.text
или файла. Time не форматируется как дата. Правила округления и поддержанные
типы: [Математика](math.md).

## Вывод списков

```skadi
new Int List values = [3, 1, 2]
output(values) // [3, 1, 2]
```

Поддержаны пустые и вложенные списки допустимых printable-типов. Печать не
создаёт промежуточный Text или неявную копию списка. Строки, символы и пути
экранируются внутри списков; точные правила и ограничения — в
[читаемом выводе List](lists.md#list-output).
`to_text(List)` пока не поддерживается; вывод и создание текстового значения —
разные операции.

## Файлы

Для короткой операции над целым файлом остаются простые builtins:

```skadi
new Path path = "notes.txt"
write(path, "hello") on error { return 1 }
new Text content = read(path) on error { return 1 }
output(content)
```

`read`, `write`, `input`, `args` и `fs.list` являются checked builtins и требуют
`on error`: отказ I/O или некорректный UTF-8 не возвращает пустой успешный Text.
UTF-8 проверяется у текстовых источников. Fs.list сохраняет имена как Path:
POSIX-имя с нетекстовыми байтами не требует неявного преобразования в Text.
`write` не возвращает значение: это checked statement с обязательным `on error`,
как `File.write`. Ошибки открытия, короткой записи и закрытия вызывают handler;
дескриптор закрывается до его выполнения. Частичная запись и очистка прежнего
содержимого не откатываются. Для намеренного игнорирования отказа допустим
`on error { pass }`. Старую проверку числового статуса нужно заменить handler.

Если нужен явный ресурс, раннее закрытие или несколько операций над одним
дескриптором, используйте built-in `File`:

```skadi
fn copy_preview(Path path) returns Int {
    new File file = fs.open(path, FileMode.Read) on error {
        output("open failed")
        return -1
    }
    new Text content = file.read_all() on error {
        output("read failed")
        return -2
    }
    file.close() on error {
        output("close failed")
        return -3
    }
    output(content)
    return 0
}
```

Режимы: `FileMode.Read`, `FileMode.Write`, `FileMode.Append` и
`FileMode.ReadWrite`. `fs.open`, `File.read_all`, `File.write` и `File.close`
являются fallible operations и требуют `on error`.

- `Read` открывает существующий файл только для чтения;
- `Write` создает файл или очищает существующий;
- `Append` создает файл при необходимости и пишет в конец;
- `ReadWrite` открывает существующий файл для чтения и записи без очистки.

`read_all` читает файл целиком от начала и оставляет курсор в конце файла.

Повторный `read_all()` заново читает и проверяет файл, а не возвращает кеш.
Если данные нужны несколько раз, сохраните полученный Text. Чтение требует
O(b) работы и памяти по объёму файла: кроме конечного Text используется растущий
рабочий буфер. Это не потоковый или zero-copy API.

`write` и `File.write` передают байты существующего Text без промежуточной копии
и повторной проверки UTF-8. `File.write` сбрасывает буфер C I/O перед успешным
возвратом, но это не гарантия записи на физический носитель. Ошибка не откатывает
уже записанные байты. В `Memory` временные аллокации чтения занимают бюджет
региона до `reset()` или завершения его lifetime.

`File` имеет одного владельца. Его можно передать через `view`, `edit` или
`move`, но `read_all` и `write` меняют состояние курсора и поэтому доступны
только owner или `edit File`. Закрыть ресурс может только owner. Если явный
`close` не вызван, открытый дескриптор автоматически закрывается при выходе из
scope; явный `close` нужен для раннего освобождения и проверки ошибки закрытия.

## Пути и каталоги

```skadi
new Path root = "."
new Path List names = fs.list(root) on error { return 1 }

iterate names as name {
    new Path full = fs.join(root, name)
    if fs.is_dir(full) {
        output("dir: ", name)
    } else {
        output("file: ", name)
    }
}
```

| Builtin | Возвращает |
|---|---|
| `args()` | `Text List` |
| `input(prompt)` | `Text` |
| `output(value, ...)` | `Int`; минимум один printable-аргумент |
| `read(path)` | `Text` |
| `write(path, text)` | без результата; требует `on error` |
| `fs.open(path, FileMode)` | `File`; только typed fallible declaration |
| `file.read_all()` | `Text`; требует `on error` |
| `file.write(text)` | без результата; требует `on error` |
| `file.close()` | без результата; требует `on error` |
| `fs.list(path)` | `Path List`; требует `on error`, имена относительно каталога |
| `fs.join(left, right)` | `Path` |
| `fs.is_dir(path)` | `Bool` |

Streams, async I/O, seek и typed file error values пока не реализованы. Текущий
`File` является небольшим синхронным resource API, а не stream abstraction.

`fs.working_directory()` и `fs.executable_directory()` возвращают `Path` и
требуют `on error`. Первая — текущая рабочая директория процесса, вторая —
каталог исполняемого файла. Они только читают: относительные пути по-прежнему
разрешаются от рабочей директории, а builtin не меняет её. Приложение само
решает, где искать ресурсы, и не должно полагаться на скрытый поиск:

```skadi
fn asset_dir() returns Path {
    new Path exe = ""
    exe = fs.executable_directory() on error { return "assets" }
    new Path beside = fs.join(exe, "assets")
    if fs.is_dir(beside) {
        return beside
    }
    new Path cwd = ""
    cwd = fs.working_directory() on error { return "assets" }
    return fs.join(cwd, "assets")
}
```

`input` различает EOF до данных (handler) и пустую строку с переводом строки
(успешный пустой Text). `read` пустого файла также успешен. При failed read/input
в форме присваивания прежнее значение destination сохраняется.
`fs.is_dir` возвращает false для отсутствующего пути, обычного файла и отказа
OS metadata query. Это простой predicate, не проверка доступности или прав.
