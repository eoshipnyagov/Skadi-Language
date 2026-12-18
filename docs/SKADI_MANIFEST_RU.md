# Skadi.toml — манифест проекта

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Skadi.toml</code>
  </div>
  <p class="skadi-hero__lead">Файл настроек проекта: <code>[package]</code>, <code>[build]</code>, <code>[numeric]</code>, <code>[dependencies]</code>, <code>[native]</code>, <code>[embedded]</code>.</p>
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
    <tr><th>Секция</th><th>Назначение</th><th>Статус</th></tr>
  </thead>
  <tbody>
    <tr><td><code>[package]</code></td><td>имя, версия, редакция</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>[build]</code></td><td>файл входа</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>[numeric]</code></td><td>ширина <code>Int</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>[dependencies]</code></td><td>локальные package-пути</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>[native]</code></td><td>C sources, библиотеки, оптимизация</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>[embedded]</code></td><td>target <code>esp32-idf</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем манифест {#why}

`Skadi.toml` — единственный файл настроек проекта. Проектные команды (`check`,
`build`, `run`, `format`) читают его из текущей папки; один файл без манифеста
запускается через `quick-run`.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Пути относительны.</strong> Зависимости и native-файлы задаются относительно директории <code>Skadi.toml</code>.</li>
    <li><strong>Незаданное = значение по умолчанию.</strong> Секции и поля необязательны.</li>
  </ul>
</div>

## Структура проекта {#layout}

```text
project/
  Skadi.toml
  src/
    main.skd
  build/
```

`Skadi.toml` — настройки; `src/main.skd` — файл входа по умолчанию; `build/` —
результаты сборки.

## [package] {#package}

```toml
[package]
name = "project"
version = "0.1.0"
edition = "v1"
```

| Поле | Значение |
|---|---|
| `name` | имя проекта |
| `version` | версия проекта |
| `edition` | редакция языка; сейчас `"v1"` |

## [build] {#build}

```toml
[build]
entry = "src/main.skd"
```

`entry` — путь к файлу входа относительно корня проекта. По умолчанию
`src/main.skd`.

## [numeric] {#numeric}

```toml
[numeric]
int = "target"   # target | i8 | i16 | i32 | i64
```

`int` задаёт ширину обычного `Int`. `"target"` — ширина профиля цели (desktop —
`i32`). Fixed-width типы (`i8..i64`, `u8..u64`) не зависят от этой настройки.

## [dependencies] {#dependencies}

```toml
[dependencies]
physics = "../physics"
ui = "vendor/ui"
```

Значение — локальный путь к директории с собственным `Skadi.toml`, относительно
текущего манифеста. Импорт: `import "physics/src/vector.skd"`. Git/registry-зависимости
и lock-файл пока отсутствуют.

## [native] {#native}

```toml
[native]
sources = ["native/helper.c"]
libraries = []
library_paths = []
optimization = 2
```

| Поле | Значение |
|---|---|
| `sources` | относительные `.c`-файлы |
| `libraries` | имена библиотек для линковки |
| `library_paths` | относительные каталоги поиска |
| `optimization` | `2` → `-O2` (GCC/Clang) или `/O2` (MSVC); `0`/отсутствие — по умолчанию |

Подробнее: [C ABI и native C](c-abi.md).

## [embedded] {#embedded}

```toml
[embedded]
chip = "esp32"
allocation = "static"   # static | dynamic
task_stack_bytes = 4096
task_priority = 2
task_core = "any"       # any | 0 | 1
```

| Поле | Значение |
|---|---|
| `chip` | целевая микросхема |
| `allocation` | `"static"` — статическое размещение Task/Channel; `"dynamic"` — прежнее поведение |
| `task_stack_bytes` | размер стека Task |
| `task_priority` | приоритет Task |
| `task_core` | `"any"`, `"0"` или `"1"` |

`allocation = "static"` требует положительный compile-time literal у каждого
`channel(N)`. Подробнее: [Embedded](embedded.md).

<details class="skadi-spoiler" markdown="1">
<summary>Границы</summary>

Нет Git/registry-зависимостей, lock-файла, отдельной module declaration и
произвольных compiler flags. Для переносимости используйте относительные пути
проекта, а не абсолютные пути машины.
</details>
