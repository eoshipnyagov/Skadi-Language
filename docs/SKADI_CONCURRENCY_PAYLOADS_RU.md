# Передача значений между задачами

Текущий Unicode CLI поддерживает List в аргументах/результатах Task и в сообщениях
Channel. Передача по умолчанию — **копия значения, не общая изменяемая память**.

```skadi
fn adjust(Int List values) returns Int List {
    values[0] = 9
    return values
}
new Int List source = [1, 2]
Task(Int List) work = run adjust(source)
source[0] = 7
new Int List result = wait work
output(source[0], "|", result[0]) // 7|9
```

Worker получает собственный backing списка. Изменения caller не затрагивают
worker и наоборот. Переданные structs с List-полями следуют тому же правилу.
Результат wait — owned значение, не указатель на stack завершённого потока.

## Поддержанные Типы

| Payload | Task и Channel |
| --- | --- |
| Int, fixed integers, Bool, Float/f32/f64 | Поддержаны |
| Text, Path, Symbol, FileMode | Поддержаны |
| Time/Duration/ByteSize/Angle | Поддержаны |
| Vec2/3/4, Color, Rect | Поддержаны |
| Поддержанные Text/Path/numeric/Bool/units/VecN List | Самостоятельный heap backing |
| Обычные structs, все поля которых безопасны | Рекурсивная value-copy |
| Memory/File/Canvas/Window/Task и вложенный Channel в сообщении | Запрещены |
| Региональные values и borrowed entry parameters Task | Прежние ограничения сохранены |

Symbol/Char/Color/Rect/FileMode List, record/nested/nominal Lists и Input snapshots
подключены к backend. Контейнеры получают самостоятельный heap backing;
поддержка дополнительных payload types не разрешает shared mutable aliases.

## Каналы

```skadi
Channel(Int List) queue = channel(1)
new Int List source = [1, 2]
queue.send(source) on error { return 1 }
source[0] = 7
new Int List result = []
result = queue.receive() on error { return 2 }
output(result[0]) // 1
queue.close()
```

Успешный send публикует самостоятельный snapshot. Try_send возвращает false
при отказе публикации или нехватке памяти. Full/closed/contended preflight не
делает дополнительную копию payload, хотя вычисление самого argument сохраняет
обычные side effects и стоимость. Send_for/receive_for требуют on error и
используют Duration; timed_out означает timeout, не любую ошибку.

Ошибка присваивания сохраняет прежний destination. При receive-OOM сообщение
уже изъято из очереди и освобождено: повторное receive не повторяет его.
Close запрещает новые сообщения, но принятые ещё можно дочитать. Непрочитанные
owned payloads освобождаются при окончательном уничтожении queue storage.

## Стоимость

Числовой List копирует элементы за O(n), обычно с одним выделением backing.
Heap Text List копирует таблицу слотов, но может удерживать immutable Text-блоки
атомарными references. Это безопасное переиспользование неизменяемых данных,
не общий mutable List и не GC. Path List копирует также byte payloads путей.

Worker не делает вторую копию уже захваченного List на входе в функцию.
Уникальный temporary-результат или literal может передать backing вместо лишней
копии: живой caller-список при этом не отбирается и mutable alias не возникает.
Wait в том же heap передаёт owned результат; другой Memory-region может требовать
копию. Явные copies в вашем коде — например fields/returns — имеют обычную стоимость.
Скалярные Channel send/receive не выделяют payload memory на каждое сообщение.

Пример с пятью workers, Report со списками и Channel:

```sh
skadi quick-run examples/unicode-concurrency-payloads/main.skd
```
