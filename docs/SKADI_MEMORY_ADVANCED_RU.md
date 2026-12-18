# Расширенная Memory в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Memory</code>
  </div>
  <p class="skadi-hero__lead">Рост, дочерние и статические регионы, стоимость региона и восстановление после отказа.</p>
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
    <tr><td><code>allow grow</code></td><td>дополнительные chunks без перемещения значений</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>memory.child</code></td><td>резерв внутри parent-region</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>memory.static</code></td><td>compile-time literal, без heap</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Стоимость</td><td>бюджет включает служебные заголовки и выравнивание</td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем продвинутые формы {#why}

Разные сценарии требуют разного поведения: рост для переменной нагрузки, child для
вложенных областей, static для встроенных буферов.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong><code>child</code> резервирует у parent.</strong> Сброс или завершение child не возвращает резерв parent.</li>
    <li><strong>Скрытого GC нет.</strong> Повторное построение временных значений в цикле может исчерпать fixed Memory.</li>
  </ul>
</div>

## Рост, дочерняя и статическая память {#forms}

```skadi
Memory cache_memory = memory(64kb, allow grow)

place in cache_memory {
    Memory scratch_memory = memory.child(8kb)
    place in scratch_memory {
        new Text preview = "temporary"
        output(preview)
    }
}

Memory device_memory = memory.static(4kb)
```

- `allow grow` создаёт дополнительные chunks; ранее размещённые значения не
  перемещаются.
- `memory.child(size)` доступна только внутри `place in parent_memory`; не
  поддерживает `allow grow`.
- `memory.static(size)` требует положительный compile-time literal и разрешена
  только на корневом уровне.

## Стоимость региона {#cost}

Размер Memory — бюджет буфера, включая служебные заголовки и выравнивание, а не
только байты данных. Удаление локального значения, замена Text или рост List не
возвращают уже занятое место bump-региону. Для обработки порциями выходите из
placement и вызывайте `reset()`.

## Ошибка индексного присваивания {#index}

`words[index] = value` для Text/Path создаёт снимок. Если не хватает памяти,
список сохраняет старый элемент, а отказ обрабатывается через `place in … on error`.
Проверка индекса — отдельно: выход за границы — `SC-RT-351`, а не OOM.

Отказ внутри обычной `edit`-функции передаётся активному placement. Recovery не
может неявно покинуть функцию с незавершённым Task (`SC-RT-303`): выполните `wait`
до потенциально аварийной операции.
