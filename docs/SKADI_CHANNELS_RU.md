# Каналы и обмен сообщениями

Сначала прочитайте [Task и обязательный wait](concurrency.md).
Здесь задачи взаимодействуют через сообщения. Примеры с `Reading` и пятью
workers являются самостоятельными программами.

## Каналы

`Channel(T)` передаёт value-safe сообщения между задачами:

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

`channel(N)` создаёт bounded FIFO с явно заданной ёмкостью:

- `N` должен быть больше нуля;
- `send` блокируется, когда буфер заполнен;
- `receive` блокируется, когда буфер пуст;
- сообщения из одного канала выдаются в FIFO-порядке;
- несколько producers и consumers могут безопасно использовать один канал.

При нескольких producers FIFO отражает фактический порядок успешных `send`, а не
порядок строк `run` в исходнике. Гарантия fairness между ожидающими потоками пока
не задаётся.

Положительная ёмкость проверяется runtime. Нарушение завершается диагностикой
`SC-RT-312`.

### Backpressure

Небольшой буфер намеренно замедляет producer, если consumer не успевает:

```skadi
Channel(Int) values = channel(1)
```

Это встроенный backpressure. `try_send` позволяет не ждать свободного места,
`close` завершает поток данных, а timed-формы ограничивают ожидание. Пока нет
`try_receive` и `select`.

### Завершение consumer

Канал не закрывается автоматически. Consumer должен знать количество сообщений
или получать явное значение протокола завершения. Если consumer ждёт сообщение,
которое никто не отправит, программа заблокируется.

## Несколько параллельных задач

В языке нет специальной конструкции `run 5`. Нужно создать пять независимых
handle. Важно сначала запустить всю группу и только потом ожидать её:

```skadi
fn square_and_send(Int value, Channel(Int) results) {
    results.send(value * value)
}

Channel(Int) results = channel(2)
Task first_task = run square_and_send(1, results)
Task second_task = run square_and_send(2, results)
Task third_task = run square_and_send(3, results)
Task fourth_task = run square_and_send(4, results)
Task fifth_task = run square_and_send(5, results)

new Int total = 0
new Int received = 0
while received < 5 {
    new Int value = results.receive()
    total = total + value
    received++
}

wait first_task
wait second_task
wait third_task
wait fourth_task
wait fifth_task
output(total)
```

Текущий desktop runtime не задаёт искусственный лимит количества задач, но каждая
задача занимает системный поток и stack. Практический предел определяется ОС,
памятью и C toolchain. Thread pool и work-stealing scheduler пока отсутствуют,
поэтому тысячи коротких задач не являются рекомендуемым сценарием.

Порядок старта, завершения и обычного `output` из разных tasks не определён.
Детерминированным должен быть протокол обмена и итог после всех обязательных
`wait`, а не последовательность планирования потоков.

Если написать `run`, сразу `wait`, а затем следующий `run`, работа будет
последовательной:

```skadi
Task(Int) first_task = run calculate(3)
new Int first = wait first_task
Task(Int) second_task = run calculate(4)
new Int second = wait second_task
```

## Закрытие канала

Только owning binding может вызвать `close`. После закрытия новые сообщения не
принимаются, но уже поставленные в очередь сообщения читаются до исчерпания:

```skadi
Channel(Int) values = channel(4)
values.send(7)
values.close()

new Int value = 0
value = values.receive() on error {
    output("channel drained")
}
```

`send ... on error` сообщает о закрытом канале. `try_send` не блокирует и
возвращает `Bool`: `false` означает закрытие, заполнение очереди или занятый
механизм синхронизации.

## Данные на границе задачи

Аргументы `run`, результат `Task(T)` и payload `Channel(T)` проверяются
рекурсивно.

Разрешены:

- числа, `Bool`, `Char`;
- `Text` и `Path` без region-owned payload;
- поддержанные `List` с самостоятельным heap backing и структуры с такими полями
  в Unicode CLI; [контракт copies](SKADI_CONCURRENCY_PAYLOADS_RU.md);
- value-like `struct`, если все поля также безопасны;
- `Channel(T)` как специальная shared capability в аргументе task.

Запрещены:

- `Memory`;
- `Task` и вложенный `Channel` как сообщение;
- shared mutable List backing; legacy reference ABI по-прежнему запрещает List boundary;
- region-owned значения из `place in`;
- структуры, рекурсивно содержащие запрещённые capability или payload.

Shared mutable memory не является моделью по умолчанию. Канал владеет общей
очередью, но переносимое сообщение копируется как value-safe representation.

Owning declaration `Channel(T) name = channel(N)` нужно размещать вне loop и
`place in`. Borrowed Channel-параметр можно использовать внутри worker и циклов.
Owner канала должен жить дольше всех задач, которым канал передан; все такие
задачи нужно `wait` до выхода из scope owner.

## Стоимость передачи

`run` создаёт настоящий native thread; повторный запуск короткой задачи в цикле
не становится пулом workers. Если нужна длительная обработка сообщений, обычно
выгоднее запустить worker один раз и передавать ему данные через Channel.

Передача скалярного payload не выделяет память на каждое сообщение. Передача
Text и поддержанных List создаёт независимый snapshot; размер текста/контейнера
влияет на стоимость. Receive в heap может принять готовое storage без новой
копии, но receive в другой Memory region требует копирования по его lifetime.

`try_send` с уже существующим managed-значением может отказать на полном,
закрытом или занятом канале до snapshot allocation. Но выражение аргумента
всё равно вычисляется: `try_send(concat(...))` не обещает нулевых аллокаций.
Обычный `send` и `send_for` готовят snapshot перед попыткой публикации; timeout
или закрытие канала не означают, что этой работы не было. `0ns` запрещает
ожидание свободного места/сообщения, но не превращает операцию в lock-free API.

Результат `receive` и `receive_for` можно объявить сразу с обработчиком:

```skadi
Channel(Int) messages = channel(1)
messages.send(42)
new Int value = messages.receive_for(0ns) on error failure {
    output(failure)
    return 1
}
output(value)
messages.close()
```

У checked-декларации нужен явный тип. Handler должен завершать ветку через
`return` или `return error`: новое значение при отказе не создано и внутри
handler недоступно. У `receive_for` в handler также доступен `timed_out`.
Если после ошибки нужно продолжить работу с прежним значением, используйте
раздельные объявление и checked-присваивание.

## Ошибки и взаимные блокировки

Compiler предотвращает потерю handle и небезопасную передачу данных, но не может
доказать отсутствие protocol deadlock.

Проверяйте следующие ситуации:

- consumer ожидает больше сообщений, чем producers отправляют;
- producer заблокирован на полном канале, а caller вызывает `wait producer` до
  чтения канала;
- две задачи ждут сообщения друг от друга;
- blocking `send/receive` внутри stoppable task не имеет `on error`, поэтому
  фактическая cancellation завершится `SC-RT-315`;
- channel owner выходит из scope раньше задачи-пользователя.

Для диагностики проекта используйте:

```text
skadi check
skadi build
skadi run
```

Frontend ошибки имеют `SC-SEM-*`, ошибки runtime — `SC-RT-*`, а проблемы C
toolchain отдельно помечаются CLI как toolchain failures.

Если runtime не может создать native thread или synchronization object, текущий
MVP выдаёт coded runtime diagnostic и завершает процесс. Recoverable
`run ... on error` пока отсутствует.


Ограниченное ожидание разобрано в [остановке и таймаутах](task-control.md).
