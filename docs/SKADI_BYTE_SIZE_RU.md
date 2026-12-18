# Размеры памяти в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>ByteSize</code>
  </div>
  <p class="skadi-hero__lead">Nominal-тип количества байтов с бинарными множителями. Не алиас <code>Int</code>.</p>
</div>

<div class="skadi-meta">
  <span class="skadi-meta__status">Experimental · v1.2</span>
  <span class="skadi-meta__field"><b>Появилось</b> v1.2</span>
  <span class="skadi-meta__field"><b>Обновлено</b> <!--@updated--></span>
  <span class="skadi-meta__field"><b>Коммит</b> <!--@commit--></span>
</div>

## Сводка {#summary}

<table class="skadi-summary">
  <thead>
    <tr><th>Возможность</th><th>Кратко</th><th>Статус</th></tr>
  </thead>
  <tbody>
    <tr><td>Литералы</td><td><code>64b</code>, <code>4kb</code>, <code>8mb</code>, <code>1gb</code>, <code>1tb</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Арифметика</td><td><code>ByteSize ± ByteSize</code>, <code>* / integer</code>, <code>ByteSize / ByteSize → Float</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>memory(ByteSize)</code></td><td>вычисляемая ёмкость с on error</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Передача</td><td>value-safe в struct/List/Task/Channel</td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем ByteSize {#why}

Отдельный nominal-тип делает «количество байтов» видимым в коде: литералы читаются
в бинарных единицах, а `memory(...)` принимает именно `ByteSize`, а не `Int`.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Бинарные множители.</strong> <code>kb</code> = 1024 байта, <code>mb</code> = 1024² и т. д. — без неоднозначности decimal <code>kB</code>.</li>
    <li><strong>Точный <code>as_bytes</code>.</strong> Читаемое представление (1536b → 1.5kb) не меняет тип хранения.</li>
  </ul>
</div>

## Быстрый пример {#quick}

```skadi
new ByteSize payload = 2kb
new ByteSize capacity = payload + 512b
new Bool enough = capacity >= 2kb

Memory scratch_memory = memory(capacity)
```

## Литералы {#literals}

```skadi
new ByteSize header = 64b
new ByteSize page = 4kb
new ByteSize arena = 8mb
new ByteSize archive = 1gb
new ByteSize dataset = 1tb
```

| Единица | Байты |
|---|---|
| `b` | 1 |
| `kb` | 1 024 |
| `mb` | 1 048 576 |
| `gb` | 1 073 741 824 |
| `tb` | 1 099 511 627 776 |

Литерал пишется слитно (`1.5kb` и `1 kb` не входят). Компилятор проверяет
переполнение при переводе в signed `i64`.

## Арифметика {#arithmetic}

| Выражение | Результат |
|---|---|
| `ByteSize + ByteSize`, `ByteSize - ByteSize` | `ByteSize` |
| `-ByteSize` | `ByteSize` |
| `ByteSize * integer` | `ByteSize` |
| `ByteSize / integer` | `ByteSize` |
| `ByteSize / ByteSize` | `Float` |
| сравнения двух `ByteSize` | `Bool` |

`as_bytes(ByteSize) returns i64` возвращает точное число байтов. Вычитание может
дать отрицательный `ByteSize` — он допустим для расчёта, но не как ёмкость Memory.

## Связь с Memory {#memory}

```skadi
fn with_overhead(ByteSize payload) returns ByteSize {
    return payload + 1kb
}

new ByteSize capacity = with_overhead(4kb)
Memory assets_memory = memory(capacity) on error {
    output("memory capacity rejected")
}
```

`allow grow` принимает `ByteSize` как размер первого chunk; `memory.child(size)`
резервирует ёмкость в parent; `memory.static(size)` требует compile-time literal.

## Контейнеры {#containers}

```skadi
fn calculate() returns ByteSize {
    return 4kb
}

Task(ByteSize) calculation_task = run calculate()
new ByteSize capacity = wait calculation_task
new ByteSize List options = [2kb, capacity]
```

<details class="skadi-spoiler" markdown="1">
<summary>Ограничения MVP</summary>

Нет decimal `kB/MB`, нет IEC-нотации `KiB/MiB`, нет дробных литералов и общей
dimensional algebra. Проверяемый пример: `benchmarks/bench_14_byte_size_budget.skd`.
</details>
