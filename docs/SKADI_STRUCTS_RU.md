# Структуры и методы

Передача поля в view/edit и ограничения constant: [доступ к данным](data-access.md).

Структура объединяет именованные поля. Сначала создайте значение и прочитайте поле:

```skadi
struct Point {
    Float x
    Float y
}
new Point point = {x = 2.0, y = 4.0}
output(point.x)
```

Имена в литерале соответствуют полям структуры. С полями можно работать через
`value.field`. Дальше описаны методы и управление доступом. Для правил передачи
оригинала функции см. [владение](ownership.md).

## Методы и видимость

```skadi
struct Counter {
    Int value
    hide Int limit

    fn current() returns Int { return my.value }

    fn bump(Int step) returns Int {
        my.value = my.value + step
        return my.value
    }
}

new Counter counter = {value = 0, limit = 10}
new Int current = counter.bump(2)
```

`hide` запрещает внешний доступ к полю, но методы того же struct используют его
через `my`. `local struct` не экспортируется из файла.

## Передача структуры в функцию

Через `view Counter` и `constant` можно вызвать читающий `current()`,
но нельзя вызвать изменяющий `bump()`. Compiler определяет изменения `my`
по телу метода и цепочке вызовов других методов `my`; отдельный маркер
для getter не нужен. Изменяющий метод требует изменяемый owning binding или `edit`-доступ.
Это работает и для `danger`-методов: `on error` не отменяет запрет изменения
через `view`. Вызов метода через borrowed receiver не создаёт копию struct.

Обычный struct-параметр по значению остаётся самостоятельным: изменение параметра
не меняет исходную переменную. Compiler может принять свежий owning результат
функции без повторного копирования, если allocator совместим. Присваивание
вложенного struct готовит и заменяет только это поддерево; остальные поля родителя
не копируются. При OOM старое поддерево остаётся действительным.

Для чтения большой структуры явно выбирайте `view`, если самостоятельный снимок
не нужен. Параметр по значению копирует поддержанные owning поля; его стоимость
зависит от объёма данных, а не только от числа полей в сигнатуре.

```skadi
struct Report { Text title Int List samples }
fn sample_count(view Report report) returns Int {
    return len(report.samples)
}
new Report report = {title = "Measurements", samples = [10, 20, 30]}
output(sample_count(view report)) // 3, без копии report и samples
```

Вложенный literal создаётся сразу в свежей структуре, без отдельной owning-копии
каждого промежуточного поддерева. Это не отменяет копирование живых значений,
использованных в его полях, и не гарантирует отсутствие C ABI carrier copies.

## Краткая запись полей

Field punning сокращает literal, когда имя переменной совпадает с полем:

```skadi
new Float x = 2.0
new Float y = 4.0
new Point from_components = {x, y}
```
