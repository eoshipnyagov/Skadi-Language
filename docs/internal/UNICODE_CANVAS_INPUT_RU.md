# Unicode: Canvas Input

Checkpoint 2026-10-13. Default backend подключает Input, MouseInput,
ButtonState, Key и MouseButton к существующему Canvas/Window runtime.
Это восстановление согласованного кадрового API, не новый polling/event API.

## Source API

```skadi
new Input controls = window.input
new ButtonState forward = controls.key(Key.W)
new MouseInput mouse = controls.mouse
new ButtonState click = mouse.button(MouseButton.Left)
if forward.down { player.y = player.y - 4.0 }
if click.pressed { player = mouse.position }
```

Input/MouseInput/ButtonState являются plain value snapshots, без heap payload
и живого Window handle. Поддержаны параметры/результаты, view/edit, поля и
readonly методы структур, POD и nested Lists, Task и Channel. Key и MouseButton
остаются самостоятельными типами API; Int, Symbol или другой key/button type
не принимаются вместо ожидаемого аргумента. Используется общий набор constants
с reference lowering, а не отдельная расходящаяся таблица.

Input query читает существующий snapshot через pointer, без копии массива
клавиш и без allocation. Обычная value copy Input копирует фиксированный массив;
декларация переиспользует уже созданный fresh C snapshot вместо второй копии.
Input List copy остаётся O(n*sizeof(Input)); это независимые изменяемые элементы.

Window.input является вычисляемым снимком, не адресуемым полем Window. Для
view/edit или изменения snapshot требуется именованный binding, как в примере.
Попытка изменить/заимствовать `window.input.mouse...` даёт SC-SEM-040, а не
невалидный C адрес. Read-only query `window.input.key(Key.W)` поддержан через
stack temporary, без попытки взять адрес результата функции.

## Кадры и границы

Is_open и input getter обслуживают сообщения. Present завершает кадр и
позволяет публиковать новый snapshot при следующем чтении. Повторное чтение
того же кадра сохраняет pressed/released; transitions, пришедшие позже,
остаются pending до следующего кадра. Down сохраняется до отпускания.
Быстрое нажатие и отпускание дают pressed=true, released=true, down=false.

Mouse position сохраняется; delta и wheel сбрасываются после публикации.
Первое движение не создаёт искусственный delta, потеря фокуса отпускает
удерживаемые клавиши/кнопки. Каждый Window имеет собственное состояние.
Полученный value snapshot не меняется вместе с живым окном или другим кадром.

Shared observation helpers принимают const Window capability: они меняют
internal state, не сам owning handle. Win32 окно использует W API, а UTF-8 title
преобразуется один раз при создании в UTF-16 и освобождает временный buffer.
Это не per-frame conversion. Runtime fingerprint обновлён для const signatures
и исправленной title boundary; registration flag thread-local, общую регистрацию
координирует Win32, без plain-static bool race. Event policy не заменена. Frontend owning-resource
и mutating-method ограничения сохраняются.

## Evidence и ограничения

`tests/unicode_canvas_input.rs`: typed constant inventory, Input queries через
view и struct methods, no-heap query check, snapshots/fields/POD Lists/Task/Channel,
computed query materialization и negatives для неверных типов/borrow/mutation.
Native O0/O2 включает ошибки discarded qualifiers как hard compile failures.

Headless C harness выполняет настоящий source-lowered getter над SkWindowState:
multiple keys, быстрые edges, повторные чтения, pending transitions и следующий
кадр. Windows-only test создаёт скрытое HWND и посылает Win32 messages; проверяет
mouse/key/wheel, present и focus loss. Это delivery evidence на Windows, а не
имитация успешного GUI запуска на POSIX.

На POSIX подтверждены compile и headless state/query/container checks. Presenter
по-прежнему Win32-only; нового POSIX окна здесь не обещается. Кириллический title
с emoji проверен через GetWindowTextW. Text-input/IME, touch и другие domains
не добавляются этим checkpoint.

Default CLI проверяет format/check/build maintained `examples/canvas-input` и
исполнение headless Key программы через run/quick-run. ASan/UBSan покрывают
headless/native lifetime, TSan отдельно проверяет snapshots через Task/Channel.

```sh
skadi quick-run examples/canvas-input/src/main.skd
```

Эта интерактивная программа требует Windows и завершается Escape или закрытием
окна. Автоматическая CLI проверка собирает её, не выдавая бесконечный игровой
цикл за bounded smoke execution. C ABI, embedded/interrupts/debug и общий release
gate остаются отдельными незавершёнными требованиями.
