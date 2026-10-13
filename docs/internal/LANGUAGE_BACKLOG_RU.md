# Backlog языка: Unicode и текст

Дата: 2026-10-09. Внутренний рабочий реестр, не обещание готовых возможностей.
Не заменяет исторические release-планы и реестры correctness/performance дефектов.

Текущее уточнение 2026-10-14: Text/Symbol API и восстановленные type/container
surfaces подключены к default CLI. Memory.child/static, Canvas/Input, C ABI,
ESP-IDF source и debug maps также восстановлены. Текущие ограничения и evidence:
[восстановление и интеграция](RESTORATION_INTEGRATION_STATUS_RU.md).
Ниже сохранена история переноса; её промежуточные gates не являются текущими
ограничениями. Массовые Symbol-конверсии остаются отдельным backlog.

## Исторические checkpoints

Уточнение 2026-10-12: старые абзацы ниже описывают последовательность
checkpoint-ов, не ограничения сегодняшнего CLI. Scalar Text/search/split,
Task/Channel(Text), File и ordinary methods уже подключены. После вынесения
общего runtime восстановлены scalar fixed numbers/f64/Angle/math/bits/casts.
Актуальный scope: [rollout](../SKADI_UNICODE_ROLLOUT_RU.md),
[numeric checkpoint](CODEGEN_NUMERIC_RESTORE_RU.md). Приоритет — восстановление
оставшихся готовых type/container APIs, а не развитие второго backend.
Следующий units checkpoint уже подключил Time/Duration/ByteSize и dynamic
Memory capacity expression/on error. Numeric/unit containers ещё gated.
[Состояние units](CODEGEN_UNITS_RESTORE_RU.md).
Следующий checkpoint подключает Vec2/3/4 и POD List для numeric/Bool/units/VecN,
закрывает KR-049 scaled normalization. [Scope](CODEGEN_VECTOR_LIST_RESTORE_RU.md).
Concurrency checkpoint подключает List Task boundaries и typed Channel payloads
через independent snapshots. [Контракт](CODEGEN_CONCURRENCY_PAYLOADS_RU.md).
Join/Symbol conversions и replace/UTF-8 byte conversions подключены следующими
checkpoint-ами. Текущая цель шире этих slices:
[восстановление и интеграция](RESTORATION_INTEGRATION_STATUS_RU.md).

## LG-TEXT-001: Unicode Text и минимальный Symbol

Статус: **реализовано в текущих исходниках**; историю checkpoint-ов ниже
следует читать вместе с актуальной сводкой в начале страницы.

История: Unicode-слой и минимальный Symbol
подключены. На checkpoint 2026-10-10 отделена semantic identity Path и подготовлен
owned Unicode Text carrier с одним выделением для metadata/index/data.
Carrier уже подключен к реальному Memory runtime и эмиссии C;
добавлены carrier helpers для parameters/slots/payloads и length-aware I/O.
CLI использует Unicode carrier по умолчанию; полный API rollout еще не завершен.
Development source/ABI slice уже принимает Skadi AST для Text bindings, Text List,
plain/nested struct fields и обычных function parameters/results и включен
в CLI с explicit unsupported gates: [границы](TEXT_UNICODE_SOURCE_ABI_RU.md).
Последующий control-flow checkpoint подключает List iteration, pop/on error,
loop exits и short-circuit, включая unwind читателей и placement; остальные
fallible surfaces, methods и scalar Text API еще не перенесены.
Checkpoint recovery подключает user-defined danger/ErrorCode и placement on error
с сохранением failure metadata, caller cleanup и allocator назначения; это не
включает прочие fallible builtins, external ABI или Task/Channel status propagation.
Checkpoint 2026-10-11 подключает source read/input, length-aware file write и
opaque Path carrier с OS-boundary checks; default semantic bridge/CLI пока
сохранены. [Scope и ограничения](TEXT_UNICODE_SOURCE_IO_RU.md).
Уточнение пользователя и следующий checkpoint: fs.list -> Path List, fs.join ->
Path, args остается Text List. Эти producers и Path List source forms перенесены
в development lowering; [контракт и тесты](TEXT_UNICODE_FILESYSTEM_RU.md).
Owning File методы и FileMode перенесены с explicit move/edit/view, checked
UTF-8 read_all и length-aware write; scope cleanup проверяется также по native
handle counters. [Checkpoint](TEXT_UNICODE_FILE_RESOURCES_RU.md).
Методы обычных структур перенесены на общий function ABI: borrowed receiver,
read-only effects, recursive calls, owned results и danger cleanup. Receiver
не копируется; value results сохраняют прежнюю стоимость копии.
[Scope и проверки](TEXT_UNICODE_RECORD_METHODS_RU.md).
Channel(Text) source forms перенесены: independent snapshots, timed recovery,
move/borrowed capabilities и cleanup unread/failed publication. Native cancellation
проверена реальным task; source Task/run/wait подключены следующим checkpoint.
[Контракт и проверки](TEXT_UNICODE_CHANNELS_RU.md).
Task captures/results, stop/timed wait, partial failure cleanup и Channel lifetime
leases реализованы. [Гарантии и пределы](TEXT_UNICODE_TASKS_RU.md).
Cost pass добавляет immutable List slot reuse без копий payload при heap List copy;
cross-region копии сохраняются. [Измерения и ограничения](TEXT_UNICODE_LIST_COST_RU.md).
Точный scope и результаты: [журнал миграции](TEXT_UNICODE_MIGRATION_RU.md).

Изначально Symbol предлагалось отложить. Уточнение пользователя: если без него
появляются обходные конструкции, минимальный тип может войти вместе с Text.
Рекомендация: 32-битный Unicode scalar value как результат индексатора и
итерации, без упаковки каждого символа в строковый объект.

Источник истины для предлагаемого scope:
[проект контракта Text/Symbol](../TEXT_UNICODE_CONTRACT_DRAFT_RU.md).
Это исходное предложение, а не текущая байтовая реализация: согласованный
Unicode контракт уже реализован. История не назначает дату публичного релиза.

Checkpoint согласования: API migration к проверяемым текстовым источникам
разрешена; неверный индекс не возвращает NUL-заглушку. Для существующего Path
нужно завершить разделение lowering с новым строгим Text и заменить временную
byte-string совместимость checked boundary, не добавлять новый тип путей.
Recovery границ и literal policy остаются пунктами draft-контракта.

## LG-SYMBOL-002: рабочая форма Symbol List и массовые конверсии

Статус: **массовые конверсии отложены**; обычный Symbol List уже поддержан
default backend и следует scalar List контракту, включая Task/Channel snapshots.
Отложены дополнительные публичные инструменты и оптимизации:

- конверсия Text в массив символов и обратно, кандидатные имена `symbols` / `text_from_symbols`;
- массовое редактирование/перестановки с одной конверсией на весь алгоритм;
- сравнение с будущим уникально принадлежащим mutable UTF-8 workspace;
- стоимость на целевых профилях, включая allocator/Memory и реальные List checks.

Ограничения: никакой неявной конверсии при обычной итерации Text, обхода
scalar-value проверки, новой memory-модели или отдельного специализированного
контейнера без доказанной необходимости. Кандидатные имена не зарезервированы.

Основание: [исследование workflows](../TEXT_WORKFLOW_RESEARCH_RU.md).
Выигрыш raw uint32_t workspace над полной пересборкой не доказывает готовность
нового API и не делает Symbol List обязательным для обычной работы со строками.
