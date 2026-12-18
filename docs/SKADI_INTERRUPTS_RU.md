# Прерывания в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>on interrupt</code>
  </div>
  <p class="skadi-hero__lead">Handler передаёт короткое событие в обычную задачу через <code>Channel.try_send</code>.</p>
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
    <tr><td><code>interrupts.periodic</code></td><td>типизированный периодический источник на host</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>on interrupt</code></td><td>handler в строгом interrupt context</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Bridge</td><td><code>Channel.try_send</code> — первый разрешённый bridge</td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем прерывания {#why}

Handler передаёт короткое событие, а обычная задача выполняет основную работу —
interrupt context остаётся узким.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Строгий interrupt context.</strong> В handler запрещены allocation, blocking, I/O, <code>sleep</code>, <code>wait</code> и обычные вызовы.</li>
    <li><strong>Один bridge.</strong> В normal context — только <code>Channel.try_send</code>.</li>
  </ul>
</div>

## Периодические interrupts на host {#periodic}

```skadi
Channel(Int) ticks = channel(8)
Interrupt timer = interrupts.periodic(10ms)

on interrupt timer {
    ticks.try_send(1)
}
```

Windows и POSIX имитируют interrupt системным периодическим потоком — это не
hardware IRQ и не hard real-time гарантия. ESP32 GPTimer и GPIO: [Embedded](embedded.md).
