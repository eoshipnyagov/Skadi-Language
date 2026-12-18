# Основы языка в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>new</code><code>constant</code>
  </div>
  <p class="skadi-hero__lead">Исходный файл, переменные, типы, выражения и область видимости — общие правила языка.</p>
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
    <tr><td>Скрипт / <code>main</code></td><td>верхнеуровневый код по порядку, либо один <code>main</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Переменная</td><td><code>new Type name = value</code>; тип скаляра можно вывести</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Константа</td><td><code>constant</code> запрещает присваивание и изменение</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Операторы</td><td><code>div</code>, <code>mod</code>, <code>^</code>, <code>and</code>/<code>or</code>/<code>xor</code>/<code>not</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Область видимости</td><td>блоки <code>{ … }</code>; shadowing запрещён</td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем эти правила {#why}

Единые правила объявления, приоритета операторов и области видимости делают код
предсказуемым. Два режима (скрипт и `main`) взаимоисключающие и не смешиваются.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Перевод строки завершает оператор.</strong> Обязательные <code>;</code> не нужны.</li>
    <li><strong>Shadowing запрещён.</strong> Нельзя объявить во вложенном блоке имя уже видимой внешней переменной.</li>
  </ul>
</div>

## Исходный файл и выполнение {#file}

Skadi использует расширение `.skd`. Без `main` верхнеуровневые операторы
выполняются по порядку (режим скрипта). С `main` программа запускает её один раз;
верхнеуровневых переменных и исполняемых операторов быть не должно. Режимы нельзя
смешивать. Entrypoint `main` вручную не вызывается. Ведущий UTF-8 BOM в начале
файла допустим — лексер его пропускает.

## Переменные и константы {#variables}

```skadi
new Int count = 10
new Text name = "Ada"
new ready = true
count = count + 1
constant Int limit = 100
```

`new Type name = value` создаёт переменную, `name = value` меняет существующую.
Для скалярных значений тип можно вывести; для списков, структур, векторов, задач
и каналов указывайте тип явно. `constant` запрещает присваивание и изменение данных
через это имя.

## Основные типы и литералы {#types}

| Тип | Пример | Назначение |
|---|---|---|
| `Int` | `42` | обычные целые |
| `Float` | `0.75` | вещественные |
| `Bool` | `true`, `false` | условия |
| `Char` | `'x'`, `'\n'` | ASCII-символ |
| `Symbol` | `"🙂"` в контексте Symbol | один Unicode scalar |
| `Text` | `"hello"` | текст |
| `Path` | `"notes.txt"` | путь к файлу |

`Bool`/`Char` — предпочтительные записи; `bool`/`char` поддерживаются как aliases.

## Выражения и операторы {#operators}

```skadi
new Int total = (2 + 3) * 4
new Int quotient = 17 div 2
new Float squared = 3.0 ^ 2.0
new Bool valid = total > 0 and total < 100
```

Приоритет от высокого к низкому:

| Группа | Формы |
|---|---|
| Группировка и доступ | `(expr)`, вызов, поле, индекс |
| Унарные | `-`, `not`, `!` |
| Степень | `^` |
| Умножение/деление | `*`, `/`, `div`, `mod` |
| Сложение/вычитание | `+`, `-` |
| Сравнение | `==`, `!=`, `<`, `>`, `<=`, `>=` |
| Логическое И | `and`, `&&` |
| ИЛИ / XOR | `or`, `xor`, `\|\|` |

Степень группируется справа: `2 ^ 3 ^ 2` = `2 ^ (3 ^ 2)`. `div`/`mod` — деление и
остаток; оператора `%` нет.

## Короткое замыкание {#short-circuit}

У `and` правая часть не вычисляется, если левая уже false; у `or` — если левая
уже true. `xor` не является такой защитой.

## Блоки и области видимости {#blocks}

```skadi
new Int total = 0
if true {
    new Int step = 2
    total = total + step
}
output(total) // 2
```

Переменная внутри блока доступна только в нём. Shadowing запрещён. Видимость имён
между файлами: [модули](modules.md).
