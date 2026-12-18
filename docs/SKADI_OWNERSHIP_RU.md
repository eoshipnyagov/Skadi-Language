# Владение ресурсами в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>view</code><code>edit</code><code>move</code>
  </div>
  <p class="skadi-hero__lead">Ресурсы имеют ровно одного владельца. Доступ к ним — через <code>view</code>/<code>edit</code>, передача — через <code>move</code>.</p>
</div>

<div class="skadi-meta">
  <span class="skadi-meta__status">Stable</span>
  <span class="skadi-meta__field"><b>Появилось</b> v1</span>
  <span class="skadi-meta__field"><b>Обновлено</b> <!--@updated--></span>
  <span class="skadi-meta__field"><b>Коммит</b> <!--@commit--></span>
</div>

## Сводка {#summary}

<table class="skadi-summary">
  <thead>
    <tr><th>Категория</th><th>Правило</th></tr>
  </thead>
  <tbody>
    <tr><td>Обычные значения</td><td>копируются по значению</td></tr>
    <tr><td>Owning ресурсы</td><td>один владелец: Canvas/Window/File/Interrupt/Channel/external resource</td></tr>
    <tr><td><code>Memory</code></td><td>region capability, не передаётся через move</td></tr>
    <tr><td><code>Task</code></td><td>owner обязан завершить через <code>wait</code></td></tr>
  </tbody>
</table>

## Зачем владение {#why}

Разделение значений и ресурсов делает ownership видимым: маркер `view`/`edit`/`move`
— часть поведения программы, а не оптимизационная подсказка.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Маркер виден в сигнатуре и в call site.</strong> Читателю ясно, что происходит с ресурсом.</li>
    <li><strong>Move — окончательно.</strong> Старое имя после передачи недоступно.</li>
  </ul>
</div>

## Посмотреть, изменить или отдать {#forms}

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

`view` — read-only borrow, `edit` — exclusive mutable borrow, `move` — окончательная
передача ownership.

## Новое имя и factory {#factory}

```skadi
Canvas first = canvas(32, 24)
Canvas second = move first
```

Теперь owner называется `second`. Factory возвращает ресурс явно:

```skadi
fn make_frame() returns Canvas {
    Canvas frame = canvas(32, 24)
    return move frame
}
```

## Control flow {#control-flow}

```skadi
if hand_off {
    consume(move frame)
}
output(frame.checksum()) // ошибка: frame существует не на всех путях
```

Передавайте ресурс после ветвления либо завершайте работу с ним в каждой ветке.
Move owner из повторяющегося цикла тоже запрещён.

## Cleanup и ошибки {#cleanup}

При выходе из scope runtime освобождает ресурс в обратном порядке создания.
`File` знает свой destructor и закрывается автоматически; `file.close() on error`
позволяет освободить дескриптор раньше. Opaque `external resource` обязан покинуть
scope через явный `move`-вызов.

Закрытый и moved ресурс различаются: операцию над `closed` можно обработать через
`on error`; потеря ownership после `move` — статическая ошибка.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Проверка</div>
  <ul>
    <li>Сценарии — внутренний <a href="../internal/ownership-ux-lab.md">Ownership UX Lab</a>; пример: <code>examples/ownership/01_move_canvas_factory.skd</code>.</li>
  </ul>
</div>
