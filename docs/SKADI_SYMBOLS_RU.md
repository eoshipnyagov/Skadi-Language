# Symbol, Char и символы Unicode

Text хранит проверенный UTF-8. Для одного Unicode scalar value используется
`Symbol`, для ASCII-совместимого одиночного значения — `Char`.
Сначала прочитайте [Text](text-path.md).

## Три разных значения

| Тип | Что хранит | Пример |
|---|---|---|
| `Text` | Последовательность Unicode scalar values | `new Text name = "Я🙂"` |
| `Symbol` | Один Unicode scalar value | `new Symbol mark = "🙂"` |
| `Char` | ASCII-символ | `new Char separator = ','` |

Одинаковый вид при выводе не делает переменные этих типов взаимозаменяемыми.
`Symbol` не является строкой длины один и не означает произвольный видимый знак
из нескольких Unicode scalars.

## Индексация и обход текста

```skadi
new Text text = "Я🙂"
new Symbol first = text[0]
output(len(text), "|", byte_len(text))
output(first, "|", symbol_code(first))
iterate text as item {
    output(item)
}
```

Вывод:

```text
2|6
Я|1071
Я
🙂
```

Индекс — номер scalar, начиная с нуля. `Text[index]` возвращает Symbol;
неверный индекс завершает программу с `SC-RT-355`, без обработчика `on error`.
При обходе item тоже имеет тип Symbol. Замена исходной переменной Text во время
обхода не меняет уже начатый snapshot обхода.

## Создание и явные преобразования

```skadi
new Symbol star = "★"
new Symbol from_code = symbol_from_code(9733) on error { return 1 }
new Symbol from_text = symbol_from_text("★") on error { return 2 }
output(star == from_code, "|", star == from_text)
new Text printable = symbol_text(star)
output(printable, "|", symbol_code(star))
```

Вывод: `true|true`, затем `★|9733`.
Литерал в кавычках допустим в контексте Symbol, если содержит ровно один scalar.
Обычная переменная Text не превращается в Symbol неявно.

| Функция | Правило |
|---|---|
| `symbol_from_text(text)` | Ровно один scalar; требует `on error` |
| `symbol_from_code(number)` | Код 0..U+10FFFF, кроме суррогатов; требует `on error` |
| `symbol_code(symbol)` | Возвращает `u32` |
| `symbol_text(symbol)` | Создаёт Text; обычные правила выделения памяти |

Отрицательное число, суррогат или код выше U+10FFFF отклоняются, а не усекаются.
В присваивании существующему Symbol отказ сохраняет прежнее значение.
`symbol_text` не принимает прямой `on error`; отказ выделения обрабатывается
на действующей границе Memory/danger.

## Scalar и видимый символ

Буква `e` плюс отдельный combining acute accent U+0301 — два scalars, хотя
на экране могут выглядеть одним знаком. Семейные emoji и некоторые флаги тоже
могут состоять из нескольких scalars. `len`, индекс и `slice` не считают
пользовательские grapheme clusters. Автоматическая Unicode-нормализация
при поиске и сравнении не выполняется.

NUL — допустимое содержимое Text/Symbol. Его код — 0; он не завершает Text.
На границе путей ОС действуют другие ограничения: [Path](paths.md).
Для кодировки и декодировки байтов см. [UTF-8 и байты](text-bytes.md).
