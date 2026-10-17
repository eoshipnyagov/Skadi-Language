# Владение и передача ресурсов

Передача обычных значений, view/edit и выбор копии объясняются в
[аргументах и результатах](argument-passing.md). Эта страница сосредоточена на ресурсах.

Skadi разделяет обычные значения и owning resources.

- `Int`, `Float`, `Bool`, `Char`, specialized numeric types и небольшие
  value-структуры копируются по значению.
- `Canvas`, `Window`, `File`, `Interrupt`, owning `Channel` и объявленные через
  `external resource` C handles имеют ровно одного владельца.
- `Memory` является region capability и не передаётся через `move`.
- `Task` имеет отдельный lifecycle: owner обязан завершить его через `wait`.

## Посмотреть, изменить или отдать

```skadi
fn fingerprint(view Canvas frame) returns Int {
    return frame.checksum()
}

fn paint(edit Canvas frame) {
    frame.clear(Color.terminal_blue)
}

fn consume(move Canvas frame) {
    output(frame.checksum())
}

Canvas frame = canvas(32, 24)
new Int before = fingerprint(view frame)
paint(edit frame)
consume(move frame)
```

- `view` даёт read-only borrow на время синхронного вызова.
- `edit` даёт exclusive mutable borrow на время вызова.
- `move` окончательно передаёт ownership. Старое имя после вызова недоступно.

Маркер виден и в сигнатуре, и в call site. Это не оптимизационная подсказка, а
часть поведения программы.

## Новое имя и factory

```skadi
Canvas first = canvas(32, 24)
Canvas second = move first
```

Теперь owner называется `second`; использовать `first` нельзя.

Factory возвращает ресурс только явно:

```skadi
fn make_frame() returns Canvas {
    Canvas frame = canvas(32, 24)
    frame.clear(Color.terminal_black)
    return move frame
}

Canvas frame = make_frame()
```

Результат функции уже является новым owner value, поэтому в assignment
дополнительный `move` не нужен.

## Control flow

```skadi
if hand_off {
    consume(move frame)
}

output(frame.checksum())
```

Такой код отклоняется: после `if` `frame` существует не на всех продолжающихся
путях. Передавайте ресурс после ветвления либо полностью завершайте работу с ним
в каждой ветке.

Move owner из повторяющегося `while`, `loop` или `iterate` также запрещён:
следующая итерация не должна неявно получать уже отданный ресурс. Создайте новый
owner внутри итерации, верните ресурс или передайте его после цикла.

## Cleanup и ошибки

Если scope всё ещё владеет ресурсом при выходе, generated runtime освобождает
его автоматически в обратном порядке создания. После `move` cleanup выполняет
только новый owner.

Built-in `File` следует общему правилу, но знает свой runtime destructor:
незакрытый owner автоматически закрывается на выходе из scope. `file.close()
on error { ... }` позволяет освободить дескриптор раньше. `read_all` и `write`
допустимы через owner или `edit File`; `view File` не меняет курсор, а закрыть
borrowed handle нельзя.

Исключение — opaque `external resource`: Skadi не знает чужой destructor и не
угадывает его по имени. Такой owner обязан покинуть scope через явный вызов с
`move`; обычно это `external danger fn ...close(move Resource value)` с
обязательным `on error`.

Fallible factory не требует nullable или заранее фиктивного handle:
`new Resource value = create() on error { return ... }` создаёт owner только
при success. В error-handler имя `value` ещё не существует, поэтому handler
обязан завершить этот путь через `return` или `return error`.

Закрытый ресурс и moved resource различаются:

- операцию над `closed`/`maybe closed` можно обработать через `on error`;
- потеря ownership после `move` является статической ошибкой и не
  восстанавливается через `on error`.

Полный набор проверочных сценариев находится во внутреннем
[Ownership UX Lab](../internal/ownership-ux-lab.md). Рабочий пример:
`examples/ownership/01_move_canvas_factory.skd`.
