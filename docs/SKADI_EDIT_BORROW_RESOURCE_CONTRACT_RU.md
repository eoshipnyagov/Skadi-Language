# Контракт `view` / `edit` доступа и ресурсов

Статус: **Accepted design, bounded MVP**.

Практическая проверка читаемости и будущей передачи владения:
[Ownership UX Lab](ownership-ux-lab.md).

## 1. Ментальная модель

У значения есть один owner. Owner может временно дать оригинал функции:

- посмотреть через `view`;
- изменить через `edit`;
- окончательно передать через `move`.

Функция не может сохранить borrowed value, вернуть его или передать задаче,
которая переживёт вызов.

## 2. Синтаксис

```skadi
fn show(view Player player) {
    output(player.name)
}

fn damage(edit Player player, Int amount) {
    player.health = player.health - amount
}

show(view player)
damage(edit player, 10)
```

`view` и `edit` видны в declaration и call site. Это намеренно делает передачу
оригинала заметной с обеих сторон API.

## 3. Bounded MVP rules

- borrow живёт ровно один синхронный вызов;
- `edit T` является exclusive mutable borrow;
- `constant` binding и `view` parameter нельзя передать через `edit`;
- `view T` является shared read-only borrow;
- одновременно разрешён один mutable borrow либо несколько read-only borrows;
- borrowed reference не является first-class value;
- borrow нельзя записать в variable, `struct`, `List` или `Channel`;
- borrow нельзя вернуть;
- borrow нельзя передать через `run`;
- lifetime-аннотации в source не нужны.

Для обычного Text-параметра действует самостоятельное value, не скрытый borrow.
View/edit одного Text binding конфликтуют; value + edit оригинала допустимы,
поскольку значение должно сохранять свой текст независимо от замены binding.
Копирование Text из view создаёт самостоятельное значение и не является
escaping reference. Immutable storage sharing не превращает два разных values
в один mutable binding. См. [контракт Text](text-contract-v1.md).
KR-042 исправлен scoped read protection в existing cleanup. Это не вводит новую
форму синтаксиса или blanket payload-copy; полный borrow alias analysis остаётся
отдельным требованием, не доказанным этим bounded runtime исправлением.

На C-границе тот же контракт используется формой `view Buffer(T)` /
`edit Buffer(T)`: typed `T List` раскрывается в pointer + length только на время
синхронного `external fn` вызова. Сам `Buffer(T)` не является storable type.

## 3.1. Методы struct

Для пользовательских struct receiver-effect summary определяет, может ли метод
изменять `my`. Прямая запись, передача mutable receiver и транзитивный вызов
изменяющего `my.method` делают метод изменяющим. Recursive pure methods остаются
читающими; cycles с записью распространяют mutation на всю зависимую цепочку.
Условные записи считаются возможными. Legacy raw for clauses классифицируются
консервативно как mutable, без анализа текстового C.

`view`/`constant` разрешают только читающие методы, включая fallible calls.
C declarations и definitions используют один signature emitter: const receiver
для чтения, mutable receiver для изменения. Borrowed receiver передаётся как
pointer, не pointer-to-pointer; const не снимается cast и нет скрытой struct-copy.
Это bounded receiver summary, не завершение общего borrow alias analysis.

## 4. Resource handles

Реализованные `File` и `Window`, а также будущие `Port`/`Display`, являются linear owning
capabilities:

- не копируются;
- автоматически закрываются в конце scope;
- могут быть закрыты раньше через `.close()`;
- операция над `maybe closed` или `closed` требует `on error`;
- заведомо закрытая операция отклоняется статически даже при наличии handler;
- `move` и нарушение borrow-прав не являются runtime-ошибками и не обходятся
  через `on error`;
- cleanup идёт в обратном порядке acquisition;
- owning resource передаётся функции через явный `move` в сигнатуре и call site;
- factory возвращает resource только как `return move resource`.

Однооперационные `read`/`write` остаются удобным whole-file API. Для
долгоживущего handle реализованы `fs.open`, `File.read_all/write/close`,
`FileMode`, `view/edit/move` и автоматическая scope cleanup.

Opaque C handle объявляется через `external resource Name`. Он использует те же
`view`/`edit`/`move` правила, но не имеет автоматического cleanup: frontend не
знает destructor внешней библиотеки, поэтому owner должен быть явно передан
consuming external-функции на каждом пути до выхода из scope.

`.close()` не является универсальным resource API. Сейчас он предметно
реализован у `Window`, `Channel` и `File`; будущие `Port` и `Socket` смогут
использовать тот же lifecycle engine. `Task`, `Interrupt`, `Memory` и `Canvas`
сохраняют собственные естественные операции `wait`/`stop`, `clear` либо только
автоматический cleanup.

## 5. Keywords

- canonical immutable marker называется `constant`, не `const`;
- `view` относится к read-only borrow model и не делает сам resource глобально immutable;
- `edit` относится к borrow model;
- `view`, `edit` и `move` остаются полностью зарезервированными
  словами, а не contextual keywords;
- `fixed` и `const` являются обычными identifiers, а не declaration modifiers;
- если embedded потребует static storage, будет введён отдельный `static`
  contract, а не переиспользован `fixed`;
- `allow grow/drop` является contextual policy только внутри `memory(...)`.
