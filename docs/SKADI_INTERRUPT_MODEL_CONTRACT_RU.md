# Контракт `on interrupt`

Статус: **Accepted design, host periodic и experimental ESP-IDF GPTimer/GPIO MVP реализованы**.

## 1. Typed source

Interrupt binding выражается в программе typed capability, а не скрытым
сопоставлением строки в manifest:

```skadi
Interrupt tick = interrupts.periodic(10ms)

on interrupt tick {
    ticks.try_send(1)
}
```

Platform module может предоставить аппаратный источник:

```skadi
Interrupt button = interrupts.gpio(4, InterruptEdge.Falling, GpioPull.Up)
```

Manifest выбирает target/backend, но не переименовывает обработчики.

## 2. Execution context

Handler исполняется в ограниченном interrupt context. Semantic pass
транзитивно запрещает:

- allocation;
- blocking;
- `sleep`, `delay`, `wait`, `stop`;
- blocking `send` и `receive`;
- file/network/general I/O;
- acquisition и release ресурсов;
- Canvas presentation;
- вызов функций без доказанного interrupt-safe контракта.

Разрешены scalar/value-safe вычисления и небольшой interrupt-safe API.
Основной первый bridge в normal context — `Channel.try_send` в заранее
созданный bounded channel.

## 3. Lifetime

Interrupt capability имеет owner. Регистрация handler действует не дольше
owner scope и снимается до освобождения captured capabilities. Handler не может
захватывать обычные mutable references; первый slice разрешает только явно
проверенные program-lifetime или capability captures.

## 4. Backends

- Windows/POSIX host backend предоставляет simulated periodic interrupt для
  semantic/runtime/showcase validation;
- backend не выдаётся за hardware IRQ;
- ESP-IDF backend связывает `interrupts.periodic` с hardware GPTimer callback и
  использует ISR-safe `Channel.try_send`;
- ESP-IDF GPIO ISR подключён через `interrupts.gpio` с явными edge/pull;
  его source и SDK compile проверены. Реальные delivery/latency на плате
  не проверены; остальные hardware sources остаются будущими расширениями.

## 5. Отложено

- priorities и affinity;
- nested interrupts;
- dynamic handler replacement;
- arbitrary device registry;
- platform-specific interrupt payloads.
