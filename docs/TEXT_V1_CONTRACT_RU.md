# Skadi v1: Контракт `Text`

Дата байтового контракта: 2026-05-25. Уточнение владения: 2026-10-07.
Статус: байтовый контракт `v1` сохранён; value/borrow контракт ниже принят
для текущей модели языка. KR-042 исправлен; List reclamation и полный borrow
alias analysis остаются отдельными работами.

## 1. Модель данных

- `Text` в `v1` хранится как UTF-8 строка.
- Все базовые операции `Text` в runtime трактуют строку как **последовательность байтов**, не графем.

## 2. Операции и семантика

1. `len(t)`
- Возвращает длину в байтах, не количество Unicode-символов.

2. `t[i]`
- Индексация по байтовому смещению.
- Тип результата: `Char`.
- Out-of-range: `'\0'` (fail-soft контракт `v1`).

Уточнение реализации 2026-10-07: для Text/Path bindings и текстовых полей
структур длина хранится в owner metadata и обновляется при замене значения.
`len(t)` и `t[i]` используют её за O(1), без повторного `strlen` на каждом
символе. Value/view parameters вычисляют длину при входе в функцию; edit
работает с metadata оригинала. Байтовый контракт и fail-soft границы не меняются.
Для временного выражения или элемента контейнера без binding metadata helper
может вычислять длину заново; создание нового текста и snapshots также не O(1).

3. `slice(t, start, end)`
- `start/end` интерпретируются как байтовые индексы.
- Границы нормализуются:

  - `start < 0 -> 0`
  - `end < start -> start`
  - `start/end > len -> len`
- Возвращает новый `Text`.
- Для binding/текстового поля берёт длину из owner metadata, без полного
  `strlen` исходной строки. Стоимость — O(k) на копирование k байтов результата;
  новый Text и его metadata по-прежнему требуют работы пропорционально k.
  Для unbound temporary или элемента контейнера без metadata возможен fallback
  O(n + k), где n — длина исходной строки.

4. `find(t, needle)` / `contains(t, needle)`
- Поиск по байтовым подпоследовательностям.
- `find` возвращает байтовую позицию или `-1`.

## 3. Пример с UTF-8

Для `t = "Пр"`:

- `len(t) == 4` (два кириллических символа по 2 байта каждый в UTF-8),
- `t[0]` и `t[1]` — байты первого символа, а не отдельные Unicode-кодпоинты.

## 4. Границы v1

- `v1` не гарантирует grapheme-aware операции.
- Для UI/локализации и «символьной» семантики нужен отдельный слой (`v2+`).

## 5. Принятый контракт значения и владения

`Text` — обычное значение с неизменяемым содержимым, а не linear resource
и не пользовательский указатель. Binding можно заменить другим Text;
существующие копии значения от этого не меняются. `constant` запрещает
замену binding, а не включает особый режим хранения байтов.
Запись `text[i] = ch` не является операцией Text: изменение создаёт новый текст.

| Форма | Гарантия языка |
|---|---|
| `new Text b = a`, `b = a` | Получатель хранит самостоятельное значение; изменение или уничтожение source не инвалидирует получателя при соблюдении правил Memory |
| `fn f(Text value)` | Самостоятельное значение; локальное присваивание не меняет caller. Уже переданный текст сохраняется, даже если source owner затем заменяется через другой edit-параметр |
| `fn f(view Text value)`, `f(view text)` | Read-only доступ к оригиналу на время синхронного вызова; нельзя заменить или уничтожить тот же borrowed binding, пока доступ активен |
| `fn f(edit Text value)`, `f(edit text)` | Exclusive доступ к оригинальному binding; присваивание меняет caller и его metadata, но не байты других Text-значений |
| Text в List/struct | Контейнер сохраняет значение; source lifetime не становится скрытой зависимостью вне явных правил размещения |
| `return`, успешный `pop()` | Caller получает самостоятельное значение; sole owner свежего/локального результата может передаваться без копирования |

