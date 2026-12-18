# Файлы, импорты и видимость в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>import</code><code>local</code>
  </div>
  <p class="skadi-hero__lead">Относительные импорты, локальные package-зависимости и управление видимостью символов.</p>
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
    <tr><td><code>import</code></td><td>относительный путь <code>"./math.skd"</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Alias</td><td><code>import "…" as name</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Прямой импорт</td><td>только public symbol из напрямую импортированного модуля</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Package-зависимости</td><td><code>[dependencies]</code> в <code>Skadi.toml</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>local</code></td><td>символ остаётся внутри файла</td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем импорты {#why}

Import graph загружает `skadi`, core parser получает уже объединённую программу.
Видимость через прямой импорт удерживает зависимости явными.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Только прямой импорт.</strong> Транзитивный import не становится неявным re-export — зависимости видны в коде.</li>
    <li><strong>Публично по умолчанию.</strong> Top-level <code>fn</code>/<code>struct</code>/<code>label</code>/<code>tag</code> экспортируются; <code>local</code> оставляет внутри файла.</li>
  </ul>
</div>

## Относительный import {#import}

```skadi
import "./math.skd"

new Int result = math.add(2, 3)
new math.Point origin = {x = 0.0, y = 0.0}
```

Имя qualifier берётся из имени файла без `.skd`. Локальный alias:

```skadi
import "./long_player_model.skd" as player

new player.State state = player.initial_state()
```

Alias виден только внутри файла. Один модуль, включённый по разным ветвям
diamond-графа, загружается один раз по каноническому пути.

## Правило прямого импорта {#direct}

Файл видит public symbol только из модуля, импортированного напрямую.
Транзитивный import не re-экспортируется — диагностика `SC-MOD-003`.

## Локальные package-зависимости {#packages}

```toml
[dependencies]
physics = "../physics"
ui = "vendor/ui"
```

```skadi
import "physics/src/vector.skd" as vectors

new vectors.Body body = vectors.make_body()
```

Первый компонент строки import — имя из `[dependencies]`. Путь с `.`/`..` внутри
package path запрещён; выход из корня зависимости — `SC-MOD-004`.

## Public и local {#public}

```skadi
local fn parse_line(Text line) returns Int {
    return len(line)
}
```

Top-level `fn`, `struct`, `label`, `tag` экспортируются по умолчанию; `local`
оставляет symbol внутри файла. Коллизии public symbols — `SC-MOD-002`; отсутствующий
файл и цикл imports — `SC-MOD-001`.

<details class="skadi-spoiler" markdown="1">
<summary>Текущие границы и C-библиотеки</summary>

Пока нет re-export, Git/registry dependencies, version constraints, lock-файла и
отдельной module declaration. Для переносимости используйте относительные пути
проекта.

Ограниченный C ABI доступен через bodyless `external fn` и `[native]` в
`Skadi.toml` — полный контракт на странице [C ABI и native C](c-abi.md).
</details>
