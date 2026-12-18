# Передача значений между задачами в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Task</code><code>Channel</code>
  </div>
  <p class="skadi-hero__lead">Передача по умолчанию — копия значения, не общая изменяемая память.</p>
</div>

<div class="skadi-meta">
  <span class="skadi-meta__status">Experimental · v1.3</span>
  <span class="skadi-meta__field"><b>Появилось</b> v1.3</span>
  <span class="skadi-meta__field"><b>Обновлено</b> <!--@updated--></span>
  <span class="skadi-meta__field"><b>Коммит</b> <!--@commit--></span>
</div>

## Сводка {#summary}

<table class="skadi-summary">
  <thead>
    <tr><th>Возможность</th><th>Кратко</th><th>Статус</th></tr>
  </thead>
  <tbody>
    <tr><td>Передача</td><td>копия значения, независимый backing</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>List</td><td>самостоятельный heap backing</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Структуры</td><td>рекурсивная value-copy безопасных полей</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Запрещено</td><td><code>Memory</code>/<code>File</code>/<code>Canvas</code>/<code>Task</code>/вложенный <code>Channel</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем value-copy {#why}

Worker получает собственный backing: изменения caller не затрагивают worker и
наоборот. Shared mutable aliases не появляются.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Независимые снимки.</strong> Результат <code>wait</code> — owned значение, не указатель на stack завершённого потока.</li>
    <li><strong>Ресурсы не переносятся.</strong> Memory/File/Canvas/Task и вложенный Channel в сообщении запрещены.</li>
  </ul>
</div>

## Передача по значению {#copy}

```skadi
fn adjust(Int List values) returns Int List {
    values[0] = 9
    return values
}
new Int List source = [1, 2]
Task(Int List) work = run adjust(source)
source[0] = 7
new Int List result = wait work
output(source[0], "|", result[0]) // 7|9
```

## Поддержанные типы {#types}

| Payload | Task и Channel |
|---|---|
| Int, fixed integers, Bool, Float/f32/f64 | поддержаны |
| Text, Path, Symbol, FileMode | поддержаны |
| Time/Duration/ByteSize/Angle | поддержаны |
| Vec2/3/4, Color, Rect | поддержаны |
| Поддержанные List | самостоятельный heap backing |
| Обычные structs (безопасные поля) | рекурсивная value-copy |
| Memory/File/Canvas/Window/Task, вложенный Channel | запрещены |

## Каналы {#channels}

```skadi
Channel(Int List) queue = channel(1)
new Int List source = [1, 2]
queue.send(source) on error { return 1 }
source[0] = 7
new Int List result = []
result = queue.receive() on error { return 2 }
output(result[0]) // 1
queue.close()
```

Успешный `send` публикует самостоятельный snapshot. При receive-OOM сообщение уже
изъято из очереди и освобождено; повторное receive его не повторяет.

<details class="skadi-spoiler" markdown="1">
<summary>Стоимость</summary>

Числовой List копирует элементы за O(n); heap Text List копирует таблицу слотов,
но может удерживать неизменяемые Text-блоки атомарными ссылками — это безопасное
переиспользование, не GC. Скалярные Channel send/receive не выделяют память на
сообщение. Пример: `skadi quick-run examples/unicode-concurrency-payloads/main.skd`.
</details>
