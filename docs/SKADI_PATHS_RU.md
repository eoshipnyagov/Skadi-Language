# Path в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Path</code>
  </div>
  <p class="skadi-hero__lead">Путь файловой системы. В отличие от <code>Text</code>, хранит байтовое представление пути и не получает символьные операции Text.</p>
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
    <tr><td>Литерал</td><td><code>"reports"</code> в контексте Path</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>fs.join</code></td><td>соединить компоненты пути</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>fs.list</code></td><td>имена внутри каталога (<code>Path List</code>, on error)</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Text vs Path</td><td>символьные операции Text не работают над Path</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>NUL</td><td>в пути ОС недопустим</td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем Path {#why-path}

Путь ОС может содержать байты, которые не являются корректным UTF-8. Отдельный тип
`Path` сохраняет байтовое представление и не допускает неявного превращения Text
в путь — символьные операции к нему неприменимы.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Байты ОС, не текст.</strong> Имя с не-UTF-8 байтами на POSIX не обязано преобразовываться в Text.</li>
    <li><strong>Без неявных конверсий.</strong> Обычная переменная Text не становится Path при присваивании.</li>
  </ul>
</div>

## Создать и соединить путь {#join}

```skadi
new Path directory = "reports"
new Path report = fs.join(directory, "daily.txt")
output(report)
```

`fs.join` возвращает Path и только соединяет компоненты: не создаёт каталог, не
проверяет существование, не нормализует `..` и не защищает от выхода за корень.
Разделители интерпретируются с учётом платформы.

## Имена из каталога {#list}

```skadi
new Path directory = "."
new Path List names = fs.list(directory) on error { return 1 }
iterate names as name {
    new Path full = fs.join(directory, name)
    output(full)
}
```

`fs.list` возвращает имена внутри каталога как `Path List`, а не полные пути и не
`Text List`; порядок не обещается. Ошибка чтения каталога — через `on error`.
`args()` возвращает `Text List` аргументов командной строки — это не универсальный
список байтовых путей.

## Path, Text и NUL {#vs-text}

| Ситуация | Правило |
|---|---|
| Обработать Unicode-текст | Используйте Text и Symbol |
| Сохранить имя из файловой системы | Используйте Path |
| Имя с не-UTF-8 байтами на POSIX | Не обязано преобразовываться в Text |
| NUL внутри Text | Допустимое текстовое содержимое |
| NUL в пути ОС | Недопустим |

`slice`, `find`, `split` и другие символьные Text-операции не работают над Path.
Литерал Path со встроенным NUL отклоняется ещё при генерации кода; NUL в
вычисленном Text, переданном checked I/O-операции, обрабатывается через `on error`.

Работа с файлами: [I/O](io-files.md). Выбор нового/старого значения при отказе:
[обработка ошибок](error-handling.md).
