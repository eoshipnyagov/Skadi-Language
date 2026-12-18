# Ввод, вывод и файлы в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>read</code><code>write</code><code>File</code>
  </div>
  <p class="skadi-hero__lead">Небольшой синхронный I/O: консоль, аргументы, файлы и каталоги. Не stream API.</p>
</div>

<div class="skadi-meta">
  <span class="skadi-meta__status">Stable</span>
  <span class="skadi-meta__field"><b>Появилось</b> v1</span>
  <span class="skadi-meta__field"><b>Обновлено</b> <!--@updated--></span>
  <span class="skadi-meta__field"><b>Коммит</b> <!--@commit--></span>
</div>

## Сводка {#summary}

<table class="skadi-summary">
  <thead>
    <tr><th>Возможность</th><th>Кратко</th><th>Статус</th></tr>
  </thead>
  <tbody>
    <tr><td>Консоль</td><td><code>output</code>, <code>input</code>, <code>args()</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Файлы</td><td><code>read</code>, <code>write</code> — checked builtins</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>File</code></td><td>owning ресурс: <code>fs.open</code>, <code>read_all</code>, <code>write</code>, <code>close</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Каталоги</td><td><code>fs.list</code>, <code>fs.join</code>, <code>fs.is_dir</code></td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем I/O {#why}

I/O-операции — checked: отказ или некорректный UTF-8 не возвращают пустой успешный
результат, а требуют `on error`.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Проверяемый UTF-8.</strong> Текстовые источники проверяются; имена путей сохраняются как Path.</li>
    <li><strong><code>write</code> — checked statement.</strong> Не возвращает числовой статус; отказ — через <code>on error</code>.</li>
  </ul>
</div>

## Консоль и аргументы {#console}

```skadi
new Text List cli_args = args() on error { return 1 }
output("Skadi")

new Text name = input("Name: ") on error { return 1 }
output("Hello, ", name)
```

`output` принимает несколько printable-аргументов и печатает их подряд без скрытых
пробелов, с одним переводом строки в конце. `args()` возвращает `Text List`.
`input` различает EOF (handler) и пустую строку с переводом строки (успех).

## Файлы {#files}

```skadi
new Path path = "notes.txt"
write(path, "hello") on error { return 1 }
new Text content = read(path) on error { return 1 }
output(content)
```

| Builtin | Возвращает |
|---|---|
| `read(path)` | `Text` |
| `write(path, text)` | без результата; `on error` |
| `fs.open(path, FileMode)` | `File` |
| `file.read_all()` | `Text`; `on error` |
| `file.write(text)` | без результата; `on error` |
| `file.close()` | без результата; `on error` |

Режимы: `FileMode.Read` / `Write` / `Append` / `ReadWrite`. `read_all` читает файл
целиком от начала; повторный вызов читает заново, а не возвращает кеш.

## File — owning ресурс {#file}

```skadi
fn copy_preview(Path path) returns Int {
    new File file = fs.open(path, FileMode.Read) on error { return -1 }
    new Text content = file.read_all() on error { return -2 }
    file.close() on error { return -3 }
    output(content)
    return 0
}
```

`File` имеет одного владельца. `read_all`/`write` меняют курсор, поэтому доступны
только owner или `edit File`; закрыть ресурс может только owner. Незакрытый
дескриптор закрывается автоматически при выходе из scope.

## Пути и каталоги {#paths}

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

`fs.list` возвращает `Path List` имён (не полные пути), порядок не обещается.
`fs.working_directory()` / `fs.executable_directory()` возвращают `Path` с `on error`
и не меняют рабочую директорию.

<details class="skadi-spoiler" markdown="1">
<summary>Текущие границы</summary>

Streams, async I/O, seek и typed file error values пока не реализованы: `File` —
небольшой синхронный resource API. Частичная запись и очистка прежнего содержимого
не откатываются; для намеренного игнорирования отказа — `on error { pass }`.
</details>
