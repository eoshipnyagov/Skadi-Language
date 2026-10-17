# Interrupts and Event Delivery

Read [channels](channels.en.md) and [Duration](time-duration.en.md) first.
A handler forwards a small event; ordinary tasks perform the work.

## Periodic host interrupts

```skadi
Channel(Int) ticks = channel(8)
Interrupt timer = interrupts.periodic(10ms)
on interrupt timer {
    ticks.try_send(1)
}
```

An interrupt handler has strict context rules: no allocation, blocking operations,
I/O, sleep/delay, wait/stop, resource management, or ordinary user calls.
`Channel.try_send` bridges events into normal task context.
Windows and POSIX simulate host interrupts with a periodic system thread;
this is not a hardware IRQ or a hard-real-time guarantee.

See [Embedded](embedded.en.md) for ESP32 GPTimer and GPIO sources.
