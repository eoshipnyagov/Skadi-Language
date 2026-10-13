# Skadi Memory Model: Примеры и антипримеры

Дата: 2026-07-29
Статус: примеры реализованного experimental frontend/runtime MVP.

Связанные документы:

- [Memory MVP Contract](memory-model-mvp.md)
- [Memory Draft](memory-model-draft.md)

## 1. Зачем нужен отдельный набор примеров

Memory model легко сделать визуально "умной", но плохо читаемой.

Поэтому для Skadi здесь принят жёсткий принцип:

> если пример требует скрытого контекста или телепатии, это плохой пример.

Хороший memory-пример должен:

- быть самодостаточным;
- показывать одну главную идею;
- использовать понятные имена вроде `assets_memory`, `scratch_memory`, `file_text`, `batch_result`;
- не опираться на неочевидные доменные сущности вроде `Scene`, если они не объявлены рядом;
- не использовать в канонических местах схлопнутые формы вроде `{raw}` или `{raw = raw}`.

## 2. Как читать этот набор

Есть три категории файлов:

- `examples/memory/positive/`
  - корректные backend-enabled MVP примеры;
  - они должны проходить parser, semantic, `Skadi -> C` и native build/run path.

- `examples/memory/large/`
  - более объёмные canonical examples, где memory surface показан как связный рабочий сценарий;
  - рядом с ними лежат реальные входные данные или generator-скрипты, чтобы пример можно было сразу скормить компилятору и прогнать.

- `examples/memory/pitfalls/`
  - валидные программы, которые intentionally показывают плохой стиль;
  - они должны проходить semantic, но emit'ить style warnings.

- `examples/memory/negative/`
  - намеренно запрещённые сценарии;
  - они должны падать явной diagnostics уже на semantic stage.

## 3. Канонические positive examples

### 3.1. Возврат значения через внешнюю `Memory`

Файл: `examples/memory/positive/01_loaded_text_asset.skd`

Что показывает:

- `Memory` передана в функцию извне;
- `place in` размещает dynamic payload в этой памяти;
- вернуть такое значение можно;
- пример сам объясняет себя через `LoadedText` и `content`.

```scadi
struct LoadedText {
    Text content
}

label ErrorCode {
    Ok = 0
    ReadFailed = 1
    AllocationFailed = 2
}

danger fn load_text(Memory assets_memory, Path path) returns LoadedText {
    place in assets_memory {
        new Text file_text = read(path) on error {
            return error ReadFailed
        }
        new LoadedText result = {content = file_text}
        return result
    } on error {
        return error AllocationFailed
    }
    return error AllocationFailed
}
```

`read` имеет собственную error boundary: ошибка файла не превращается в
успешно загруженный пустой текст. Вызывайте этот загрузчик с `on error`.
Отказ самого `read`, включая недостаток памяти для его результата, отмечается
`ReadFailed`; прочие отказы placement отмечаются `AllocationFailed`. Финальный
`return error` явно закрывает все пути `danger fn`.

### 3.2. Локальная scratch-memory для временных данных

Файл: `examples/memory/positive/02_local_scratch_preview.skd`

Что показывает:

- локальная `Memory` подходит для временной работы;
- значение не утекает наружу;
- `clear()` вызывается после блока и в trailing `on error`, а не внутри active `place in`.

### 3.3. Возврат `List` из внешней `Memory`

Файл: `examples/memory/positive/03_sensor_batch_external_memory.skd`

Что показывает:

- region-relevant payload это не только `Text`, но и `List`;
- значение со списком можно вернуть, если `Memory` передана в функцию извне;
- self-contained имена лучше неочевидных доменных абстракций.

### 3.4. Явное восстановление после overflow

Файл: `examples/memory/positive/04_explicit_recovery.skd`

Что показывает:

- `place in ... on error ...` не обещает неявный rollback;
- если нужен чистый регион, пользователь делает это явно через `assets_memory.clear()`;
- fallback path должен быть таким же читаемым и самодостаточным, как happy path.

### 3.5. Большой canonical example: log analyzer

Файлы:

- `examples/memory/large/01_log_analyzer.skd`
- `examples/memory/large/data/sample_service.log`

Что показывает:

- локальную `scratch_memory` для временного preview;
- внешнюю `assets_memory` для region-owned данных, которые живут дольше одного блока;
- `Text`, `Text List`, helper-функции, циклы и явные self-contained имена;
- сценарий, который похож на реальную утилиту, а не на синтетический micro-test.