Borrowed reference не сохраняется и не возвращается. Создать из `view` отдельное
значение посредством обычного копирования можно: это уже value, не escaping borrow.
`view` и `edit` одного binding одновременно несовместимы. Два самостоятельных
Text-значения не считаются конфликтующими borrows только из-за общего immutable
storage. Plain value + edit оригинального binding допустимы: первое значение
должно быть защищено от замены второго.

```skadi
fn rename(Text value) returns Text {
    value = concat(value, "!")
    return value
}

new Text original = "cat"
new Text renamed = rename(original)
output(original) // cat
output(renamed)  // cat!
```

Не требуется писать `view` в каждой функции чтения. Он выражает намерение
работать с оригиналом и позволяет избежать payload-copy, но не является
обязательной оптимизационной аннотацией обычного Text-параметра.
`Path` использует те же value/lifetime правила; это не добавляет path normalization.

### Самостоятельное значение не равно отдельной heap allocation

Физическое копирование, adoption свежего owner и безопасное разделение
immutable storage являются внутренними вариантами реализации. Наблюдаемая
семантика одинакова: текст остаётся действительным и не меняется при замене
другого binding. Unprotected raw pointer не является реализацией этой гарантии.
Storage освобождается не раньше завершения всех допустимых использований.
Это не разрешает shallow alias backing storage у обычной List-копии: списки
по-прежнему должны изменяться независимо. Возможное разделение immutable Text
payload не является разделением mutable состояния контейнера.

Переиспользование не должно обходить allocator/placement контракт, скрывать
зависимость от короткоживущего региона или делать прежнее значение доступным
после Memory.clear. Копирование между регионами сохраняет правила allocator
назначения; выход из локального региона не разрешается одним разделением storage.
При allocation failure assignment/set/pop сохраняют прежнюю цель; освобождение
старого payload не должно предшествовать успешной подготовке замены.

Контракт не вводит user-visible retain/release, новые keywords, tracing GC,
периодическую очистку или threshold-настройки. Local ownership bookkeeping
допустим как техника backend; его структура и необходимость counters/pins
для общего Text storage ещё не выбраны. KR-042 использует scoped stack read
records из существующего cleanup, без heap allocation на guard.
Требования: никакого поиска всей истории на get/set и никаких
обязательных строковых copies/allocations на каждом чтении. O(1) передача
обычного Text-параметра пока не обещается как универсальная стоимость.

## 6. Реализация и оставшиеся работы

- Binding snapshots, allocator-preserving assignment, immutable same-list reuse,
  независимые extraction/pop/return и cached binding length уже реализованы.
- **KR-042 исправлен:** обычный Text/Path-параметр защищён от heap release source
  при замене другого owner. Вложенные вызовы, методы, finite struct fields и
  expression operands используют scoped read records; iteration защищает своё
  значение до конца итерации. Видимый синтаксис и C ABI не изменились.
- `List(Text)` пока удерживает replaced/popped snapshots до уничтожения списка.
  **COST-04** требует bounded heap reclamation после защиты допустимых использований;
  это не обещание individual free внутри bump Memory.
- Следующий шаг после KR-042: сократить retained history без потери
  same-list reuse, OOM atomicity и линейной стоимости construction/copy.

Приёмка: оба KR-042 reproducers активны и зелёные; independent value + edit
сохраняют старый текст; view/edit conflicts и nested forwarding корректны;
shared slots, return/pop и error unwind не оставляют dangling payload; repeated
replacement не накапливает heap history без ограничения; Memory guards прежние.
Backend representation и C ABI не меняются одним принятием этого документа.

Heap release без readers имеет fast path; с readers lookup зависит от числа
активных temporary records, не от длины текста. Interprocedural Memory.clear и
полный view/edit alias checker этим bounded исправлением не реализованы.

Основания: исследование `LIST_SNAPSHOT_RECLAMATION_AUDIT_RU.md` в исходниках,
[реестр дефектов](behavior-audit.md), [memory guide](../user/memory.md).

