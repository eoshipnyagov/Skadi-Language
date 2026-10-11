# Unicode: время и размеры

Из корня репозитория, с CLI из текущих исходников:

```sh
skadi quick-run examples/unicode-units/main.skd
```

Из директории примера можно выполнить `skadi check`, `skadi build`, `skadi run`.

Ожидаемый вывод:

```text
Готово: Я中🙂
Interval ns: 2000000
Capacity bytes: 2560
Monotonic: true
Symbols: 11
```

Пример передаёт `Duration` и `ByteSize` в Task, вычисляет capacity Memory,
создаёт Unicode Text в placement и сохраняет самостоятельный результат после
clear. `elapsed` измеряет monotonic интервал, а не календарное время.

Наносекунды — точность представления, не гарантия точности планировщика;
поэтому проверка не сравнивает фактическую задержку с точным числом. Вывод
единиц требует явных `as_nanoseconds` / `as_bytes`, оба возвращают `i64`.
Списки и каналы этих nominal типов пока не подключены к Unicode backend.
