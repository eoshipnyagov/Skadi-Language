# Прерывания и передача событий

Перед этой страницей прочитайте [каналы](channels.md) и
[Duration](time-duration.md). Handler передаёт короткое событие, обычная задача
выполняет основную работу.

## Периодические interrupts на host

Host MVP предоставляет типизированный периодический источник:

```skadi
Channel(Int) ticks = channel(8)
Interrupt timer = interrupts.periodic(10ms)

on interrupt timer {
    ticks.try_send(1)
}
```

Handler работает в строгом interrupt context. В нём запрещены allocation,
blocking operations, I/O, `sleep/delay`, `wait/stop`, управление ресурсами и
обычные пользовательские вызовы. Первый разрешённый bridge в normal context —
`Channel.try_send`. Windows и POSIX backend имитируют interrupt системным
периодическим потоком; это не hardware IRQ и не hard real-time гарантия.


ESP32 GPTimer и GPIO описаны в [Embedded](embedded.md).
