# Каналы в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Channel</code>
  </div>
  <p class="skadi-hero__lead">Bounded FIFO для value-safe сообщений между задачами. Несколько producers/consumers на одном канале.</p>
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
    <tr><td><code>channel(N)</code></td><td>bounded FIFO; <code>N &gt; 0</code>, иначе <code>SC-RT-312</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>send</code> / <code>receive</code></td><td>блокируются при заполнении / пустоте</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>close</code></td><td>только owning binding; очередь читается до исчерпания</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>try_send</code></td><td>не блокирует, возвращает <code>Bool</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем Channel {#why}

Канал владеет общей очередью, но переносимое сообщение копируется как value-safe
представление — shared mutable memory не является моделью по умолчанию.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Встроенный backpressure.</strong> Небольшой буфер замедляет producer, если consumer не успевает.</li>
    <li><strong>Явное завершение.</strong> Канал не закрывается автоматически; consumer должен знать количество сообщений или протокол завершения.</li>
  </ul>
</div>

## Каналы {#channels}

```skadi
struct Reading {
    Int sensor_id
    Float value
}

Channel(Reading) readings = channel(8)
new Reading reading = {sensor_id = 1, value = 2.0}
readings.send(reading)
new Reading next_reading = readings.receive()
```

- `send` блокируется при заполненном буфере, `receive` — при пустом;
- сообщения выдаются в FIFO-порядке;
- несколько producers/consumers могут безопасно использовать один канал.

## Несколько параллельных задач {#parallel}

В языке нет `run 5` — создайте несколько независимых handle и запустите всю группу
до ожидания:

```skadi
fn square_and_send(Int value, Channel(Int) results) {
    results.send(value * value)
}

Channel(Int) results = channel(2)
Task first_task = run square_and_send(1, results)
Task second_task = run square_and_send(2, results)

new Int total = 0
new Int received = 0
while received < 2 {
    new Int value = results.receive()
    total = total + value
    received++
}
wait first_task
wait second_task
output(total)
```

Если `run` → сразу `wait`, работа будет последовательной.

## Закрытие канала {#close}

```skadi
Channel(Int) values = channel(4)
values.send(7)
values.close()

new Int value = 0
value = values.receive() on error {
    output("channel drained")
}
```

После закрытия новые сообщения не принимаются, но очередь читается до исчерпания.
`send … on error` сообщает о закрытом канале.

## Данные на границе задачи {#payloads}

Разрешены: числа, `Bool`, `Char`, `Text`/`Path`, поддержанные `List` со
самостоятельным heap backing, value-like `struct`, `Channel(T)` как shared capability
в аргументе task. Запрещены: `Memory`, `Task`, вложенный `Channel`, region-owned
значения. Подробнее: [передача данных между задачами](concurrency-payloads.md).

<details class="skadi-spoiler" markdown="1">
<summary>Стоимость и ошибки</summary>

`run` создаёт настоящий native thread. Передача скалярного payload не выделяет
память на сообщение; Text/List создают независимый снимок.

Compiler предотвращает потерю handle, но не доказывает отсутствие protocol
deadlock: проверяйте, что consumer не ждёт больше сообщений, чем producers
отправляют, и что owner канала живёт дольше задач-пользователей.
</details>
