# Unicode: C ABI и opaque resources

Checkpoint 2026-10-13. Восстановлен существующий bounded C ABI, без Text/C-string
fallback или нового raw-pointer синтаксиса. Source lowering native signatures и
calls вынесен в `unicode_lowering/ffi.rs`.

## ABI отдельно от внутренних carriers

External scalar fn вызывает реальный C symbol с native return, external danger fn
получает status int и последний out-параметр. Внутренний bool/status-out ABI Skadi
не выдаётся за ABI внешней функции. Аргументы вычисляются один раз, последовательно;
bodyless external declaration не получает фиктивного Skadi function body.

Fixed integer types, f32/f64, Bool и Char сохраняют documented C types. Внутренний
Char carrier является byte, но в native prototype используется C char. Text,
Path, Symbol, platform Int/Float и специализированные типы не добавлены в ABI.

External struct имеет только declared C fields в исходном порядке, без hidden
region pointer. Отдельный internal alias сохраняет type identity; обычные Skadi
records не меняют свой owning layout. Foreign values могут находиться в ordinary
records, самостоятельных POD/nested Lists и value-safe Task/Channel snapshots.
Методы/packed/nested owning fields/external-struct borrows не разрешены этим
checkpoint. Совпадение независимого C layout остаётся ответственностью adapter.

## Buffer и стоимость

View/edit Buffer(T) понижает соответствующий T List в const/mutable pointer и
size_t element count. Pointer/length читаются из актуального binding после всех
argument side effects; rebind/growth позднего аргумента не оставляет stale backing.
Нет list copy, Unicode conversion или per-call heap allocation для обычного
Buffer borrow. Поддержаны только fixed scalar ABI elements, включая Bool/Char.

Buffer остаётся call-scoped: нельзя сохранить его как переменную, вернуть,
включить в struct/List/Task/Channel. Parser gate для new Buffer восстановлен после
унификации type reader; это не ослабление семантики. C adapter не должен сохранять
указатель после вызова или выходить за переданную длину.

## Resources и ошибки

External resource понижается в opaque void* capability. View/edit передают handle
value, не pointer-to-pointer; move снимает caller owner непосредственно перед
native call, после вычисления остальных аргументов. Ненулевой C status всё равно
потребляет moved owner. Return/move через Skadi wrapper сохраняет одного owner.

Не угадывается destructor и не вставляется hidden native close. Frontend проверяет
explicit consume на всех видимых control-flow paths и запрещает копирование,
забытый handle, use-after-move и перенос capability в containers/tasks. C adapter
сам освобождает partial factory allocations при failure и выполняет consume
даже при error status. Arbitrary C effects/lifetimes не доказываются компилятором.

Borrowed handle нельзя передавать одновременно с другим argument expression,
который перемещает этот owner: такой код теперь выдаёт SC-SEM-040 до native UAF.
Но допустимо сначала вычислить scalar read(view handle), а затем передать
move handle в тот же consuming call. Это точечная ownership проверка, не полная
borrow theory или анализ произвольных C callbacks.

Checked scalar/struct result строится в temporary и публикуется только при status
0: даже C adapter, записавший out перед failure, не портит прежний target.
Изменения через edit Buffer/resource не rollback: adapter мог изменить данные до
ошибки. Fatal failures и cleanup не приобретают автоматического foreign destructor.

## Scope и evidence

Local fn/struct используют тот же source ABI/carrier layout; privacy между модулями
по-прежнему проверяет CLI resolver. External fn нельзя напрямую run: нужна Skadi
обёртка. Native manifest sources/libraries продолжают обслуживаться CLI backend,
не изобретается отдельный linker path.

Formatter теперь сохраняет top-level import directives и aliases, не перемещая
их через исполняемые statements. Directive распознаётся по lexer tokens, поэтому
слово import внутри Text не становится загрузкой модуля. Это закрывает обнаруженный
стык format -> check/build для binding-модуля официального C ABI проекта.

`tests/unicode_c_abi.rs`: native O0/O2 и formatted source, full scalar inventory,
field order, Buffer pointer identity/no allocation на размерах 1/64/1024, empty
buffers, late argument effects, checked target preservation и observable edit
effects, opaque factory/borrow/move/wrappers и coded lifetime negatives.
Отдельно проверяются foreign value containers/tasks/channels и declarations
empty native/nominal List Channel без вспомогательного value.

ASan/UBSan дополняют эти cases; TSan используется для foreign value snapshots.
Official `examples/c-abi` собирается через manifest с отдельным native/sensor.c,
не только с C definitions, дописанными в test translation unit. Default CLI test
совмещает этот пример со строгим Unicode/NUL Text в одной программе.

```sh
skadi check
skadi build
skadi run
```

Команды выполняются в проекте `examples/c-abi`. Source maps/debug probes,
embedded/interrupt source и final release-wide checks остаются частью общей цели.
Callbacks, borrowed external lifetimes, header import и nullable/raw-pointer API
по-прежнему являются отдельными future features, а не обещанием этого ABI.