Что стоит смотреть в первую очередь:

- `preview_log(...)` как локальную scratch-memory ветку;
- `load_log_text(...)` и `collect_alert_lines(...)` как возврат region-owned значений через внешнюю `Memory`;
- файл `sample_service.log` как стабильный вход для запуска и e2e-проверки.

### 3.6. Nested scratch-region внутри result-region

Файл:

- `examples/memory/positive/05_nested_scratch_inside_result_region.skd`

Что показывает:

- nested `place in` нужен не ради вложенности как таковой, а ради отделения временной работы от результата;
- внешний `assets_memory` хранит то, что переживёт операцию;
- внутренний `scratch_memory` обслуживает preview и промежуточные аллокации;
- inner `on error` остаётся локальным и не ломает внешний region.

### 3.7. Growing, child и static regions

Файл:

- `examples/memory/positive/06_extended_regions.skd`

Что показывает:

- `allow grow` на маленьком исходном регионе без invalidation старых значений;
- `allow drop` как явный policy marker без скрытого удаления;
- `memory.child` внутри активного parent-region;
- root-only `memory.static` с compile-time capacity;
- отдельный `on error` для каждой allocation boundary.

## 4. Style pitfalls

### 4.1. Схлопнутые имена полей и переменных

Файл: `examples/memory/pitfalls/01_collapsed_field_names.skd`

Этот пример валиден, но считается плохим каноном:

```scadi
new Text content = read(path) on error {
    return {content = "read failed"}
}
new LoadedText result = {content}
```

Почему это плохо:

- читатель вынужден держать в голове, где поле, а где локальная переменная;
- форма хуже сканируется глазами;
- для AI-assisted codegen это повышает риск неверной интерпретации.

Поэтому compiler теперь даёт style warning и предлагает отдельные имена вроде:

- `file_text`
- `content_text`
- `config_value`
- `batch_result`

## 5. Negative examples и ожидаемые diagnostics

### 5.1. Нельзя вернуть значение из локальной `Memory`

Файл: `examples/memory/negative/01_local_memory_return_escape.skd`

Ожидаемый diagnostic:

- `SC-SEM-061`

### 5.2. Нельзя вызывать `clear()` внутри активного `place in` того же региона

Файл: `examples/memory/negative/02_in_block_clear.skd`

Ожидаемый diagnostic:

- `SC-SEM-060`

### 5.3. Нельзя хранить `Memory` в `struct`

Файл: `examples/memory/negative/03_memory_in_struct.skd`

Ожидаемый diagnostic:

- `SC-SEM-062`

### 5.4. Нельзя делать `Memory List`

Файл: `examples/memory/negative/04_memory_list.skd`

Ожидаемый diagnostic:

- `SC-SEM-062`

### 5.5. Нельзя копировать или переприсваивать `Memory`

Файл: `examples/memory/negative/05_memory_copy_assignment.skd`

Ожидаемый diagnostic:

- `SC-SEM-062`

### 5.6. Obvious use-after-clear должен ловиться явно

Файл: `examples/memory/negative/06_use_after_clear.skd`

Ожидаемый diagnostic:

- `SC-SEM-061`

### 5.7. Нельзя сохранять local-region payload в более долгоживущий owner

Файл: `examples/memory/negative/07_store_into_longer_lived_owner.skd`

Ожидаемый diagnostic:

- `SC-SEM-061`

### 5.8. Нельзя делать nested `place in` в ту же самую `Memory`

Файл: `examples/memory/negative/08_nested_same_memory_place_in.skd`

Ожидаемый diagnostic:

- `SC-SEM-060`

## 6. Что считать каноническим стилем memory-кода

Для current MVP канон такой:

- `Memory` остаётся отдельным capability-like surface;
- имена region handles заканчиваются на `_memory`;
- `place in` сначала показывает основной блок, а `on error` идёт trailing-веткой;
- `clear()` используется после placement-блока или в trailing `on error`;
- поле и локальная переменная по возможности не должны называться одинаково;
- если пример про memory, он не должен одновременно требовать знания скрытой бизнес-модели.

## 7. Практическое правило для новых примеров

Перед тем как добавить новый memory example, стоит проверить три вопроса:

1. Поймёт ли человек этот пример, не зная проектный lore?
2. Показывает ли пример одну идею, а не пять сразу?
3. Если нейросеть повторит этот стиль буквально, получится ли хороший Skadi-код?

Если ответ хотя бы на один из них "нет", пример ещё не канонический.
