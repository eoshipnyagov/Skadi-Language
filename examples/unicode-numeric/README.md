# Unicode numeric smoke

Пример проверяет возвращённую числовую поверхность default Unicode backend:
fixed-width integers, биты, checked casts, `f64`, `Angle` и scalar math рядом
с новым `Text`. Он не демонстрирует numeric List или embedded targets: они
ещё не перенесены.

Из корня репозитория:

```sh
skadi quick-run examples/unicode-numeric/main.skd
```

Или из директории примера:

```sh
skadi check
skadi build
skadi run
```

Ожидаемый вывод:

```text
Fields: 4
Horizontal: 10.392305
Degrees: 30.000000
Flag 3: true
Fraction rejected
Sample: 17
Maximum: 18446744073709551615
Double precision: true
```

`on error` обрабатывает нецелое значение при checked-конверсии. Прежний
`sample` остаётся равен 17; остальные вычисления продолжаются. Вывод проекции
использует `cos(Angle) -> Float`, затем явное расширение в `f64`: это не обещание
double-precision тригонометрии. Поля строки здесь только разделены, не разобраны
как числа; текстовые конверсии будут отдельным этапом.
